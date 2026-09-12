use tauri::WebviewWindow;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetCursorPos, GetForegroundWindow,
    GetWindowLongW, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, SWP_ASYNCWINDOWPOS,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetWindowLongW, SetWindowPos, WS_EX_TRANSPARENT,
};

use super::v2_window_state::V2DockState;

const __v2_cursor_style: i32 = WS_EX_TRANSPARENT.0 as i32;

pub(super) fn is_app_focused(window: &WebviewWindow) -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    let Ok(root) = window.hwnd() else {
        return false;
    };
    if foreground == root || unsafe { GetAncestor(foreground, GA_ROOT) } == root {
        return true;
    }

    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, Some(&mut pid));
    }
    pid == std::process::id()
}

pub(super) fn cursor_hits_frame(
    window: &WebviewWindow,
    dock_state: &V2DockState,
) -> Result<bool, String> {
    let mut cursor = POINT::default();
    unsafe {
        GetCursorPos(&mut cursor).map_err(|error| error.to_string())?;
    }
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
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
    unsafe {
        let _ = ClipCursor(None);
    }
}

pub(super) fn focus_menu(window: &WebviewWindow) -> tauri::Result<()> {
    let window = window.clone();
    window.clone().run_on_main_thread(move || {
        if let Err(error) = focus_menu_now(&window) {
            eprintln!("v2 menu activation failed: {error}");
        }
    })
}

fn focus_menu_now(window: &WebviewWindow) -> tauri::Result<()> {
    set_v2_cursor_ignore(window, false)?;
    if let Err(error) = activate_menu(window.hwnd()?) {
        let _ = set_v2_cursor_ignore(window, true);
        return Err(error.into());
    }
    // roblox must lose focus before its cursor confinement is released.
    unsafe { ClipCursor(None) }.map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(())
}

fn activate_menu(hwnd: HWND) -> std::io::Result<()> {
    // activation must run on the window thread without attaching it to our polling thread.
    unsafe {
        let foreground = GetForegroundWindow();
        let current_thread = GetCurrentThreadId();
        let foreground_thread = if foreground.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(foreground, None)
        };
        if GetWindowThreadProcessId(hwnd, None) == 0 {
            return Err(std::io::Error::other("failed to resolve v2 window thread"));
        }

        let attach_foreground = foreground_thread != 0 && foreground_thread != current_thread;
        if attach_foreground
            && !AttachThreadInput(current_thread, foreground_thread, true).as_bool()
        {
            return Err(std::io::Error::last_os_error());
        }

        let foreground_set = SetForegroundWindow(hwnd).as_bool();
        if attach_foreground
            && !AttachThreadInput(current_thread, foreground_thread, false).as_bool()
        {
            return Err(std::io::Error::last_os_error());
        }
        if GetForegroundWindow() != hwnd {
            let message = if foreground_set {
                "v2 window did not become the foreground window"
            } else {
                "Windows rejected the v2 foreground activation"
            };
            return Err(std::io::Error::other(message));
        }
    }

    Ok(())
}

pub(super) fn set_v2_cursor_ignore(window: &WebviewWindow, ignore: bool) -> tauri::Result<()> {
    let hwnd = window.hwnd()?;

    unsafe {
        let current = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let next = v2_cursor_ex_style(current, ignore);
        if current == next {
            return Ok(());
        }

        // tao still thinks the raw-shown window is hidden, so don't let it touch this style.
        SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        let applied = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if v2_cursor_ex_style(applied, ignore) != applied {
            return Err(std::io::Error::other("failed to update v2 cursor style").into());
        }
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOACTIVATE
                | SWP_NOMOVE
                | SWP_NOOWNERZORDER
                | SWP_NOSIZE
                | SWP_NOZORDER,
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(())
}

pub(super) fn set_v2_topmost(window: &WebviewWindow, topmost: bool) -> tauri::Result<()> {
    // tao's visibility cache does not track the non-activating show path.
    unsafe {
        SetWindowPos(
            window.hwnd()?,
            Some(if topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            }),
            0,
            0,
            0,
            0,
            SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOOWNERZORDER | SWP_NOSIZE,
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    Ok(())
}

fn v2_cursor_ex_style(style: i32, ignore: bool) -> i32 {
    if ignore {
        style | __v2_cursor_style
    } else {
        style & !__v2_cursor_style
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{WS_EX_LAYERED, WS_EX_NOACTIVATE};

    use super::*;

    #[test]
    fn cursor_style_keeps_the_layered_surface_alive() {
        let base = (WS_EX_NOACTIVATE.0 | WS_EX_LAYERED.0) as i32;
        let ignored = v2_cursor_ex_style(base, true);
        let interactive = v2_cursor_ex_style(ignored, false);

        assert_eq!(ignored & __v2_cursor_style, __v2_cursor_style);
        assert_eq!(ignored & base, base);
        assert_ne!(interactive & WS_EX_LAYERED.0 as i32, 0);
        assert_eq!(interactive & WS_EX_TRANSPARENT.0 as i32, 0);
        assert_eq!(interactive, base);
    }
}
