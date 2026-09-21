use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

pub(crate) fn open_uri(uri: &str) -> Result<(), String> {
    let uri = HSTRING::from(uri);
    // ShellExecuteW only borrows these owned UTF-16 values for this call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &uri,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code <= 32 {
        return Err(format!("Windows could not open the Roblox link ({code})"));
    }

    Ok(())
}
