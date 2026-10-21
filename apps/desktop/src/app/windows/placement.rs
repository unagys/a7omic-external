use std::mem::size_of;

use tauri::{Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use crate::state::SharedState;

use super::super::v2_window_state::{V2DockState, target_surface_bounds, work_area_bounds};

pub(super) fn v2_target_bounds(target: HWND) -> tauri::Result<(i32, i32, i32, i32)> {

    let info = v2_monitor(target)?;
    let mut target_rect = Default::default();

    unsafe {
        GetWindowRect(target, &mut target_rect).map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(target_surface_bounds(&info, &target_rect))

}

pub(super) fn drop_v2_window(window: &WebviewWindow, state: &V2DockState) -> tauri::Result<()> {

    let info = v2_monitor(window.hwnd()?)?;
    let (x, y, width, height) = work_area_bounds(&info);

    place_v2(window, x, y, width, height)?;
    window.set_closable(true)?;
    let shared_state = window.app_handle().state::<SharedState>();
    let preferred_topmost =
        shared_state.read(|current| current.settings.application.preferences.interface.always_on_top);
    window.set_always_on_top(preferred_topmost)?;

    state.set_docked();
    window.eval("window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));")

}

pub(super) fn v2_monitor(target: HWND) -> tauri::Result<MONITORINFO> {

    let monitor = unsafe { MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

    unsafe {
        GetMonitorInfoW(monitor, &mut info).ok().map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(info)

}

pub(super) fn place_v2(window: &WebviewWindow, x: i32, y: i32, width: i32, height: i32) -> tauri::Result<()> {

    unsafe {
        SetWindowPos(window.hwnd()?, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    Ok(())

}

pub(super) fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {

    let hwnd = window.hwnd()?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())

}
