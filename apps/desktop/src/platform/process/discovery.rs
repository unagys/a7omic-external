use std::mem::size_of;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_BAD_LENGTH, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_FILES, HANDLE, HWND, LPARAM,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W, Process32FirstW,
    Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{PROCESS_NAME_FORMAT, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
use windows::core::{HRESULT, PWSTR};

use super::ProcessError;

struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {

        // safety: this snapshot owns the handle returned by CreateToolhelp32Snapshot.
        unsafe {
            let _ = CloseHandle(self.0);
        }

    }
}

fn enumeration_finished(error: &windows::core::Error) -> bool {

    error.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0)

}

pub(crate) fn find_processes(executable: &str) -> Result<Vec<u32>, ProcessError> {

    let snapshot = Snapshot(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)? });
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut matches = Vec::new();

    match unsafe { Process32FirstW(snapshot.0, &mut entry) } {

        Ok(()) => loop {

            let name = wide(&entry.szExeFile);
            if name.eq_ignore_ascii_case(executable) {
                matches.push(entry.th32ProcessID);
            }

            match unsafe { Process32NextW(snapshot.0, &mut entry) } {

                Ok(()) => {}
                Err(error) if enumeration_finished(&error) => break,
                Err(error) => return Err(error.into()),

            }

        },
        Err(error) if enumeration_finished(&error) => {}
        Err(error) => return Err(error.into()),

    }

    Ok(matches)

}

pub(super) fn find_module(pid: u32, module: &str) -> Result<(usize, usize), ProcessError> {

    let mut retries = 0;
    let snapshot = loop {
        match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) } {

            Ok(handle) => break Snapshot(handle),
            Err(error) if error.code() == HRESULT::from_win32(ERROR_BAD_LENGTH.0) && retries < 3 => {
                retries += 1;
            }
            Err(error) => return Err(error.into()),

        }
    };

    let mut entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let mut address = None;

    match unsafe { Module32FirstW(snapshot.0, &mut entry) } {

        Ok(()) => loop {

            if wide(&entry.szModule).eq_ignore_ascii_case(module) {

                address = Some((entry.modBaseAddr as usize, entry.modBaseSize as usize));
                break;

            }

            match unsafe { Module32NextW(snapshot.0, &mut entry) } {

                Ok(()) => {}
                Err(error) if enumeration_finished(&error) => break,
                Err(error) => return Err(error.into()),

            }

        },
        Err(error) if enumeration_finished(&error) => {}
        Err(error) => return Err(error.into()),

    }

    address.ok_or(ProcessError::NotFound)

}

unsafe extern "system" fn enum_window(hwnd: HWND, parameter: LPARAM) -> windows::core::BOOL {

    let state = unsafe { &mut *(parameter.0 as *mut WindowSearch) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != state.pid || !unsafe { IsWindowVisible(hwnd).as_bool() } {
        return true.into();
    }

    let mut title = [0u16; 256];
    let length = unsafe { GetWindowTextW(hwnd, &mut title) };
    if length > 0 && wide(&title) == state.title {

        state.hwnd = Some(hwnd);
        return false.into();

    }

    true.into()

}

struct WindowSearch {
    pid: u32,
    title: String,
    hwnd: Option<HWND>,
}

pub(super) fn find_window(pid: u32, title: &str) -> Result<Option<HWND>, ProcessError> {

    let mut state = WindowSearch { pid, title: title.to_string(), hwnd: None };
    let result = unsafe { EnumWindows(Some(enum_window), LPARAM((&mut state as *mut WindowSearch) as isize)) };

    if state.hwnd.is_some() {
        return Ok(state.hwnd);
    }
    result?;

    Ok(None)

}

pub(crate) fn process_path(handle: HANDLE) -> Option<String> {

    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let result =
        unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut length) };

    match result {

        Ok(()) => return Some(String::from_utf16_lossy(&buffer[..length as usize])),
        Err(error) if error.code() == HRESULT::from_win32(ERROR_INSUFFICIENT_BUFFER.0) => {}
        Err(_) => return None,

    }

    let mut capacity = buffer.len() * 2;
    while capacity <= 32_768 {

        let mut buffer = vec![0u16; capacity];
        let mut length = capacity as u32;

        match unsafe {
            QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut length)
        } {

            Ok(()) => return Some(String::from_utf16_lossy(&buffer[..length as usize])),
            Err(error) if error.code() == HRESULT::from_win32(ERROR_INSUFFICIENT_BUFFER.0) => capacity *= 2,
            Err(_) => return None,

        }

    }

    None

}

fn wide(value: &[u16]) -> String {

    let length = value.iter().position(|character| *character == 0).unwrap_or(value.len());
    String::from_utf16_lossy(&value[..length])

}
