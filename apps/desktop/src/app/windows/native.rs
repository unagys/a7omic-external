#![allow(non_upper_case_globals)]

use std::io::Write as _;

use tauri::WebviewWindow;
use windows::Win32::Foundation::{GetLastError, HWND, POINT, SetLastError, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GA_ROOT, GWL_EXSTYLE, GW_HWNDPREV, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindow,
    GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId, GUITHREADINFO, HWND_TOPMOST, SWP_ASYNCWINDOWPOS,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW,
    SetWindowPos, WS_EX_TRANSPARENT,
};

use super::v2_window_state::V2DockState;

const v2_cursor_style: i32 = WS_EX_TRANSPARENT.0 as i32;

pub(super) fn is_app_focused(root: HWND) -> bool {

    let foreground = unsafe { GetForegroundWindow() };
    if foreground == root || unsafe { GetAncestor(foreground, GA_ROOT) } == root {
        return true;
    }

    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, Some(&mut pid));
    }
    pid == std::process::id()

}

pub(super) fn is_parent_focused(root: HWND) -> bool {

    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // query the live parent's thread without attaching or changing input queues.
    unsafe {

        if GetForegroundWindow() != root {
            return false;
        }
        let thread = GetWindowThreadProcessId(root, None);
        thread != 0 && GetGUIThreadInfo(thread, &mut info).is_ok() && info.hwndFocus == root

    }

}

pub(super) fn cursor_hits_frame(hwnd: HWND, dock_state: &V2DockState) -> Result<bool, String> {

    let mut cursor = POINT::default();
    let mut origin = POINT::default();
    // the worker borrows the live window; both point buffers stay valid through these calls.
    unsafe {

        GetCursorPos(&mut cursor).map_err(|error| error.to_string())?;
        ClientToScreen(hwnd, &mut origin).ok().map_err(|error| error.to_string())?;

    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        return Err("v2 window DPI is unavailable".to_string());
    }
    let scale = dpi as f64 / windows::Win32::UI::WindowsAndMessaging::USER_DEFAULT_SCREEN_DPI as f64;
    let x = (cursor.x - origin.x) as f64 / scale;
    let y = (cursor.y - origin.y) as f64 / scale;

    Ok(dock_state.hits_frame(x, y))

}

pub(super) fn mouse_button_down() -> bool {

    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0 as i32) as u16 & 0x8000 != 0 })

}

pub(super) fn release_cursor() {

    // safety: a null rectangle releases the clip and borrows no memory.
    if let Err(error) = unsafe { ClipCursor(None) } {
        let _ = writeln!(std::io::stderr().lock(), "v2 cursor release failed: {error}");
    }

}

pub(super) fn set_v2_cursor_ignore(window: &WebviewWindow, ignore: bool) -> tauri::Result<()> {

    let hwnd = window.hwnd()?;
    let current = read_ex_style(hwnd)?;
    let next = v2_cursor_ex_style(current, ignore);
    if current != next {

        // tao still thinks the raw-shown window is hidden, so don't let it touch this style.
        write_ex_style(hwnd, next)?;
        let applied = read_ex_style(hwnd)?;
        if v2_cursor_ex_style(applied, ignore) != applied {
            return Err(std::io::Error::other("failed to update v2 cursor style").into());
        }

    }

    let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOOWNERZORDER | SWP_NOSIZE | SWP_NOZORDER;

    // hwnd came from tauri; win32 validates it and only value arguments cross ffi.
    unsafe {
        SetWindowPos(hwnd, None, 0, 0, 0, 0, flags).map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(())

}

fn read_ex_style(hwnd: HWND) -> std::io::Result<i32> {

    // win32 validates hwnd; no rust memory crosses ffi. zero is a valid style.
    unsafe {

        SetLastError(WIN32_ERROR(0));
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let error = GetLastError();
        if style == 0 && error.0 != 0 {
            return Err(std::io::Error::from_raw_os_error(error.0 as i32));
        }
        Ok(style)

    }

}

fn write_ex_style(hwnd: HWND, style: i32) -> std::io::Result<()> {

    // win32 validates hwnd; no rust memory crosses ffi.
    unsafe {

        SetLastError(WIN32_ERROR(0));
        let previous = SetWindowLongW(hwnd, GWL_EXSTYLE, style);
        let error = GetLastError();
        if previous == 0 && error.0 != 0 {
            return Err(std::io::Error::from_raw_os_error(error.0 as i32));
        }
        Ok(())

    }

}

pub(super) fn keep_v2_above_overlay(
    hwnd: HWND,
    overlay: HWND,
    observed_order: &mut Option<(HWND, HWND)>,
) -> tauri::Result<()> {

    // both handles belong to live app windows; a null predecessor means the top of the list.
    let panel_above = unsafe { GetWindow(hwnd, GW_HWNDPREV) }.unwrap_or_default();
    let overlay_above = unsafe { GetWindow(overlay, GW_HWNDPREV) }.unwrap_or_default();
    let order = (panel_above, overlay_above);
    if *observed_order == Some(order) {
        return Ok(());
    }
    *observed_order = Some(order);

    let mut above = panel_above;
    let mut needs_raise = false;
    // window destruction/reordering must never turn this changed-order check into an endless walk.
    for _ in 0..256 {

        if above.is_invalid() {
            break;
        }
        if above == overlay {

            needs_raise = true;
            break;

        }
        above = unsafe { GetWindow(above, GW_HWNDPREV) }.unwrap_or_default();

    }
    if !needs_raise {
        return Ok(());
    }
    let flags = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOOWNERZORDER | SWP_NOSIZE;

    // hwnd is borrowed from the live tauri window; only value arguments cross ffi.
    unsafe {
        if let Err(error) = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) {

            *observed_order = None;
            return Err(std::io::Error::other(error.to_string()).into());

        }
    }
    Ok(())

}

fn v2_cursor_ex_style(style: i32, ignore: bool) -> i32 {

    if ignore {
        style | v2_cursor_style
    } else {
        style & !v2_cursor_style
    }

}

#[cfg(test)]
#[path = "../../../tests/unit/app/windows/native/inline_tests.rs"]
mod tests;
