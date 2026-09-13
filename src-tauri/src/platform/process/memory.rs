use std::ffi::c_void;
use std::ops::Range;

use bytemuck::{Pod, bytes_of, bytes_of_mut};
use thiserror::Error;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQueryEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetForegroundWindow, GetMenu, GetWindowLongW,
    GetWindowPlacement, GetWindowThreadProcessId, IsIconic, IsWindowVisible, WINDOW_EX_STYLE,
    WINDOW_STYLE, WINDOWPLACEMENT,
};

use crate::auth_services::{AuthService, CoreCapability};
use crate::offsets::__client_version;

use super::__target_exe;
use super::discovery::find_module;
use super::identity::{TargetIdentityManifest, observe_process, process_identity_current};
use super::selection::{IdentityMode, select_authorized_target, target_foreground_window};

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
    #[error("target identity rejected: {0}")]
    Identity(String),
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
    account: Option<super::__account::AccountTarget>,
    auth: AuthService,
    handle: HANDLE,
    write_handle: Option<HANDLE>,
    pub pid: u32,
    pub hwnd: HWND,
    pub module_base: usize,
    pub module_size: usize,
    pub version: String,
    pub executable_path: String,
    identity_manifest: TargetIdentityManifest,
    identity_mode: IdentityMode,
    process_start_time_100ns: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MemoryRegion {
    pub(crate) base: usize,
    pub(crate) size: usize,
}

#[path = "memory/__debug.rs"]
mod __debug;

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
        read_handle(self.handle, address, buffer)
    }
}

pub(super) fn read_handle(
    handle: HANDLE,
    address: usize,
    buffer: &mut [u8],
) -> Result<(), ProcessError> {
    let mut transferred = 0;
    if let Err(source) = unsafe {
        ReadProcessMemory(
            handle,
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

impl ProcessWrite for TargetProcess {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
        if !self.identity_current() {
            return Err(ProcessError::Identity(
                "target identity changed before memory write".to_string(),
            ));
        }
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
    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    pub(crate) fn try_clone_reader(&self) -> Result<Self, ProcessError> {
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, self.pid)? };
        Ok(Self {
            account: self.account,
            auth: self.auth.clone(),
            handle,
            write_handle: None,
            pid: self.pid,
            hwnd: self.hwnd,
            module_base: self.module_base,
            module_size: self.module_size,
            version: self.version.clone(),
            executable_path: self.executable_path.clone(),
            identity_manifest: self.identity_manifest.clone(),
            identity_mode: self.identity_mode,
            process_start_time_100ns: self.process_start_time_100ns,
        })
    }

    pub(crate) fn private_region(&self, address: usize) -> Option<MemoryRegion> {
        let mut info = MEMORY_BASIC_INFORMATION::default();
        let written = unsafe {
            VirtualQueryEx(
                self.handle,
                Some(address as *const c_void),
                &mut info,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        (written != 0
            && info.RegionSize != 0
            && info.State == MEM_COMMIT
            && info.Type == MEM_PRIVATE
            && !info.Protect.contains(PAGE_GUARD)
            && !info.Protect.contains(PAGE_NOACCESS))
        .then_some(MemoryRegion {
            base: info.BaseAddress as usize,
            size: info.RegionSize,
        })
    }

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
        let selected = select_authorized_target()?;
        let pid = selected.pid;
        let hwnd = selected.hwnd;
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid)? };
        let observed = observe_process(handle).map_err(ProcessError::Identity)?;
        if let Err(error) = selected.verify_observed(&observed) {
            close_handle(handle);
            return Err(ProcessError::Identity(error));
        }
        if observed.start_time_100ns != selected.identity.start_time_100ns {
            close_handle(handle);
            return Err(ProcessError::Identity(
                "target PID was reused during attachment".to_string(),
            ));
        }
        let version = observed.build_id.clone();
        if version != __client_version {
            close_handle(handle);
            return Err(ProcessError::VersionMismatch {
                actual: version,
                expected: __client_version.to_string(),
            });
        }
        let (module_base, module_size) = match find_module(pid, __target_exe) {
            Ok(module) => module,
            Err(error) => {
                close_handle(handle);
                return Err(error);
            }
        };
        if selected.account.is_some_and(|account| {
            !account.current(&super::__account::AccountReader(handle.0 as usize))
        }) {
            close_handle(handle);
            return Err(ProcessError::Identity(
                "target account changed during attachment".into(),
            ));
        }
        if !process_identity_current(
            handle,
            pid,
            hwnd,
            &selected.manifest,
            observed.start_time_100ns,
        ) {
            close_handle(handle);
            return Err(ProcessError::Identity(
                "target identity changed during attachment".to_string(),
            ));
        }
        let write_handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_INFORMATION | PROCESS_VM_WRITE | PROCESS_VM_OPERATION,
                false,
                pid,
            )
            .ok()
        };
        if let Some(write) = write_handle {
            let write_identity =
                observe_process(write).and_then(|identity| selected.verify_observed(&identity));
            if let Err(error) = write_identity {
                close_handle(write);
                close_handle(handle);
                return Err(ProcessError::Identity(error));
            }
        }

        Ok(Self {
            account: selected.account,
            auth,
            handle,
            write_handle,
            pid,
            hwnd,
            module_base,
            module_size,
            version,
            executable_path: observed.executable_path,
            identity_manifest: selected.manifest,
            identity_mode: selected.mode,
            process_start_time_100ns: observed.start_time_100ns,
        })
    }

    pub fn read<T: Pod>(&self, address: usize) -> Result<T, ProcessError> {
        read_value(self, address)
    }

    pub fn write<T: Pod>(&self, address: usize, value: &T) -> Result<(), ProcessError> {
        write_value(self, address, value)
    }

    pub fn is_alive(&self) -> bool {
        self.identity_current()
    }

    pub fn can_write(&self) -> bool {
        self.write_handle.is_some() && self.identity_current()
    }

    pub(crate) fn identity_token(&self) -> u64 {
        self.process_start_time_100ns
    }

    pub(crate) fn check_private_data(
        &self,
        address: usize,
        count: usize,
        writable: bool,
    ) -> Result<(), String> {
        __pages::check(self.handle.0, address, count, writable)
    }

    pub(crate) fn write_private_data(
        &self,
        address: usize,
        bytes: &[u8],
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.identity_current() {
            return Err("target identity changed before private data write".into());
        }
        let handle = self
            .write_handle
            .ok_or_else(|| ProcessError::WriteUnavailable.to_string())?;
        let permit = self
            .auth
            .authorize(CoreCapability::MemoryWrite)
            .map_err(|_| ProcessError::Authorization.to_string())?;
        permit
            .run_if_valid(CoreCapability::MemoryWrite, || {
                check()?;
                __pages::write(handle.0, address, bytes)
            })
            .ok_or_else(|| ProcessError::Authorization.to_string())?
    }

    pub(crate) fn readable_regions(
        &self,
        range: Range<usize>,
        private_only: bool,
    ) -> Vec<MemoryRegion> {
        let mut regions = Vec::new();
        let mut address = range.start;
        while address < range.end {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let written = unsafe {
                VirtualQueryEx(
                    self.handle,
                    Some(address as *const c_void),
                    &mut info,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if written == 0 || info.RegionSize == 0 {
                break;
            }
            let base = info.BaseAddress as usize;
            let Some(end) = base.checked_add(info.RegionSize) else {
                break;
            };
            let start = base.max(range.start);
            let finish = end.min(range.end);
            if start < finish
                && info.State == MEM_COMMIT
                && (!private_only || info.Type == MEM_PRIVATE)
                && !info.Protect.contains(PAGE_GUARD)
                && !info.Protect.contains(PAGE_NOACCESS)
            {
                regions.push(MemoryRegion {
                    base: start,
                    size: finish - start,
                });
            }
            if end <= address {
                break;
            }
            address = end;
        }
        regions
    }

    pub(crate) fn identity_sha256(&self) -> &str {
        &self.identity_manifest.sha256
    }

    pub(crate) fn cleanup(&self) -> CleanupProcess<'_> {
        CleanupProcess { process: self }
    }

    pub fn client_size(&self) -> Option<(u32, u32)> {
        if !self.identity_current() {
            return None;
        }
        let mut rect = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rect).ok()? };
        if let Some(size) = positive_rect_size(&rect) {
            return Some(size);
        }

        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        unsafe { GetWindowPlacement(self.hwnd, &mut placement).ok()? };
        let style = WINDOW_STYLE(unsafe { GetWindowLongW(self.hwnd, GWL_STYLE) } as u32);
        let ex_style = WINDOW_EX_STYLE(unsafe { GetWindowLongW(self.hwnd, GWL_EXSTYLE) } as u32);
        let has_menu = !unsafe { GetMenu(self.hwnd) }.is_invalid();
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 {
            return None;
        }
        let mut frame = RECT::default();
        unsafe { AdjustWindowRectExForDpi(&mut frame, style, has_menu, ex_style, dpi).ok()? };

        client_size_from_window_rects(&placement.rcNormalPosition, &frame)
    }

    pub fn client_bounds(&self) -> Option<WindowBounds> {
        if !window_presentable(
            self.identity_current(),
            unsafe { IsWindowVisible(self.hwnd).as_bool() },
            unsafe { IsIconic(self.hwnd).as_bool() },
        ) {
            return None;
        }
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
        if !window_presentable(
            self.identity_current(),
            unsafe { IsWindowVisible(self.hwnd).as_bool() },
            unsafe { IsIconic(self.hwnd).as_bool() },
        ) {
            return false;
        }
        let foreground = unsafe { GetForegroundWindow() };
        let mut foreground_pid = 0;
        unsafe {
            GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        }
        foreground_pid == self.pid
    }

    fn identity_current(&self) -> bool {
        process_identity_current(
            self.handle,
            self.pid,
            self.hwnd,
            &self.identity_manifest,
            self.process_start_time_100ns,
        ) && self.account.is_none_or(|account| account.current(self))
    }
}

fn positive_rect_size(rect: &RECT) -> Option<(u32, u32)> {
    let width = rect.right.checked_sub(rect.left)?;
    let height = rect.bottom.checked_sub(rect.top)?;
    (width > 0 && height > 0).then_some((width as u32, height as u32))
}

fn client_size_from_window_rects(outer: &RECT, frame: &RECT) -> Option<(u32, u32)> {
    let (outer_width, outer_height) = positive_rect_size(outer)?;
    let frame_width = frame.right.checked_sub(frame.left)?;
    let frame_height = frame.bottom.checked_sub(frame.top)?;
    let width = i64::from(outer_width).checked_sub(i64::from(frame_width))?;
    let height = i64::from(outer_height).checked_sub(i64::from(frame_height))?;
    (width > 0 && height > 0).then_some((width as u32, height as u32))
}

fn window_presentable(identity_current: bool, visible: bool, iconic: bool) -> bool {
    identity_current && visible && !iconic
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::RECT;

    use super::{client_size_from_window_rects, window_presentable};

    #[test]
    fn hidden_or_minimized_target_never_owns_the_overlay() {
        assert!(window_presentable(true, true, false));
        assert!(!window_presentable(true, false, false));
        assert!(!window_presentable(true, true, true));
        assert!(!window_presentable(false, true, false));
    }

    #[test]
    fn minimized_client_size_removes_the_nonclient_frame() {
        let normal = RECT {
            left: 1175,
            top: 502,
            right: 1991,
            bottom: 1140,
        };
        let frame = RECT {
            left: -8,
            top: -31,
            right: 8,
            bottom: 8,
        };

        assert_eq!(
            client_size_from_window_rects(&normal, &frame),
            Some((800, 599))
        );
    }
}

#[path = "memory/__pages.rs"]
mod __pages;
mod io;
mod reader;
pub(crate) use io::CleanupProcess;
use io::close_handle;
pub use io::{WindowBounds, read_value, write_value};
pub(crate) use reader::ProcessStart;
