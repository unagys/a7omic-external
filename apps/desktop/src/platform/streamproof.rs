use std::ffi::c_void;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

use crate::state::AffinityStatus;

pub fn apply(window: &impl HasWindowHandle, requested: bool) -> AffinityStatus {

    let hwnd = match hwnd(window) {

        Ok(hwnd) => hwnd,
        Err(error) => {
            return AffinityStatus { requested, applied: false, affinity: 0, error: Some(error) };
        }

    };

    apply_hwnd(hwnd, requested)

}

fn apply_hwnd(hwnd: HWND, requested: bool) -> AffinityStatus {

    let affinity = if requested { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };

    if let Err(error) = unsafe { SetWindowDisplayAffinity(hwnd, affinity) } {
        return AffinityStatus {
            requested,
            applied: false,
            affinity: 0,
            error: Some(error.to_string()),
        };
    }

    let mut actual = 0;
    if let Err(error) = unsafe { GetWindowDisplayAffinity(hwnd, &mut actual) } {
        return AffinityStatus {
            requested,
            applied: false,
            affinity: 0,
            error: Some(error.to_string()),
        };
    }

    AffinityStatus {
        requested,
        applied: actual == affinity.0,
        affinity: actual,
        error: (actual != affinity.0).then(|| "Windows reported a different display affinity".to_string()),
    }

}

fn hwnd(window: &impl HasWindowHandle) -> Result<HWND, String> {

    let handle = window.window_handle().map_err(|error| error.to_string())?;
    match handle.as_raw() {

        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut c_void)),
        _ => Err("streamproof is only supported on Windows".to_string()),

    }

}

#[cfg(test)]
#[path = "../../tests/unit/platform/streamproof/inline_tests.rs"]
mod tests;
