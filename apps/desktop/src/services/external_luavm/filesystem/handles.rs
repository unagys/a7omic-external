#[cfg(not(windows))]
use super::{OpenOptions, fs};
#[cfg(windows)]
use super::normalize_windows_path;
use super::{File, Path, PathBuf, io, is_link_or_reparse, path_is_within, paths_equal};

#[cfg(not(windows))]
pub(super) fn open_existing_no_follow(path: &Path, write: bool) -> io::Result<File> {

    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"));
    }
    OpenOptions::new().read(true).write(write).open(path)

}

pub(super) fn validate_open_file(file: &File, root: &Path, path: &Path) -> Result<u64, String> {

    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() || is_link_or_reparse(&metadata) {
        return Err("external LuaVM workspace path is not a regular file".to_string());
    }
    reject_open_file_links(file)?;
    let opened = opened_path(file, path)?;
    if !path_is_within(&opened, root) || paths_equal(&opened, root) || !paths_equal(&opened, path) {
        return Err("external LuaVM workspace file escapes its root".to_string());
    }

    Ok(metadata.len())

}

pub(super) fn validate_open_directory(file: &File, root: &Path, path: &Path, allow_root: bool) -> Result<(), String> {

    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_dir() || is_link_or_reparse(&metadata) {
        return Err("external LuaVM workspace path is not a regular directory".to_string());
    }
    let opened = opened_path(file, path)?;
    if !path_is_within(&opened, root) || (!allow_root && paths_equal(&opened, root)) || !paths_equal(&opened, path) {
        return Err("external LuaVM workspace directory escapes its root".to_string());
    }

    Ok(())

}

#[cfg(windows)]
fn reject_open_file_links(file: &File) -> Result<(), String> {

    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};

    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information)
            .map_err(|error| format!("workspace file handle inspection failed: {error}"))?;
    }
    if information.nNumberOfLinks != 1 || information.dwFileAttributes & 0x400 != 0 {
        return Err("external LuaVM workspace hard links are unavailable".to_string());
    }

    Ok(())

}

#[cfg(not(windows))]
fn reject_open_file_links(_file: &File) -> Result<(), String> {

    Ok(())

}

#[cfg(windows)]
fn opened_path(file: &File, _path: &Path) -> Result<PathBuf, String> {

    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FILE_NAME_NORMALIZED, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, VOLUME_NAME_DOS,
    };

    let mut buffer = vec![0_u16; 1_024];
    loop {

        let length = unsafe {
            GetFinalPathNameByHandleW(
                HANDLE(file.as_raw_handle()),
                &mut buffer,
                GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
            )
        } as usize;
        if length == 0 {
            return Err(format!(
                "workspace file handle path inspection failed: {}",
                io::Error::last_os_error()
            ));
        }
        if length < buffer.len() {
            return Ok(normalize_windows_path(&PathBuf::from(OsString::from_wide(&buffer[..length]))));
        }
        let capacity = length
            .checked_add(1)
            .filter(|capacity| *capacity <= 32_768)
            .ok_or_else(|| "workspace file handle path is too long".to_string())?;
        buffer.resize(capacity, 0);

    }

}

#[cfg(not(windows))]
fn opened_path(_file: &File, path: &Path) -> Result<PathBuf, String> {

    fs::canonicalize(path).map_err(|error| error.to_string())

}

#[cfg(windows)]
pub(super) fn windows_io_error(error: windows::core::Error) -> io::Error {

    let raw = (error.code().0 as u32 & 0xffff) as i32;
    io::Error::from_raw_os_error(raw)

}
