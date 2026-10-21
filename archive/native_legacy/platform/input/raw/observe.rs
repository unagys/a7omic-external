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
    __capture, __count, __enabled, __look_x, __look_y, __lost, __max_duration, __max_events,
    __subclass, Capture, CaptureMode, MacroEvent,
};
use crate::platform::platform_input::{
    __synthetic_keyboard_marker, __synthetic_mouse_marker, PhysicalKey, RecordedInput,
};

pub(super) unsafe extern "system" fn capture_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {

    if message == WM_INPUT && __enabled.load(Ordering::Acquire) {
        if std::panic::catch_unwind(|| observe(lparam)).is_err() {
            __lost.store(true, Ordering::Release);
            __enabled.store(false, Ordering::Release);
        }
        if !__enabled.load(Ordering::Acquire) || __lost.load(Ordering::Acquire) {
            super::aim::wake();
        }
    } else if message == WM_NCDESTROY {
        __enabled.store(false, Ordering::Release);
        // this callback is running on the window's owning thread.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(capture_proc), __subclass) };
    }
    // Tao still receives every original message, including WM_INPUT cleanup.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }

}

fn observe(lparam: LPARAM) {

    if crate::platform::platform_input::input_blocked() {
        __enabled.store(false, Ordering::Release);
        return;
    }
    let Some(mut capture) = __capture.try_lock() else {
        if __enabled.load(Ordering::Acquire) {
            __lost.store(true, Ordering::Release);
        }
        return;
    };
    if unsafe { GetForegroundWindow() }.0 as usize != capture.target {
        __enabled.store(false, Ordering::Release);
        return;
    }
    let Some(started) = capture.started else {
        return;
    };
    let at = started.elapsed();
    if capture.mode == CaptureMode::Record && at >= __max_duration {
        __enabled.store(false, Ordering::Release);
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
        __lost.store(true, Ordering::Release);
        return;
    }
    if capture.mode == CaptureMode::Record
        && raw.header.dwType == RIM_TYPEKEYBOARD.0
        && read as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>()
    {
        let key = unsafe { raw.data.keyboard };
        if key.VKey >= 255
            || key.MakeCode == 0
            || key.MakeCode >= 255
            || capture.excluded.contains(&key.VKey)
            || key.ExtraInformation == __synthetic_keyboard_marker as u32
        {
            return;
        }
        if u32::from(key.Flags) & RI_KEY_E1 != 0 {
            capture.error = Some("this keyboard event cannot be replayed".to_string());
            __enabled.store(false, Ordering::Release);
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
        if mouse.ulExtraInformation == __synthetic_mouse_marker as u32 {
            return;
        }
        if capture.mode == CaptureMode::Look
            && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(2) } >= 0
        {
            return;
        }
        if mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 != 0 {
            capture.error = Some("relative mouse input is required".to_string());
            __enabled.store(false, Ordering::Release);
            return;
        }
        if capture.mode == CaptureMode::Aim {
            aim(&mouse);
            return;
        }
        if capture.mode == CaptureMode::Look {
            let _ = __look_x.fetch_update(Ordering::AcqRel, Ordering::Acquire, |x| {
                Some(x.saturating_add(mouse.lLastX))
            });
            let _ = __look_y.fetch_update(Ordering::AcqRel, Ordering::Acquire, |y| {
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

fn aim(mouse: &RAWMOUSE) {

    use super::{
        __aim_clock, __aim_press_at, __aim_pressed, __aim_right_pressed, __aim_sequence, __aim_x,
        __aim_y,
    };

    // RIM_TYPEMOUSE selected this initialized union member above.
    let buttons = unsafe { mouse.Anonymous.Anonymous }.usButtonFlags;
    if mouse.lLastX == 0 && mouse.lLastY == 0 && buttons & 15 == 0 {
        return;
    }
    __aim_sequence.fetch_add(1, Ordering::AcqRel);
    let _ = __aim_x.fetch_update(Ordering::AcqRel, Ordering::Acquire, |x| {
        Some(x.saturating_add(i64::from(mouse.lLastX)))
    });
    let _ = __aim_y.fetch_update(Ordering::AcqRel, Ordering::Acquire, |y| {
        Some(y.saturating_add(i64::from(mouse.lLastY)))
    });
    if buttons & 1 != 0 {
        let stamp = __aim_clock
            .elapsed()
            .as_nanos()
            .min(u128::from(u64::MAX - 1)) as u64
            + 1;
        __aim_press_at.store(stamp, Ordering::Release);
        __aim_pressed.store(2, Ordering::Release);
    }
    if buttons & 2 != 0 {
        __aim_pressed.store(1, Ordering::Release);
        __aim_press_at.store(0, Ordering::Release);
    }
    if buttons & 4 != 0 {
        __aim_right_pressed.store(2, Ordering::Release);
    }
    if buttons & 8 != 0 {
        __aim_right_pressed.store(1, Ordering::Release);
    }
    __aim_sequence.fetch_add(1, Ordering::Release);

}

fn push(capture: &mut Capture, at: Duration, input: RecordedInput) {

    if capture.clip.events.len() == __max_events {
        __lost.store(true, Ordering::Release);
        __enabled.store(false, Ordering::Release);
        return;
    }
    capture.clip.events.push(MacroEvent { at, input });
    __count.store(capture.clip.events.len(), Ordering::Release);

}
