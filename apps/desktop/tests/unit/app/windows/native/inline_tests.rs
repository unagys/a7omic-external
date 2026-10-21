use windows::Win32::UI::WindowsAndMessaging::{WS_EX_LAYERED, WS_EX_NOACTIVATE};

use super::*;

#[test]
fn cursor_style_keeps_the_layered_surface_alive() {

    let base = (WS_EX_NOACTIVATE.0 | WS_EX_LAYERED.0) as i32;
    let ignored = v2_cursor_ex_style(base, true);
    let interactive = v2_cursor_ex_style(ignored, false);

    assert_eq!(ignored & v2_cursor_style, v2_cursor_style);
    assert_eq!(ignored & base, base);
    assert_ne!(interactive & WS_EX_LAYERED.0 as i32, 0);
    assert_eq!(interactive & WS_EX_TRANSPARENT.0 as i32, 0);
    assert_eq!(interactive, base);

}

#[test]
fn invalid_window_style_reads_and_writes_fail() {

    let missing = HWND(std::ptr::null_mut());

    assert!(read_ex_style(missing).is_err());
    assert!(write_ex_style(missing, v2_cursor_style).is_err());

}
