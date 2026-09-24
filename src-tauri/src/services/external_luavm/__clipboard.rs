use std::mem::size_of;
use std::ptr::copy_nonoverlapping;

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::Owned;

use super::*;

pub(super) const __clipboard_limit: usize = 256 * 1_024;
const __clipboard_allocation_limit: usize = (__clipboard_limit + 1) * size_of::<u16>();
const __cf_unicode_text: u32 = 13;
const __open_attempts: usize = 8;
const __open_retry: Duration = Duration::from_millis(2);

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

struct LockGuard(HGLOBAL);

impl Drop for LockGuard {
    fn drop(&mut self) {
        // GlobalUnlock returning zero is not necessarily an error. thanks win32.
        let _ = unsafe { GlobalUnlock(self.0) };
    }
}

pub(super) fn install_clipboard(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    let read = host.clone();
    globals.set(
        "getclipboard",
        lua.create_function(move |_, ()| read_clipboard(&read))?,
    )?;
    globals.set(
        "setclipboard",
        lua.create_function(move |_, text: String| write_clipboard(&host, &text))?,
    )?;

    Ok(())
}

fn open_clipboard(host: &LuaVmHost) -> mlua::Result<ClipboardGuard> {
    let mut error = None;
    for attempt in 0..__open_attempts {
        host.check()?;
        match unsafe { OpenClipboard(None) } {
            Ok(()) => return Ok(ClipboardGuard),
            Err(next) => error = Some(next),
        }
        if attempt + 1 < __open_attempts {
            std::thread::sleep(__open_retry);
        }
    }

    Err(lua_error(format!(
        "Windows clipboard is busy: {}",
        error.map_or_else(|| "unknown error".to_string(), |error| error.to_string())
    )))
}

fn read_clipboard(host: &LuaVmHost) -> mlua::Result<String> {
    host.require_unsafe("clipboard access")?;
    let _clipboard = open_clipboard(host)?;
    let handle = unsafe { GetClipboardData(__cf_unicode_text) }
        .map_err(|error| lua_error(format!("clipboard does not contain Unicode text: {error}")))?;
    let memory = HGLOBAL(handle.0);
    let bytes = unsafe { GlobalSize(memory) };
    if bytes == 0 || bytes > __clipboard_allocation_limit || bytes % 2 != 0 {
        return Err(lua_error(format!(
            "clipboard text exceeds {__clipboard_limit} bytes or has an invalid allocation"
        )));
    }
    let pointer = unsafe { GlobalLock(memory) };
    if pointer.is_null() {
        return Err(lua_error(format!(
            "clipboard text lock failed: {}",
            windows::core::Error::from_win32()
        )));
    }
    let _lock = LockGuard(memory);
    // clipboard owns this locked allocation for the full slice lifetime.
    let wide = unsafe { std::slice::from_raw_parts(pointer.cast::<u16>(), bytes / 2) };
    let length = wide
        .iter()
        .position(|value| *value == 0)
        .ok_or_else(|| lua_error("clipboard Unicode text is not null terminated"))?;
    let text = String::from_utf16(&wide[..length])
        .map_err(|error| lua_error(format!("clipboard Unicode text is invalid: {error}")))?;
    if text.len() > __clipboard_limit {
        return Err(lua_error(format!(
            "clipboard text exceeds {__clipboard_limit} bytes"
        )));
    }
    host.check()?;

    Ok(text)
}

fn clipboard_wide(text: &str) -> mlua::Result<Vec<u16>> {
    if text.as_bytes().len() > __clipboard_limit || text.contains('\0') {
        return Err(lua_error(format!(
            "clipboard text must be null-free and at most {__clipboard_limit} bytes"
        )));
    }
    let mut wide = text.encode_utf16().collect::<Vec<_>>();
    let bytes = wide
        .len()
        .checked_add(1)
        .and_then(|units| units.checked_mul(size_of::<u16>()))
        .ok_or_else(|| lua_error("clipboard text size overflow"))?;
    if bytes > __clipboard_allocation_limit {
        return Err(lua_error(format!(
            "clipboard text exceeds {__clipboard_limit} UTF-16 bytes"
        )));
    }
    wide.push(0);

    Ok(wide)
}

fn write_clipboard(host: &LuaVmHost, text: &str) -> mlua::Result<()> {
    host.require_unsafe("clipboard access")?;
    let wide = clipboard_wide(text)?;
    let bytes = wide.len() * size_of::<u16>();
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }
        .map_err(|error| lua_error(format!("clipboard allocation failed: {error}")))?;
    let memory = unsafe { Owned::new(memory) };
    let pointer = unsafe { GlobalLock(*memory) };
    if pointer.is_null() {
        return Err(lua_error(format!(
            "clipboard allocation lock failed: {}",
            windows::core::Error::from_win32()
        )));
    }
    // GlobalAlloc reserved exactly this many bytes and both buffers cannot overlap.
    unsafe { copy_nonoverlapping(wide.as_ptr(), pointer.cast::<u16>(), wide.len()) };
    drop(LockGuard(*memory));

    let _clipboard = open_clipboard(host)?;
    unsafe { EmptyClipboard() }
        .map_err(|error| lua_error(format!("clipboard clear failed: {error}")))?;
    unsafe { SetClipboardData(__cf_unicode_text, Some(HANDLE(memory.0))) }
        .map_err(|error| lua_error(format!("clipboard write failed: {error}")))?;
    std::mem::forget(memory);
    host.check()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_is_unicode_bounded_and_null_free() {
        assert_eq!(clipboard_wide("héllo").unwrap().last(), Some(&0));
        assert!(clipboard_wide("bad\0text").is_err());
        assert!(clipboard_wide(&"x".repeat(__clipboard_limit + 1)).is_err());
        assert_eq!(
            clipboard_wide(&"x".repeat(__clipboard_limit))
                .unwrap()
                .len(),
            __clipboard_limit + 1
        );
    }
}
