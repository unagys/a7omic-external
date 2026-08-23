use std::ffi::c_void;
use std::path::Path;

use bytemuck::{Pod, bytes_of, bytes_of_mut};
use thiserror::Error;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow,
};

use crate::auth_services::{AuthService, CoreCapability};
use crate::offsets::CLIENT_VERSION;

use super::discovery::{find_module, find_processes, find_window, process_path};

pub const TARGET_EXE: &str = "RobloxPlayerBeta.exe";

pub(crate) fn target_foreground_window() -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.0.is_null() {
        return None;
    }

    let mut foreground_pid = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
    }
    if foreground_pid == 0 {
        return None;
    }

    find_processes(TARGET_EXE)
        .map(|pids| pids.contains(&foreground_pid))
        .unwrap_or(false)
        .then_some(foreground)
}

pub(crate) fn is_target_foreground() -> bool {
    target_foreground_window().is_some()
}

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("target process was not found")]
    NotFound,
    #[error("multiple matching target processes were found")]
    Ambiguous,
    #[error("target build {actual} does not match expected build {expected}")]
    VersionMismatch { actual: String, expected: String },
    #[error("Windows API failed: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("Windows {operation} failed at 0x{address:x}: {source}")]
    MemoryApi {
        operation: &'static str,
        address: usize,
        source: windows::core::Error,
    },
    #[error("memory transfer at 0x{address:x} was incomplete: {actual}/{expected} bytes")]
    PartialTransfer {
        address: usize,
        actual: usize,
        expected: usize,
    },
    #[error("target process does not grant memory write access")]
    WriteUnavailable,
    #[error("privileged memory write was denied")]
    Authorization,
    #[error("remote string is invalid")]
    InvalidString,
}

pub trait ProcessIo: Send + Sync {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError>;
}

pub trait ProcessWrite: Send + Sync {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError>;
}

pub trait ProcessMemory: ProcessIo + ProcessWrite {}

impl<T> ProcessMemory for T where T: ProcessIo + ProcessWrite {}

pub struct TargetProcess {
    auth: AuthService,
    handle: HANDLE,
    write_handle: Option<HANDLE>,
    pub pid: u32,
    pub hwnd: HWND,
    pub module_base: usize,
    pub module_size: usize,
    pub version: String,
    pub executable_path: String,
}

impl std::fmt::Debug for TargetProcess {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TargetProcess")
            .field("pid", &self.pid)
            .field("module_base", &self.module_base)
            .field("module_size", &self.module_size)
            .field("version", &self.version)
            .field("executable_path", &self.executable_path)
            .finish_non_exhaustive()
    }
}

unsafe impl Send for TargetProcess {}
unsafe impl Sync for TargetProcess {}

impl Drop for TargetProcess {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
            if let Some(handle) = self.write_handle.take() {
                let _ = CloseHandle(handle);
            }
        }
    }
}

impl ProcessIo for TargetProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let mut transferred = 0;
        if let Err(source) = unsafe {
            ReadProcessMemory(
                self.handle,
                address as *const c_void,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                Some(&mut transferred),
            )
        } {
            return Err(ProcessError::MemoryApi {
                operation: "read",
                address,
                source,
            });
        }

        if transferred != buffer.len() {
            return Err(ProcessError::PartialTransfer {
                address,
                actual: transferred,
                expected: buffer.len(),
            });
        }

        Ok(())
    }
}

impl ProcessWrite for TargetProcess {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
        let permit = self
            .auth
            .authorize(CoreCapability::MemoryWrite)
            .map_err(|_| ProcessError::Authorization)?;
        permit
            .run_if_valid(CoreCapability::MemoryWrite, || {
                self.raw_write_bytes(address, buffer)
            })
            .ok_or(ProcessError::Authorization)?
    }
}

impl TargetProcess {
    fn raw_write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
        let handle = self.write_handle.ok_or(ProcessError::WriteUnavailable)?;
        let mut transferred = 0;
        if let Err(source) = unsafe {
            WriteProcessMemory(
                handle,
                address as *const c_void,
                buffer.as_ptr().cast(),
                buffer.len(),
                Some(&mut transferred),
            )
        } {
            return Err(ProcessError::MemoryApi {
                operation: "write",
                address,
                source,
            });
        }
        if transferred != buffer.len() {
            return Err(ProcessError::PartialTransfer {
                address,
                actual: transferred,
                expected: buffer.len(),
            });
        }
        Ok(())
    }

    pub fn attach(auth: AuthService) -> Result<Self, ProcessError> {
        let pids = find_processes(TARGET_EXE)?;
        let candidates = pids
            .into_iter()
            .filter_map(|pid| find_window(pid).map(|hwnd| (pid, hwnd)))
            .collect::<Vec<_>>();
        let (pid, hwnd) = select_target(&candidates)?;

        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid)? };
        let write_handle =
            unsafe { OpenProcess(PROCESS_VM_WRITE | PROCESS_VM_OPERATION, false, pid).ok() };
        let (module_base, module_size) = find_module(pid, TARGET_EXE)?;
        let executable_path = process_path(handle).unwrap_or_else(|| TARGET_EXE.to_string());
        let version = Path::new(&executable_path)
            .parent()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "unknown".to_string());

        if version != CLIENT_VERSION {
            unsafe {
                let _ = CloseHandle(handle);
                if let Some(handle) = write_handle {
                    let _ = CloseHandle(handle);
                }
            }
            return Err(ProcessError::VersionMismatch {
                actual: version,
                expected: CLIENT_VERSION.to_string(),
            });
        }

        Ok(Self {
            auth,
            handle,
            write_handle,
            pid,
            hwnd,
            module_base,
            module_size,
            version,
            executable_path,
        })
    }

    pub fn read<T: Pod>(&self, address: usize) -> Result<T, ProcessError> {
        read_value(self, address)
    }

    pub fn write<T: Pod>(&self, address: usize, value: &T) -> Result<(), ProcessError> {
        write_value(self, address, value)
    }

    pub fn is_alive(&self) -> bool {
        unsafe { IsWindow(Some(self.hwnd)).as_bool() }
    }

    pub fn can_write(&self) -> bool {
        self.write_handle.is_some()
    }

    pub(crate) fn cleanup(&self) -> CleanupProcess<'_> {
        CleanupProcess { process: self }
    }

    pub fn client_bounds(&self) -> Option<WindowBounds> {
        let mut rect = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rect).ok()? };
        let mut origin = POINT {
            x: rect.left,
            y: rect.top,
        };
        unsafe { ClientToScreen(self.hwnd, &mut origin).ok().ok()? };
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return None;
        }

        Some(WindowBounds {
            x: origin.x,
            y: origin.y,
            width: width as u32,
            height: height as u32,
        })
    }

    pub fn should_show_overlay(&self) -> bool {
        let foreground = unsafe { GetForegroundWindow() };
        let mut foreground_pid = 0;
        unsafe {
            GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        }
        unsafe { !IsIconic(self.hwnd).as_bool() && foreground_pid == self.pid }
    }
}

pub(crate) struct CleanupProcess<'a> {
    process: &'a TargetProcess,
}

impl ProcessIo for CleanupProcess<'_> {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        self.process.read_bytes(address, buffer)
    }
}

impl ProcessWrite for CleanupProcess<'_> {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
        self.process.raw_write_bytes(address, buffer)
    }
}

fn select_target(candidates: &[(u32, HWND)]) -> Result<(u32, HWND), ProcessError> {
    match candidates {
        [] => Err(ProcessError::NotFound),
        [target] => Ok(*target),
        _ => Err(ProcessError::Ambiguous),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn read_value<T: Pod>(process: &dyn ProcessIo, address: usize) -> Result<T, ProcessError> {
    let mut value = T::zeroed();
    process.read_bytes(address, bytes_of_mut(&mut value))?;
    Ok(value)
}

pub fn write_value<T: Pod>(
    process: &dyn ProcessWrite,
    address: usize,
    value: &T,
) -> Result<(), ProcessError> {
    process.write_bytes(address, bytes_of(value))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct FakeProcess {
        bytes: Mutex<Vec<u8>>,
    }

    impl ProcessIo for FakeProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            buffer.copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
            Ok(())
        }
    }

    impl ProcessWrite for FakeProcess {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn fake_process_reads_typed_values() {
        let fake = FakeProcess {
            bytes: Mutex::new(vec![0x78, 0x56, 0x34, 0x12]),
        };
        assert_eq!(read_value::<u32>(&fake, 0).unwrap(), 0x12345678);
    }

    #[test]
    fn fake_process_writes_typed_values() {
        let fake = FakeProcess {
            bytes: Mutex::new(vec![0; 4]),
        };

        write_value(&fake, 0, &0x12345678_u32).unwrap();

        assert_eq!(read_value::<u32>(&fake, 0).unwrap(), 0x12345678);
    }

    #[test]
    fn rejects_ambiguous_targets() {
        let first = HWND(42usize as *mut _);
        let second = HWND(84usize as *mut _);
        assert!(matches!(select_target(&[]), Err(ProcessError::NotFound)));
        assert_eq!(select_target(&[(42, first)]).unwrap().0, 42);
        assert!(matches!(
            select_target(&[(42, first), (84, second)]),
            Err(ProcessError::Ambiguous)
        ));
    }
}
