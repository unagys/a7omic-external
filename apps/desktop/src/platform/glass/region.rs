use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateEllipticRgn, CreateRectRgn, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RGN_OR, RedrawWindow,
    SetWindowRgn,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowRect, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};
use windows::core::{PCWSTR, w};

use super::resources::Region;

pub(super) fn apply_webview_pill(hwnd: HWND) -> Result<(), String> {

    let webview = unsafe { FindWindowExW(Some(hwnd), None, w!("WRY_WEBVIEW"), PCWSTR::null()) }
        .map_err(|error| format!("Windows could not find the notification WebView: {error}"))?;

    apply_pill(webview)

}

pub(super) fn apply_pill(hwnd: HWND) -> Result<(), String> {

    let mut bounds = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut bounds) }
        .map_err(|error| format!("Windows could not read the notification bounds: {error}"))?;
    let width = bounds.right.checked_sub(bounds.left).ok_or("notification width overflow")?;
    let height = bounds.bottom.checked_sub(bounds.top).ok_or("notification height overflow")?;

    if width <= 0 || height <= 0 {
        return Err("Windows returned invalid notification bounds".to_string());
    }

    set_region(hwnd, create_pill_region(width, height)?)?;

    let frame_flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
    let redraw_flags = RDW_FRAME | RDW_INVALIDATE | RDW_UPDATENOW;
    unsafe {

        SetWindowPos(hwnd, None, 0, 0, 0, 0, frame_flags)
            .map_err(|error| format!("Windows could not refresh the notification frame: {error}"))?;
        if !RedrawWindow(Some(hwnd), None, None, redraw_flags).as_bool() {
            return Err("Windows could not redraw the notification frame".to_string());
        }

    }

    Ok(())

}

fn set_region(hwnd: HWND, region: Region) -> Result<(), String> {

    // safety: the region is exclusively owned; win32 validates the borrowed window handle.
    if unsafe { SetWindowRgn(hwnd, Some(region.0), true) } == 0 {
        return Err("Windows could not apply the notification region".to_string());
    }

    // windows owns the region after success, including if the window closes during message dispatch.
    std::mem::forget(region);
    Ok(())

}

fn create_pill_region(width: i32, height: i32) -> Result<Region, String> {

    if width <= 0 || height <= 0 || width == i32::MAX || height == i32::MAX {
        return Err("Windows returned invalid notification bounds".to_string());
    }

    let radius = height / 2;
    // safety: validated coordinates; each non-null region stays guarded until transfer or drop.
    let region = Region(unsafe { CreateRectRgn(radius, 0, width - radius + 1, height + 1) });
    let left = Region(unsafe { CreateEllipticRgn(0, 0, height + 1, height + 1) });
    let right = Region(unsafe { CreateEllipticRgn(width - height, 0, width + 1, height + 1) });
    if region.0.is_invalid() || left.0.is_invalid() || right.0.is_invalid() {
        return Err("Windows could not create the notification pill".to_string());
    }

    // combinerng reports ERROR (zero), not NULLREGION (one), on failure.
    let combined = unsafe {
        CombineRgn(Some(region.0), Some(region.0), Some(left.0), RGN_OR).0 != 0
            && CombineRgn(Some(region.0), Some(region.0), Some(right.0), RGN_OR).0 != 0
    };
    if !combined {
        return Err("Windows could not combine the notification pill".to_string());
    }

    Ok(region)

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/glass/region.rs"]
mod tests;
