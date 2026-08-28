use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;

use a7mc_client::protocol::random_nonce;
use uuid::Uuid;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_INBOUND, ReadFile,
};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateProcessW, GetCurrentProcess, OpenProcessToken, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess, WaitForMultipleObjects,
    WaitForSingleObject,
};
use windows::core::{HRESULT, PCWSTR, PWSTR};

const __READY_PREFIX: &[u8; 26] = b"A7OMIC_BOOTSTRAP_READY_V1\0";
const __READY_BYTES: usize = 42;
const __HEALTH_TIMEOUT_MS: u32 = 20_000;

pub fn harden_dll_search() -> Result<(), String> {
    use windows::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
    };

    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
            .map_err(|error| format!("DLL search policy failed: {error}"))
    }
}

pub fn launch_and_wait(path: &Path, release_id: Uuid) -> Result<u32, String> {
    if !path.is_absolute() || path.file_name().and_then(|name| name.to_str()) != Some("Fatomic.exe")
    {
        return Err("launch executable path is invalid".to_string());
    }
    let token_bytes = random_nonce()?;
    let token = token_bytes[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let pipe_name = format!(r"\\.\pipe\A7omic.Bootstrap.Health.v1.{token}");
    let security = PipeSecurity::current_user()?;
    let pipe_name_wide = wide(&pipe_name);
    let pipe = unsafe {
        OwnedHandle::new(CreateNamedPipeW(
            PCWSTR(pipe_name_wide.as_ptr()),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            __READY_BYTES as u32,
            __HEALTH_TIMEOUT_MS,
            Some(&security.attributes),
        ))?
    };
    let application = wide(path.as_os_str().to_string_lossy().as_ref());
    let mut command = wide(&format!(
        "\"{}\" --a7omic-bootstrap-health={} --a7omic-bootstrap-release={}",
        path.display(),
        token,
        release_id
    ));
    let current = path
        .parent()
        .ok_or_else(|| "launch working directory is invalid".to_string())?;
    let current = wide(current.as_os_str().to_string_lossy().as_ref());
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(application.as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR(current.as_ptr()),
            &startup,
            &mut process,
        )
        .map_err(|error| format!("Fatomic launch failed: {error}"))?;
    }
    let process_handle = OwnedHandle::new(process.hProcess)?;
    let _thread_handle = OwnedHandle::new(process.hThread)?;

    let ready = (|| {
        connect(&pipe, &process_handle)?;
        let mut client_pid = 0u32;
        unsafe {
            GetNamedPipeClientProcessId(pipe.0, &mut client_pid)
                .map_err(|error| format!("health client PID query failed: {error}"))?;
        }
        if client_pid != process.dwProcessId {
            return Err("health pipe client does not match the launched PID".to_string());
        }
        let frame = read_ready(&pipe, &process_handle)?;
        let mut expected = [0u8; __READY_BYTES];
        expected[..__READY_PREFIX.len()].copy_from_slice(__READY_PREFIX);
        expected[__READY_PREFIX.len()..].copy_from_slice(release_id.as_bytes());
        if frame != expected {
            return Err("Fatomic health frame does not match the signed release".to_string());
        }
        Ok(())
    })();
    if let Err(error) = ready {
        unsafe {
            let _ = TerminateProcess(process_handle.0, 0xA7);
            let _ = WaitForSingleObject(process_handle.0, 5_000);
        }
        return Err(error);
    }
    Ok(process.dwProcessId)
}

fn connect(pipe: &OwnedHandle, process: &OwnedHandle) -> Result<(), String> {
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| format!("health event creation failed: {error}"))?;
    let event = OwnedHandle::new(event)?;
    let mut overlapped = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let connected = match unsafe { ConnectNamedPipe(pipe.0, Some(&mut overlapped)) } {
        Ok(()) => true,
        Err(error) if error.code() == HRESULT::from_win32(ERROR_PIPE_CONNECTED.0) => true,
        Err(error) if error.code() == HRESULT::from_win32(ERROR_IO_PENDING.0) => false,
        Err(error) => return Err(format!("health pipe connect failed: {error}")),
    };
    if !connected {
        wait_io(pipe, process, &event, &overlapped, "health pipe connection")?;
    }
    Ok(())
}

fn read_ready(pipe: &OwnedHandle, process: &OwnedHandle) -> Result<[u8; __READY_BYTES], String> {
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| format!("health event creation failed: {error}"))?;
    let event = OwnedHandle::new(event)?;
    let mut frame = [0u8; __READY_BYTES];
    let mut overlapped = OVERLAPPED {
        hEvent: event.0,
        ..Default::default()
    };
    let immediate = match unsafe { ReadFile(pipe.0, Some(&mut frame), None, Some(&mut overlapped)) }
    {
        Ok(()) => true,
        Err(error) if error.code() == HRESULT::from_win32(ERROR_IO_PENDING.0) => false,
        Err(error) => return Err(format!("health frame read failed: {error}")),
    };
    let read = if immediate {
        let mut transferred = 0u32;
        unsafe {
            GetOverlappedResult(pipe.0, &overlapped, &mut transferred, true)
                .map_err(|error| format!("health frame completion failed: {error}"))?;
        }
        transferred
    } else {
        wait_io(pipe, process, &event, &overlapped, "health frame")?
    };
    if read as usize != frame.len() {
        return Err("health frame length is invalid".to_string());
    }
    Ok(frame)
}

fn wait_io(
    io: &OwnedHandle,
    process: &OwnedHandle,
    event: &OwnedHandle,
    overlapped: &OVERLAPPED,
    label: &str,
) -> Result<u32, String> {
    let result =
        unsafe { WaitForMultipleObjects(&[event.0, process.0], false, __HEALTH_TIMEOUT_MS) };
    if result == WAIT_TIMEOUT {
        return Err(format!("{label} timed out"));
    }
    if result != WAIT_OBJECT_0 {
        return Err(format!("Fatomic exited before {label}"));
    }
    let mut transferred = 0u32;
    unsafe {
        GetOverlappedResult(io.0, overlapped, &mut transferred, false)
            .map_err(|error| format!("{label} completion failed: {error}"))?;
    }
    Ok(transferred)
}

struct PipeSecurity {
    attributes: SECURITY_ATTRIBUTES,
    descriptor: PSECURITY_DESCRIPTOR,
}

impl PipeSecurity {
    fn current_user() -> Result<Self, String> {
        let mut token = HANDLE::default();
        unsafe {
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
                .map_err(|error| format!("current-user token failed: {error}"))?;
        }
        let token = OwnedHandle::new(token)?;
        let mut needed = 0u32;
        unsafe {
            let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut needed);
        }
        if needed < size_of::<TOKEN_USER>() as u32 || needed > 64 * 1024 {
            return Err("current-user token size is invalid".to_string());
        }
        let mut buffer = vec![0u8; needed as usize];
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                needed,
                &mut needed,
            )
            .map_err(|error| format!("current-user SID query failed: {error}"))?;
        }
        let user = unsafe { &*(buffer.as_ptr().cast::<TOKEN_USER>()) };
        let mut sid = PWSTR::null();
        unsafe {
            ConvertSidToStringSidW(user.User.Sid, &mut sid)
                .map_err(|error| format!("current-user SID conversion failed: {error}"))?;
        }
        let sid_guard = LocalAllocation(sid.0.cast());
        let sid_text = unsafe { sid.to_string() }
            .map_err(|_| "current-user SID text is invalid".to_string())?;
        let sddl = wide(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid_text})"));
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                1,
                &mut descriptor,
                None,
            )
            .map_err(|error| format!("health pipe DACL failed: {error}"))?;
        }
        drop(sid_guard);
        Ok(Self {
            attributes: SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor.0,
                bInheritHandle: false.into(),
            },
            descriptor,
        })
    }
}

impl Drop for PipeSecurity {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::LocalFree(Some(HLOCAL(self.descriptor.0)));
        }
    }
}

struct LocalAllocation(*mut c_void);

impl Drop for LocalAllocation {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::LocalFree(Some(HLOCAL(self.0)));
        }
    }
}

struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn new(handle: HANDLE) -> Result<Self, String> {
        if handle.is_invalid() {
            return Err("Windows handle creation failed".to_string());
        }
        Ok(Self(handle))
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
