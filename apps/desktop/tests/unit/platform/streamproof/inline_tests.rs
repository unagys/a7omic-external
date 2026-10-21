use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
use windows::core::w;

use super::*;

#[test]
fn toggles_display_affinity_on_owned_window() {

    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Fatomic affinity test"),
            WS_POPUP,
            0,
            0,
            64,
            64,
            None,
            None,
            None,
            None,
        )
        .expect("test window should be created")
    };

    let excluded = apply_hwnd(window, true);
    assert!(excluded.applied, "{:?}", excluded.error);
    assert_eq!(excluded.affinity, WDA_EXCLUDEFROMCAPTURE.0);

    let visible = apply_hwnd(window, false);
    assert!(visible.applied, "{:?}", visible.error);
    assert_eq!(visible.affinity, WDA_NONE.0);

    unsafe { DestroyWindow(window).expect("test window should be destroyed") };

}
