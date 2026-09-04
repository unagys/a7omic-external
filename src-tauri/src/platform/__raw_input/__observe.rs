use std::mem::size_of;
use std::sync::atomic::Ordering;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTHEADER, RAWKEYBOARD,
    RAWMOUSE, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, RI_KEY_BREAK, RI_KEY_E0, RI_KEY_E1, RI_MOUSE_HWHEEL, RI_MOUSE_WHEEL,
    WM_INPUT, WM_NCDESTROY,
};

use super::{
    __CAPTURE, __COUNT, __ENABLED, __LOOK_X, __LOOK_Y, __LOST, __MAX_DURATION, __MAX_EVENTS,
    __SUBCLASS, Capture, MacroEvent,
};
use crate::platform::platform_input::{
    __SYNTHETIC_KEYBOARD_MARKER, __SYNTHETIC_MOUSE_MARKER, PhysicalKey, RecordedInput,
};

pub(super) unsafe extern "system" fn capture_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_INPUT && __ENABLED.load(Ordering::Acquire) {
        if std::panic::catch_unwind(|| observe(lparam)).is_err() {
            __LOST.store(true, Ordering::Release);
            __ENABLED.store(false, Ordering::Release);
        }
    } else if message == WM_NCDESTROY {
        __ENABLED.store(false, Ordering::Release);
        // this callback is running on the window's owning thread.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(capture_proc), __SUBCLASS) };
    }
    // Tao still receives every original message, including WM_INPUT cleanup.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn observe(lparam: LPARAM) {
    if crate::platform::platform_input::input_blocked() {
        __ENABLED.store(false, Ordering::Release);
        return;
    }
    let Some(mut capture) = __CAPTURE.try_lock() else {
        if __ENABLED.load(Ordering::Acquire) {
            __LOST.store(true, Ordering::Release);
        }
        return;
    };
    if unsafe { GetForegroundWindow() }.0 as usize != capture.target {
        __ENABLED.store(false, Ordering::Release);
        return;
    }
    let Some(started) = capture.started else {
        return;
    };
    let at = started.elapsed();
    if !capture.look && at >= __MAX_DURATION {
        __ENABLED.store(false, Ordering::Release);
        return;
    }
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // RAWINPUT provides aligned storage; the header selects the initialized union member.
    let read = unsafe {
        GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_INPUT,
            Some((&mut raw as *mut RAWINPUT).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if read == u32::MAX {
        __LOST.store(true, Ordering::Release);
        return;
    }
    if !capture.look
        && raw.header.dwType == RIM_TYPEKEYBOARD.0
        && read as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>()
    {
        let key = unsafe { raw.data.keyboard };
        if key.VKey >= 255
            || key.MakeCode == 0
            || key.MakeCode >= 255
            || capture.excluded.contains(&key.VKey)
            || key.ExtraInformation == __SYNTHETIC_KEYBOARD_MARKER as u32
        {
            return;
        }
        if u32::from(key.Flags) & RI_KEY_E1 != 0 {
            capture.error = Some("this keyboard event cannot be replayed".to_string());
            __ENABLED.store(false, Ordering::Release);
            return;
        }
        let pressed = u32::from(key.Flags) & RI_KEY_BREAK == 0;
        let index = usize::from(key.MakeCode)
            + if u32::from(key.Flags) & RI_KEY_E0 != 0 {
                256
            } else {
                0
            };
        if capture.keys[index] == pressed {
            return;
        }
        capture.keys[index] = pressed;
        push(
            &mut capture,
            at,
            RecordedInput::Key {
                key: PhysicalKey {
                    scan_code: key.MakeCode,
                    extended: u32::from(key.Flags) & RI_KEY_E0 != 0,
                },
                pressed,
            },
        );
    } else if raw.header.dwType == RIM_TYPEMOUSE.0
        && read as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>()
    {
        let mouse = unsafe { raw.data.mouse };
        if mouse.ulExtraInformation == __SYNTHETIC_MOUSE_MARKER as u32 {
            return;
        }
        if capture.look
            && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(2) } >= 0
        {
            return;
        }
        if mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 != 0 {
            capture.error = Some("relative mouse input is required".to_string());
            __ENABLED.store(false, Ordering::Release);
            return;
        }
        if capture.look {
            let _ = __LOOK_X.fetch_update(Ordering::AcqRel, Ordering::Acquire, |x| {
                Some(x.saturating_add(mouse.lLastX))
            });
            let _ = __LOOK_Y.fetch_update(Ordering::AcqRel, Ordering::Acquire, |y| {
                Some(y.saturating_add(mouse.lLastY))
            });
            return;
        }
        if mouse.lLastX != 0 || mouse.lLastY != 0 {
            push(
                &mut capture,
                at,
                RecordedInput::Move {
                    x: mouse.lLastX,
                    y: mouse.lLastY,
                },
            );
        }
        let buttons = unsafe { mouse.Anonymous.Anonymous };
        for button in 0..5 {
            if capture
                .excluded
                .contains(&[1, 2, 4, 5, 6][usize::from(button)])
            {
                continue;
            }
            for pressed in [true, false] {
                let flag = 1 << (button * 2 + u8::from(!pressed));
                if buttons.usButtonFlags & flag != 0
                    && (capture.buttons & (1 << button) != 0) != pressed
                {
                    if pressed {
                        capture.buttons |= 1 << button;
                    } else {
                        capture.buttons &= !(1 << button);
                    }
                    push(&mut capture, at, RecordedInput::Button { button, pressed });
                }
            }
        }
        for (flag, horizontal) in [(RI_MOUSE_WHEEL, false), (RI_MOUSE_HWHEEL, true)] {
            if u32::from(buttons.usButtonFlags) & flag != 0 {
                push(
                    &mut capture,
                    at,
                    RecordedInput::Wheel {
                        delta: buttons.usButtonData as i16,
                        horizontal,
                    },
                );
            }
        }
    }
}

fn push(capture: &mut Capture, at: Duration, input: RecordedInput) {
    if capture.clip.events.len() == __MAX_EVENTS {
        __LOST.store(true, Ordering::Release);
        __ENABLED.store(false, Ordering::Release);
        return;
    }
    capture.clip.events.push(MacroEvent { at, input });
    __COUNT.store(capture.clip.events.len(), Ordering::Release);
}
