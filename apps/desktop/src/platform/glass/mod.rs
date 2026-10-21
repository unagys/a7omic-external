use std::ffi::c_void;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;

mod appearance;
mod bitmap;
mod capture;
mod live;
mod region;
mod resources;

pub(crate) use capture::capture_backdrop;
pub(crate) use live::{LiveBackdrop, start_live_backdrop};
use region::{apply_pill, apply_webview_pill};

pub(crate) fn apply(window: &impl HasWindowHandle) -> Result<(), String> {

    let hwnd = hwnd(window)?;
    apply_pill(hwnd)?;
    apply_webview_pill(hwnd)?;

    appearance::apply(hwnd);

    apply_pill(hwnd)?;
    apply_webview_pill(hwnd)?;
    Ok(())

}

fn hwnd(window: &impl HasWindowHandle) -> Result<HWND, String> {

    let handle = window.window_handle().map_err(|error| error.to_string())?;

    match handle.as_raw() {

        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut c_void)),
        _ => Err("glass notifications are only supported on Windows".to_string()),

    }

}
