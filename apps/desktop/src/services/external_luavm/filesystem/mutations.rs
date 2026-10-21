#[cfg(not(windows))]
use super::{fs, open_existing_no_follow, path_is_within};
#[cfg(windows)]
use super::{io, validate_open_directory, windows_io_error};
use super::{
    CapOpenOptions, Dir, File, FollowSymlinks, OpenOptionsFollowExt, Path, PathBuf, Read, WorkspaceFs, Write,
    __workspace_entry_limit, __workspace_file_limit, __workspace_total_limit, lua_error, missing_entries, paths_equal,
    run_workspace_write_hook, validate_open_file, workspace_mutation_lock, workspace_stats, workspace_stats_except,
};

impl WorkspaceFs {
    pub(super) fn create_replacement_file(&self, parent: &Dir) -> io::Result<(PathBuf, File)> {

        loop {

            let name = PathBuf::from(format!(
                ".a7omic-write-{}-{}.tmp",
                std::process::id(),
                uuid::Uuid::new_v4()
            ));
            let mut options = CapOpenOptions::new();
            options.read(true).write(true).create_new(true);
            options.follow(FollowSymlinks::No);
            replacement_file_access(&mut options);
            match parent.open_with(&name, &options) {

                Ok(file) => return Ok((name, file.into_std())),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),

            }

        }

    }

    pub(super) fn write(&self, value: &str, bytes: &[u8], append: bool) -> mlua::Result<()> {

        self.host.require_workspace_write()?;
        if bytes.len() > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace write exceeds {__workspace_file_limit} bytes"
            )));
        }

        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        let (_, entries) = workspace_stats(self.directory.as_ref(), &root).map_err(lua_error)?;
        let added_entries = missing_entries(&root, &path).map_err(lua_error)?;
        if entries.checked_add(added_entries).is_none_or(|entries| entries > __workspace_entry_limit) {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        let parent = path.parent().ok_or_else(|| lua_error("external LuaVM workspace file has no parent"))?;
        let parent_relative = parent.strip_prefix(&root).map_err(lua_error)?;
        self.create_directories(parent_relative)?;

        let mut replacement = if append {
            Vec::new()
        } else {
            Vec::with_capacity(bytes.len())
        };
        match self.open_file(&relative, false) {

            Ok(file) => {

                let old_size = usize::try_from(validate_open_file(&file, &root, &path).map_err(lua_error)?)
                    .map_err(|_| lua_error("external LuaVM workspace file size overflow"))?;
                if append {

                    replacement.reserve(old_size.saturating_add(bytes.len()));
                    file.take((__workspace_file_limit + 1) as u64).read_to_end(&mut replacement).map_err(lua_error)?;
                    if replacement.len() != old_size {
                        return Err(lua_error("external LuaVM workspace append source changed while reading"));
                    }

                }
                run_workspace_write_hook(&path);

            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(lua_error(error)),

        }
        replacement.extend_from_slice(bytes);
        let new_size = replacement.len();
        if new_size > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }
        let (total, _) = workspace_stats_except(self.directory.as_ref(), &root, Some(&relative)).map_err(lua_error)?;
        let next_total =
            total.checked_add(new_size).ok_or_else(|| lua_error("external LuaVM workspace size overflow"))?;
        if next_total > __workspace_total_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_total_limit} bytes"
            )));
        }
        let parent_directory = self.open_directory(parent_relative, true)?;
        let (temporary_name, mut file) = self.create_replacement_file(&parent_directory).map_err(lua_error)?;
        let temporary_path = parent.join(&temporary_name);
        let result = (|| -> Result<(), String> {

            file.write_all(&replacement).map_err(|error| error.to_string())?;
            file.flush().map_err(|error| error.to_string())?;
            file.sync_data().map_err(|error| error.to_string())?;
            let written = validate_open_file(&file, &root, &temporary_path)?;
            if written != new_size as u64 {
                return Err("external LuaVM workspace write verification failed".to_string());
            }
            let file_name =
                relative.file_name().ok_or_else(|| "external LuaVM workspace file name is missing".to_string())?;
            replace_open_file(&file, &parent_directory, &temporary_name, file_name)?;
            validate_open_file(&file, &root, &path)?;
            Ok(())

        })();
        if let Err(error) = result {

            if let Err(cleanup) = mark_open_entry_for_delete(&file) {
                return Err(lua_error(format!(
                    "{error}; replacement cleanup failed: {cleanup}"
                )));
            }
            return Err(lua_error(error));

        }

        Ok(())

    }

    pub(super) fn make_folder(&self, value: &str) -> mlua::Result<()> {

        self.host.require_workspace_write()?;
        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, false, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        let (_, entries) = workspace_stats(self.directory.as_ref(), &root).map_err(lua_error)?;
        let added_entries = missing_entries(&root, &path).map_err(lua_error)?;
        if entries.checked_add(added_entries).is_none_or(|entries| entries > __workspace_entry_limit) {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        self.create_directories(&relative)?;

        Ok(())

    }

    pub(super) fn delete_file(&self, value: &str) -> mlua::Result<()> {

        self.host.require_workspace_delete()?;
        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(relative);
        delete_workspace_file(&path, &root).map_err(lua_error)?;

        Ok(())

    }

    pub(super) fn delete_folder(&self, value: &str) -> mlua::Result<()> {

        self.host.require_workspace_delete()?;
        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, false, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        if paths_equal(&path, &root) {
            return Err(lua_error("external LuaVM workspace root cannot be deleted"));
        }
        {

            let directory = self.open_directory(&relative, false)?;
            if directory.entries().map_err(lua_error)?.next().is_some() {
                return Err(lua_error("external LuaVM workspace folders must be empty before deletion"));
            }

        }
        delete_workspace_directory(&path, &root).map_err(lua_error)?;

        Ok(())

    }
}

#[cfg(windows)]
fn replacement_file_access(options: &mut CapOpenOptions) {

    use cap_std::fs::OpenOptionsExt;
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        DELETE, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    options.access_mode(GENERIC_READ.0 | GENERIC_WRITE.0 | DELETE.0 | FILE_READ_ATTRIBUTES.0);
    options.share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);

}

#[cfg(not(windows))]
fn replacement_file_access(_options: &mut CapOpenOptions) {}

#[cfg(windows)]
fn open_delete_no_follow(path: &Path, directory: bool) -> io::Result<File> {

    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Storage::FileSystem::{
        CreateFileW, DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let access = DELETE.0 | FILE_READ_ATTRIBUTES.0 | if directory { FILE_LIST_DIRECTORY.0 } else { 0 };
    let mut flags = FILE_FLAG_OPEN_REPARSE_POINT;
    if directory {
        flags |= FILE_FLAG_BACKUP_SEMANTICS;
    }
    let handle = unsafe {
        CreateFileW(PCWSTR(wide.as_ptr()), access, FILE_SHARE_READ, None, OPEN_EXISTING, flags, None)
            .map_err(windows_io_error)?
    };

    Ok(unsafe { File::from_raw_handle(handle.0) })

}

#[cfg(windows)]
fn replace_open_file(
    file: &File,
    parent: &Dir,
    _temporary_name: &Path,
    destination_name: &std::ffi::OsStr,
) -> Result<(), String> {

    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;

    use windows::Wdk::Storage::FileSystem::{FILE_RENAME_INFORMATION, FileRenameInformation, NtSetInformationFile};
    use windows::Win32::Foundation::{HANDLE, RtlNtStatusToDosError};
    use windows::Win32::System::IO::IO_STATUS_BLOCK;

    let parent = parent.try_clone().map_err(|error| error.to_string())?.into_std_file();
    let name = destination_name.encode_wide().collect::<Vec<_>>();
    let name_offset = std::mem::offset_of!(FILE_RENAME_INFORMATION, FileName);
    let byte_length = name_offset
        .checked_add(
            name.len()
                .checked_mul(std::mem::size_of::<u16>())
                .ok_or_else(|| "workspace replacement name is too long".to_string())?,
        )
        .ok_or_else(|| "workspace replacement request is too large".to_string())?;
    let word_length = byte_length.div_ceil(std::mem::size_of::<usize>());
    let mut buffer = vec![0_usize; word_length];
    unsafe {

        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFORMATION>();
        (*info).Anonymous.ReplaceIfExists = true;
        (*info).RootDirectory = HANDLE(parent.as_raw_handle());
        (*info).FileNameLength = u32::try_from(name.len() * std::mem::size_of::<u16>())
            .map_err(|_| "workspace replacement name is too long".to_string())?;
        std::ptr::copy_nonoverlapping(
            name.as_ptr().cast::<u8>(),
            buffer.as_mut_ptr().cast::<u8>().add(name_offset),
            name.len() * std::mem::size_of::<u16>(),
        );
        let mut status_block = IO_STATUS_BLOCK::default();
        let status = NtSetInformationFile(
            HANDLE(file.as_raw_handle()),
            &mut status_block,
            buffer.as_ptr().cast(),
            u32::try_from(byte_length).map_err(|_| "workspace replacement request is too large".to_string())?,
            FileRenameInformation,
        );
        if !status.is_ok() {

            let error = io::Error::from_raw_os_error(RtlNtStatusToDosError(status) as i32);
            return Err(format!("workspace handle replacement failed: {error}"));

        }

    }

    Ok(())

}

#[cfg(not(windows))]
fn replace_open_file(
    _file: &File,
    parent: &Dir,
    temporary_name: &Path,
    destination_name: &std::ffi::OsStr,
) -> Result<(), String> {

    parent
        .rename(temporary_name, parent, Path::new(destination_name))
        .map_err(|error| error.to_string())

}

#[cfg(windows)]
fn mark_open_entry_for_delete(file: &File) -> Result<(), String> {

    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle};

    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            u32::try_from(std::mem::size_of_val(&disposition))
                .map_err(|_| "workspace delete request is too large".to_string())?,
        )
        .map_err(|error| format!("workspace handle delete failed: {error}"))?;
    }

    Ok(())

}

#[cfg(not(windows))]
fn mark_open_entry_for_delete(_file: &File) -> Result<(), String> {

    Err("workspace handle deletion is unavailable".to_string())

}

#[cfg(windows)]
fn delete_workspace_file(path: &Path, root: &Path) -> Result<(), String> {

    let file = open_delete_no_follow(path, false).map_err(|error| error.to_string())?;
    validate_open_file(&file, root, path)?;
    mark_open_entry_for_delete(&file)

}

#[cfg(not(windows))]
fn delete_workspace_file(path: &Path, root: &Path) -> Result<(), String> {

    let file = open_existing_no_follow(path, true).map_err(|error| error.to_string())?;
    validate_open_file(&file, root, path)?;
    fs::remove_file(path).map_err(|error| error.to_string())

}

#[cfg(windows)]
fn delete_workspace_directory(path: &Path, root: &Path) -> Result<(), String> {

    let file = open_delete_no_follow(path, true).map_err(|error| error.to_string())?;
    validate_open_directory(&file, root, path, false)?;
    mark_open_entry_for_delete(&file)

}

#[cfg(not(windows))]
fn delete_workspace_directory(path: &Path, root: &Path) -> Result<(), String> {

    let opened = fs::canonicalize(path).map_err(|error| error.to_string())?;
    if !path_is_within(&opened, root) || paths_equal(&opened, root) {
        return Err("external LuaVM workspace directory escapes its root".to_string());
    }
    fs::remove_dir(path).map_err(|error| error.to_string())

}
