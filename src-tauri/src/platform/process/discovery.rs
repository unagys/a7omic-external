use std::mem::size_of;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::PWSTR;

use super::ProcessError;
use super::TARGET_EXE;

pub(crate) fn target_version() -> Option<String> {
    let pids = find_processes(TARGET_EXE).ok()?;
    let candidates = pids
        .into_iter()
        .filter(|pid| find_window(*pid).is_some())
        .collect::<Vec<_>>();
    let [pid] = candidates.as_slice() else {
        return None;
    };
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, *pid).ok()? };
    let path = process_path(handle);
    unsafe {
        let _ = CloseHandle(handle);
    }
    path.and_then(|path| {
        Path::new(&path)
            .parent()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
    })
}

pub(super) fn find_processes(executable: &str) -> Result<Vec<u32>, ProcessError> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)? };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut matches = Vec::new();

    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            let name = wide(&entry.szExeFile);
            if name.eq_ignore_ascii_case(executable) {
                matches.push(entry.th32ProcessID);
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }

    unsafe {
        let _ = CloseHandle(snapshot);
    }
    Ok(matches)
}

pub(super) fn find_module(pid: u32, module: &str) -> Result<(usize, usize), ProcessError> {
    let snapshot =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid)? };
    let mut entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let mut address = None;

    if unsafe { Module32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            if wide(&entry.szModule).eq_ignore_ascii_case(module) {
                address = Some((entry.modBaseAddr as usize, entry.modBaseSize as usize));
                break;
            }
            if unsafe { Module32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }

    unsafe {
        let _ = CloseHandle(snapshot);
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
    if length > 0 && wide(&title).eq_ignore_ascii_case("Roblox") {
        state.hwnd = Some(hwnd);
        return false.into();
    }

    true.into()
}

struct WindowSearch {
    pid: u32,
    hwnd: Option<HWND>,
}

pub(super) fn find_window(pid: u32) -> Option<HWND> {
    let mut state = WindowSearch { pid, hwnd: None };
    unsafe {
        let _ = EnumWindows(
            Some(enum_window),
            LPARAM((&mut state as *mut WindowSearch) as isize),
        );
    }
    state.hwnd
}

pub(super) fn process_path(handle: HANDLE) -> Option<String> {
    let mut buffer = vec![0u16; 1024];
    let mut length = buffer.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
        .ok()?;
    }
    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}

fn wide(value: &[u16]) -> String {
    let length = value
        .iter()
        .position(|character| *character == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..length])
}
