use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::shared::shared_math::Vec2;

pub(crate) fn client_position(hwnd: HWND) -> Option<Vec2> {
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).ok()?;
        if !ScreenToClient(hwnd, &mut point).as_bool() {
            return None;
        }
    }
    Some(Vec2 {
        x: point.x as f32,
        y: point.y as f32,
    })
}
