use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

const __CLIENT: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const __DOWNLOAD: &str = "https://developer.microsoft.com/en-us/microsoft-edge/webview2/consumer/";

pub fn is_present() -> Result<bool, String> {
    for (root, path) in [
        (
            HKEY_LOCAL_MACHINE,
            format!("SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{__CLIENT}"),
        ),
        (
            HKEY_CURRENT_USER,
            format!("Software\\Microsoft\\EdgeUpdate\\Clients\\{__CLIENT}"),
        ),
    ] {
        if let Some(version) = read_version(root, &path)?
            && valid_version(&version)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn open_download() -> Result<(), String> {
    let verb = wide("open");
    let url = wide(__DOWNLOAD);
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(url.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as usize <= 32 {
        return Err("WebView2 download page could not be opened".to_string());
    }
    Ok(())
}

fn read_version(root: HKEY, path: &str) -> Result<Option<String>, String> {
    let path = wide(path);
    let mut key = HKEY::default();
    let status = unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS {
        return Err("WebView2 registry key could not be opened".to_string());
    }
    let key = OwnedKey(key);
    let name = wide("pv");
    let mut kind = REG_VALUE_TYPE::default();
    let mut bytes = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut bytes),
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS
        || kind != REG_SZ
        || !(2..=512).contains(&bytes)
        || !bytes.is_multiple_of(2)
    {
        return Err("WebView2 registry version is invalid".to_string());
    }
    let mut raw = vec![0u8; bytes as usize];
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(raw.as_mut_ptr()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS || kind != REG_SZ || bytes as usize > raw.len() {
        return Err("WebView2 registry version could not be read".to_string());
    }
    let units = raw[..bytes as usize]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect::<Vec<_>>();
    String::from_utf16(&units)
        .map(Some)
        .map_err(|_| "WebView2 registry version is invalid".to_string())
}

fn valid_version(value: &str) -> bool {
    let parts = value.split('.').collect::<Vec<_>>();
    parts.len() == 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && (part.len() == 1 || !part.starts_with('0'))
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && part.parse::<u32>().is_ok()
        })
        && value != "0.0.0.0"
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

struct OwnedKey(HKEY);

impl Drop for OwnedKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::valid_version;

    #[test]
    fn version_must_be_canonical_and_nonzero() {
        assert!(valid_version("123.0.2420.65"));
        for invalid in ["0.0.0.0", "1", "01.2.3.4", "1.2.x.4", "1.2.3.4.5"] {
            assert!(!valid_version(invalid));
        }
    }
}
