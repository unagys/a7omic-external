use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VIRTUAL_KEY,
};

use super::PhysicalKey;
use super::keyboard::{__SYNTHETIC_KEYBOARD_MARKER, keyboard_input};
use super::pulse::key_pulse_gate;
use super::quiesce::{InputQuiescenceReceipt, QuiescenceWaiter, finish_quiescence};
use super::release::KeyboardRelease;

const __Q_KEY: PhysicalKey = PhysicalKey {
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
    assert_eq!(down_key.dwExtraInfo, __SYNTHETIC_KEYBOARD_MARKER);
    assert_eq!(up_key.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP);
    assert_eq!(up_key.dwExtraInfo, __SYNTHETIC_KEYBOARD_MARKER);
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
    assert_eq!(key_pulse_gate(__Q_KEY, 100, 100, false), Ok(()));

    let release = KeyboardRelease::default();
    let claim = release.claim(__Q_KEY, 1).unwrap();
    let mouse_pressed = AtomicBool::new(false);
    let release_error = Mutex::new(None);
    let active = std::sync::Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut waiter = Some(QuiescenceWaiter { sender, active });
    let mut receipt = InputQuiescenceReceipt {
        receiver,
        terminal: None,
    };
    finish_quiescence(&mut waiter, &release, &mouse_pressed, &release_error);
    assert_eq!(receipt.poll(), Ok(None));
    assert!(release.begin_release(claim));
    release.finish_release(claim, true);
    finish_quiescence(&mut waiter, &release, &mouse_pressed, &release_error);
    assert_eq!(receipt.poll(), Ok(Some(())));
}

#[test]
fn failed_release_keeps_ownership_and_bad_pulse_gates_fail_closed() {
    let release = KeyboardRelease::default();
    let first = release.claim(__Q_KEY, 1).unwrap();
    assert!(release.begin_release(first));
    release.finish_release(first, false);
    assert_eq!(release.current(), Some(first));
    assert!(release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), None);
    let second = release.claim(__Q_KEY, 2).unwrap();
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
        key_pulse_gate(__Q_KEY, 0, 0, false),
        Err("keyboard input target is unavailable")
    );
    assert_eq!(
        key_pulse_gate(__Q_KEY, 100, 200, false),
        Err("keyboard input target is not foreground")
    );
    assert_eq!(
        key_pulse_gate(__Q_KEY, 100, 100, true),
        Err("keyboard input key is already physically pressed")
    );

    let mouse_pressed = AtomicBool::new(false);
    let release_error = Mutex::new(Some("release failed".to_string()));
    let active = std::sync::Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut waiter = Some(QuiescenceWaiter { sender, active });
    let mut receipt = InputQuiescenceReceipt {
        receiver,
        terminal: None,
    };
    finish_quiescence(&mut waiter, &release, &mouse_pressed, &release_error);
    assert_eq!(receipt.poll(), Err("release failed".to_string()));

    let held = release.claim(__Q_KEY, 3).unwrap();
    let active = std::sync::Arc::new(AtomicBool::new(true));
    let (sender, receiver) = mpsc::sync_channel(1);
    let waiter = QuiescenceWaiter {
        sender,
        active: active.clone(),
    };
    drop(waiter);
    assert!(!active.load(Ordering::Acquire));
    assert_eq!(release.current(), Some(held));
    let mut receipt = InputQuiescenceReceipt {
        receiver,
        terminal: None,
    };
    assert_eq!(
        receipt.poll(),
        Err("input release worker disconnected".to_string())
    );
    release.abandon(held);
}
