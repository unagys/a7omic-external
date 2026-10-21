use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW, VIRTUAL_KEY,
};

use super::types::PhysicalKey;

#[allow(non_upper_case_globals)]
pub(crate) const synthetic_keyboard_marker: usize = 0x4641_544F_4D49_4303;

pub(crate) fn key_down(key: u16) -> bool {

    // Win32 reads the current key state without borrowing caller memory.
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }

}

pub(crate) fn physical_key(virtual_key: u16) -> Result<PhysicalKey, String> {

    let mapped = unsafe { MapVirtualKeyW(u32::from(virtual_key), MAPVK_VK_TO_VSC_EX) };
    let scan_code = (mapped & 0xFF) as u16;
    (scan_code != 0)
        .then_some(PhysicalKey { scan_code, extended: mapped & 0xFF00 != 0 })
        .ok_or_else(|| format!("no scan code for virtual key {virtual_key}"))

}

pub(super) fn physical_key_is_down(key: PhysicalKey) -> Result<bool, String> {

    let scan_code = u32::from(key.scan_code) | if key.extended { 0xE000 } else { 0 };
    let virtual_key = unsafe { MapVirtualKeyW(scan_code, MAPVK_VSC_TO_VK_EX) };
    if virtual_key == 0 {
        return Err("keyboard scan code could not be mapped".to_string());
    }
    Ok(unsafe { GetAsyncKeyState(virtual_key as i32) as u16 & 0x8000 != 0 })

}

pub(super) fn keyboard_input(key: PhysicalKey, released: bool) -> INPUT {

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: key.scan_code,
                dwFlags: KEYEVENTF_SCANCODE
                    | if key.extended {
                        KEYEVENTF_EXTENDEDKEY
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    }
                    | if released {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                dwExtraInfo: synthetic_keyboard_marker,
                ..Default::default()
            },
        },
    }

}
