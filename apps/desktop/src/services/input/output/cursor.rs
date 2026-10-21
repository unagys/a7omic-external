use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, WindowFromPoint,
};

use crate::shared::math::Vec2;

pub(crate) fn client_position(hwnd: HWND) -> Option<Vec2> {

    let mut point = POINT::default();
    unsafe {

        GetCursorPos(&mut point).ok()?;
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return None;
        }

    }

    Some(Vec2 { x: point.x as f32, y: point.y as f32 })

}

pub(crate) fn target_input_ready(target_hwnd: usize) -> bool {

    // a foreground game can still have another window under the cursor.
    let foreground_hwnd = unsafe { GetForegroundWindow() }.0 as usize;
    if target_hwnd == 0 || foreground_hwnd != target_hwnd {
        return false;
    }

    let hwnd = HWND(target_hwnd as *mut _);
    let mut point = POINT::default();
    let mut client = RECT::default();
    let pointer_root = unsafe {

        // output pointers refer to initialized stack values; invalid handles fail closed.
        if GetCursorPos(&mut point).is_err() {
            return false;
        }
        let root = GetAncestor(WindowFromPoint(point), GA_ROOT).0 as usize;
        if root != target_hwnd
            || GetClientRect(hwnd, &mut client).is_err()
            || !ScreenToClient(hwnd, &mut point).as_bool()
        {
            return false;
        }
        root

    };

    let foreground_hwnd = unsafe { GetForegroundWindow() }.0 as usize;
    target_gate(target_hwnd, foreground_hwnd, pointer_root, point, client)

}

pub(crate) fn target_foreground_ready(target_hwnd: usize) -> bool {

    foreground_gate(target_hwnd, || unsafe { GetForegroundWindow() }.0 as usize)

}

pub(super) fn foreground_gate(target: usize, foreground: impl FnOnce() -> usize) -> bool {

    // keyboard delivery follows focus; pointer requests validate hit ownership at dispatch.
    target != 0 && foreground() == target

}

pub(super) fn target_gate(target: usize, foreground: usize, pointer_root: usize, point: POINT, client: RECT) -> bool {

    target != 0
        && foreground == target
        && pointer_root == target
        && point.x >= client.left
        && point.y >= client.top
        && point.x < client.right
        && point.y < client.bottom

}
