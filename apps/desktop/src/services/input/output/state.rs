#![allow(non_upper_case_globals)]

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

static blocked_flag: AtomicBool = AtomicBool::new(false);

pub(crate) fn input_blocked() -> bool {

    blocked_flag.load(Ordering::Acquire)

}

pub(crate) fn set_input_blocked(blocked: bool) {

    blocked_flag.store(blocked, Ordering::Release);

}

pub(crate) fn input_idle_for() -> Result<Duration, String> {

    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };

    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return Err("Windows input idle time is unavailable".to_string());
    }

    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    Ok(Duration::from_millis(u64::from(now.wrapping_sub(info.dwTime))))

}
