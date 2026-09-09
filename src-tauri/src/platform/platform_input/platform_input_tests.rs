use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VIRTUAL_KEY,
};

use super::PhysicalKey;
use super::keyboard::{__synthetic_keyboard_marker, keyboard_input};
use super::pulse::key_pulse_gate;
use super::release::KeyboardRelease;

#[test]
fn mouse_bindings_keep_their_button_and_do_not_become_keyboard_scan_codes() {
    use super::{InputRequest, MouseButton, bound_input};
    for (key, button) in [
        (0x01, MouseButton::Left),
        (0x02, MouseButton::Right),
        (0x04, MouseButton::Middle),
        (0x05, MouseButton::Back),
        (0x06, MouseButton::Forward),
    ] {
        assert_eq!(
            bound_input(key, 15, 100).unwrap(),
            InputRequest::TimedMouse {
                button,
                release_ms: 15,
                target_hwnd: 100
            },
        );
    }
    assert!(matches!(
        bound_input(0x46, 15, 100),
        Ok(InputRequest::TimedKey { .. })
    ));
    assert!(bound_input(0x02, 0, 100).is_err());
    assert!(bound_input(0x02, 15, 0).is_err());
}

#[test]
fn right_and_extra_buttons_use_matching_release_events_without_cursor_movement() {
    use super::mouse::button_input;
    use super::{__synthetic_mouse_marker, MouseButton};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT_MOUSE, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP,
    };

    for (button, down_flag, up_flag, data) in [
        (
            MouseButton::Right,
            MOUSEEVENTF_RIGHTDOWN,
            MOUSEEVENTF_RIGHTUP,
            0,
        ),
        (
            MouseButton::Middle,
            MOUSEEVENTF_MIDDLEDOWN,
            MOUSEEVENTF_MIDDLEUP,
            0,
        ),
        (MouseButton::Back, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        (MouseButton::Forward, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
    ] {
        for (released, flag) in [(false, down_flag), (true, up_flag)] {
            let input = button_input(button, released);
            assert_eq!(input.r#type, INPUT_MOUSE);
            // the input discriminator above selects the mouse union member.
            let mouse = unsafe { input.Anonymous.mi };
            assert_eq!(mouse.dwFlags, flag);
            assert_eq!(mouse.mouseData, data);
            assert_eq!((mouse.dx, mouse.dy), (0, 0));
            assert_eq!(mouse.dwExtraInfo, __synthetic_mouse_marker);
        }
    }
}

#[test]
fn mouse_release_preserves_the_button_and_rejects_stale_ownership() {
    use super::MouseButton;
    use super::mouse_release::MouseRelease;

    let release = MouseRelease::default();
    let first = release.claim(MouseButton::Right, 1).unwrap();
    assert!(release.claim(MouseButton::Middle, 2).is_none());
    assert!(release.begin_release(first));
    release.finish_release(first, false);
    assert_eq!(release.current(), Some(first));
    assert!(release.begin_release(first));
    release.finish_release(first, true);
    let next = release.claim(MouseButton::Back, 3).unwrap();
    assert!(!release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), Some(next));
    assert_eq!(next.button, MouseButton::Back);
    release.abandon(next);
    assert_eq!(release.current(), None);
}

#[test]
fn bound_mouse_rejects_other_windows_and_user_held_buttons() {
    use super::mouse::mouse_gate;

    assert!(mouse_gate(100, 100, false).is_ok());
    assert!(mouse_gate(0, 0, false).is_err());
    assert!(mouse_gate(100, 200, false).is_err());
    assert!(mouse_gate(100, 100, true).is_err());
}

const __q_key: PhysicalKey = PhysicalKey {
    scan_code: 0x10,
    extended: false,
};

#[test]
fn keyboard_pulse_uses_scan_codes_and_accepts_the_exact_target() {
    let key = PhysicalKey {
        scan_code: 0x39,
        extended: false,
    };
    let down = keyboard_input(key, false);
    let up = keyboard_input(key, true);
    let down_key = unsafe { down.Anonymous.ki };
    let up_key = unsafe { up.Anonymous.ki };

    assert_eq!(down.r#type, INPUT_KEYBOARD);
    assert_eq!(down_key.wVk, VIRTUAL_KEY(0));
    assert_eq!(down_key.wScan, 0x39);
    assert_eq!(down_key.dwFlags, KEYEVENTF_SCANCODE);
    assert_eq!(down_key.dwExtraInfo, __synthetic_keyboard_marker);
    assert_eq!(up_key.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP);
    assert_eq!(up_key.dwExtraInfo, __synthetic_keyboard_marker);
    let extended = keyboard_input(
        PhysicalKey {
            scan_code: 0x1d,
            extended: true,
        },
        false,
    );
    assert_eq!(
        unsafe { extended.Anonymous.ki }.dwFlags,
        KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY
    );
    assert_eq!(key_pulse_gate(__q_key, 100, 100, false), Ok(()));
}

#[test]
fn failed_release_keeps_ownership_and_bad_pulse_gates_fail_closed() {
    let release = KeyboardRelease::default();
    let first = release.claim(__q_key, 1).unwrap();
    assert!(release.begin_release(first));
    release.finish_release(first, false);
    assert_eq!(release.current(), Some(first));
    assert!(release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), None);
    let second = release.claim(__q_key, 2).unwrap();
    assert!(!release.owns(first));
    assert!(!release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), Some(second));
    assert!(release.begin_release(second));
    release.finish_release(second, false);
    assert_eq!(release.current(), Some(second));
    assert!(release.begin_release(second));
    release.finish_release(second, true);
    assert_eq!(release.current(), None);

    assert_eq!(
        key_pulse_gate(
            PhysicalKey {
                scan_code: 0,
                extended: false,
            },
            100,
            100,
            false,
        ),
        Err("keyboard input target is unavailable")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 0, 0, false),
        Err("keyboard input target is unavailable")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 100, 200, false),
        Err("keyboard input target is not foreground")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 100, 100, true),
        Err("keyboard input key is already physically pressed")
    );
}
