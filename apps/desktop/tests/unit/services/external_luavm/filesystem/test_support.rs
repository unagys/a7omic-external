use super::*;

#[cfg(test)]
pub(super) fn run_workspace_write_hook(path: &Path) {

    let callback = {

        let mut slot = workspace_write_hook().lock();
        if slot.as_ref().is_some_and(|hook| paths_equal(&hook.path, path)) {
            slot.take().map(|hook| hook.callback)
        } else {
            None
        }

    };
    if let Some(callback) = callback {
        callback(path);
    }

}

#[cfg(all(windows, test))]
pub(super) fn open_existing_no_follow(path: &Path, write: bool) -> io::Result<File> {

    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
        OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut access = GENERIC_READ.0 | FILE_READ_ATTRIBUTES.0;
    if write {
        access |= GENERIC_WRITE.0;
    }
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
        .map_err(windows_io_error)?
    };

    Ok(unsafe { File::from_raw_handle(handle.0) })

}
