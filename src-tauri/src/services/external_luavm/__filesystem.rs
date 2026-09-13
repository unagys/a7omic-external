#[cfg(not(windows))]
use std::fs::OpenOptions;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions as CapOpenOptions};

use super::*;

pub(super) const __workspace_file_limit: usize = 1 * 1_024 * 1_024;
pub(super) const __workspace_total_limit: usize = 16 * 1_024 * 1_024;
const __workspace_entry_limit: usize = 4_096;
const __workspace_list_limit: usize = 512;
const __workspace_path_limit: usize = 240;
const __workspace_depth_limit: usize = 16;
const __file_extensions: &[&str] = &[
    "lua", "luau", "txt", "json", "cfg", "dat", "ini", "md", "csv", "log",
];

fn workspace_mutation_lock() -> &'static Mutex<()> {
    static __lock: OnceLock<Mutex<()>> = OnceLock::new();

    __lock.get_or_init(|| Mutex::new(()))
}

#[cfg(windows)]
fn restrict_file_sharing(options: &mut CapOpenOptions) {
    use cap_std::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

    options.share_mode(FILE_SHARE_READ.0);
}

#[cfg(not(windows))]
fn restrict_file_sharing(_options: &mut CapOpenOptions) {}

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

#[cfg(test)]
struct WorkspaceWriteHook {
    path: PathBuf,
    callback: Box<dyn FnOnce(&Path) + Send>,
}

#[cfg(test)]
fn workspace_write_hook() -> &'static Mutex<Option<WorkspaceWriteHook>> {
    static __hook: OnceLock<Mutex<Option<WorkspaceWriteHook>>> = OnceLock::new();

    __hook.get_or_init(|| Mutex::new(None))
}

#[cfg(test)]
pub(super) fn set_workspace_write_hook(
    path: PathBuf,
    callback: impl FnOnce(&Path) + Send + 'static,
) {
    let mut slot = workspace_write_hook().lock();
    assert!(slot.is_none(), "workspace write hook is already installed");
    *slot = Some(WorkspaceWriteHook {
        path,
        callback: Box::new(callback),
    });
}

#[cfg(test)]
fn run_workspace_write_hook(path: &Path) {
    let callback = {
        let mut slot = workspace_write_hook().lock();
        if slot
            .as_ref()
            .is_some_and(|hook| paths_equal(&hook.path, path))
        {
            slot.take().map(|hook| hook.callback)
        } else {
            None
        }
    };
    if let Some(callback) = callback {
        callback(path);
    }
}

#[cfg(not(test))]
fn run_workspace_write_hook(_path: &Path) {}

#[derive(Clone)]
struct WorkspaceFs {
    host: LuaVmHost,
    root: Arc<PathBuf>,
    directory: Arc<Dir>,
}

impl WorkspaceFs {
    fn new(host: LuaVmHost) -> mlua::Result<Self> {
        host.check()?;
        let (root, directory) =
            open_workspace_root(host.workspace_root.as_path()).map_err(lua_error)?;

        Ok(Self {
            host,
            root: Arc::new(root),
            directory: Arc::new(directory),
        })
    }

    fn root(&self) -> mlua::Result<PathBuf> {
        self.host.check()?;

        Ok(self.root.as_ref().clone())
    }

    fn relative(&self, value: &str, file: bool, allow_root: bool) -> mlua::Result<PathBuf> {
        self.host.check()?;

        clean_relative(value, file, allow_root).map_err(lua_error)
    }

    fn open_file(&self, relative: &Path, write: bool) -> io::Result<File> {
        let mut options = CapOpenOptions::new();
        options.read(true).write(write);
        options.follow(FollowSymlinks::No);
        restrict_file_sharing(&mut options);

        self.directory
            .open_with(relative, &options)
            .map(cap_std::fs::File::into_std)
    }

    fn create_replacement_file(&self, parent: &Dir) -> io::Result<(PathBuf, File)> {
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

    fn open_directory(&self, relative: &Path, allow_root: bool) -> mlua::Result<Dir> {
        let directory = if relative.as_os_str().is_empty() {
            self.directory.try_clone().map_err(lua_error)?
        } else {
            self.directory.open_dir(relative).map_err(lua_error)?
        };
        let handle = directory.try_clone().map_err(lua_error)?.into_std_file();
        let path = self.root.join(relative);
        validate_open_directory(&handle, self.root.as_path(), &path, allow_root)
            .map_err(lua_error)?;

        Ok(directory)
    }

    fn create_directories(&self, relative: &Path) -> mlua::Result<()> {
        if relative.as_os_str().is_empty() {
            return Ok(());
        }
        self.directory.create_dir_all(relative).map_err(lua_error)?;
        self.open_directory(relative, false)?;

        Ok(())
    }

    fn read(&self, value: &str) -> mlua::Result<Vec<u8>> {
        let _workspace = workspace_mutation_lock().lock();
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        let file = self.open_file(&relative, false).map_err(lua_error)?;
        let length = validate_open_file(&file, &root, &path).map_err(lua_error)?;
        if length > __workspace_file_limit as u64 {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }
        let mut bytes = Vec::with_capacity(length as usize);
        file.take((__workspace_file_limit + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(lua_error)?;
        if bytes.len() > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }

        Ok(bytes)
    }

    fn module_key(&self, value: &str) -> mlua::Result<String> {
        let extension = Path::new(value.trim())
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| lua_error("external LuaVM module file extension is required"))?;
        if !matches!(extension.as_str(), "lua" | "luau") {
            return Err(lua_error(format!(
                "external LuaVM module .{extension} files are unavailable"
            )));
        }
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        let file = match self.open_file(&relative, false) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(lua_error("external LuaVM module file does not exist"));
            }
            Err(error) => return Err(lua_error(error)),
        };
        if validate_open_file(&file, &root, &path).is_err() {
            return Err(lua_error("external LuaVM module file does not exist"));
        }

        Ok(relative.to_string_lossy().replace('\\', "/"))
    }

    fn write(&self, value: &str, bytes: &[u8], append: bool) -> mlua::Result<()> {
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
        if entries
            .checked_add(added_entries)
            .is_none_or(|entries| entries > __workspace_entry_limit)
        {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        let parent = path
            .parent()
            .ok_or_else(|| lua_error("external LuaVM workspace file has no parent"))?;
        let parent_relative = parent.strip_prefix(&root).map_err(lua_error)?;
        self.create_directories(parent_relative)?;
        let mut replacement = if append {
            Vec::new()
        } else {
            Vec::with_capacity(bytes.len())
        };
        match self.open_file(&relative, false) {
            Ok(file) => {
                let old_size =
                    usize::try_from(validate_open_file(&file, &root, &path).map_err(lua_error)?)
                        .map_err(|_| lua_error("external LuaVM workspace file size overflow"))?;
                if append {
                    replacement.reserve(old_size.saturating_add(bytes.len()));
                    file.take((__workspace_file_limit + 1) as u64)
                        .read_to_end(&mut replacement)
                        .map_err(lua_error)?;
                    if replacement.len() != old_size {
                        return Err(lua_error(
                            "external LuaVM workspace append source changed while reading",
                        ));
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
        let (total, _) = workspace_stats_except(self.directory.as_ref(), &root, Some(&relative))
            .map_err(lua_error)?;
        let next_total = total
            .checked_add(new_size)
            .ok_or_else(|| lua_error("external LuaVM workspace size overflow"))?;
        if next_total > __workspace_total_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_total_limit} bytes"
            )));
        }
        let parent_directory = self.open_directory(parent_relative, true)?;
        let (temporary_name, mut file) = self
            .create_replacement_file(&parent_directory)
            .map_err(lua_error)?;
        let temporary_path = parent.join(&temporary_name);
        let result = (|| -> Result<(), String> {
            file.write_all(&replacement)
                .map_err(|error| error.to_string())?;
            file.flush().map_err(|error| error.to_string())?;
            file.sync_data().map_err(|error| error.to_string())?;
            let written = validate_open_file(&file, &root, &temporary_path)?;
            if written != new_size as u64 {
                return Err("external LuaVM workspace write verification failed".to_string());
            }
            let file_name = relative
                .file_name()
                .ok_or_else(|| "external LuaVM workspace file name is missing".to_string())?;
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

    fn list(&self, value: Option<&str>) -> mlua::Result<Vec<String>> {
        let _workspace = workspace_mutation_lock().lock();
        let relative = self.relative(value.unwrap_or(""), false, true)?;
        let directory = self.open_directory(&relative, true)?;
        let mut values = Vec::new();
        for entry in directory.entries().map_err(lua_error)? {
            self.host.guard.check()?;
            let entry = entry.map_err(lua_error)?;
            let child = relative.join(entry.file_name());
            let path = self.root.join(&child);
            let metadata = fs::symlink_metadata(&path).map_err(lua_error)?;
            if is_link_or_reparse(&metadata) {
                continue;
            }
            values.push(child.to_string_lossy().replace('\\', "/"));
            if values.len() > __workspace_list_limit {
                return Err(lua_error(format!(
                    "external LuaVM workspace list exceeds {__workspace_list_limit} entries"
                )));
            }
        }
        values.sort_unstable();

        Ok(values)
    }

    fn is_file(&self, value: &str) -> mlua::Result<bool> {
        let _workspace = workspace_mutation_lock().lock();
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        match self.open_file(&relative, false) {
            Ok(file) => Ok(validate_open_file(&file, &root, &path).is_ok()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(lua_error(error)),
        }
    }

    fn is_folder(&self, value: &str) -> mlua::Result<bool> {
        let _workspace = workspace_mutation_lock().lock();
        let relative = self.relative(value, false, false)?;
        match self.directory.open_dir(&relative) {
            Ok(directory) => {
                let handle = directory.try_clone().map_err(lua_error)?.into_std_file();
                let path = self.root.join(&relative);

                Ok(validate_open_directory(&handle, self.root.as_path(), &path, false).is_ok())
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(lua_error(error)),
        }
    }

    fn make_folder(&self, value: &str) -> mlua::Result<()> {
        self.host.require_workspace_write()?;
        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, false, false)?;
        let root = self.root()?;
        let path = root.join(&relative);
        let (_, entries) = workspace_stats(self.directory.as_ref(), &root).map_err(lua_error)?;
        let added_entries = missing_entries(&root, &path).map_err(lua_error)?;
        if entries
            .checked_add(added_entries)
            .is_none_or(|entries| entries > __workspace_entry_limit)
        {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        self.create_directories(&relative)?;

        Ok(())
    }

    fn delete_file(&self, value: &str) -> mlua::Result<()> {
        self.host.require_workspace_delete()?;
        let _mutation = workspace_mutation_lock().lock();
        let relative = self.relative(value, true, false)?;
        let root = self.root()?;
        let path = root.join(relative);
        delete_workspace_file(&path, &root).map_err(lua_error)?;

        Ok(())
    }

    fn delete_folder(&self, value: &str) -> mlua::Result<()> {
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
                return Err(lua_error(
                    "external LuaVM workspace folders must be empty before deletion",
                ));
            }
        }
        delete_workspace_directory(&path, &root).map_err(lua_error)?;

        Ok(())
    }
}

fn open_workspace_root(path: &Path) -> Result<(PathBuf, cap_std::fs::Dir), String> {
    if !path.is_absolute() {
        return Err("external LuaVM workspace root must be absolute".to_string());
    }
    let mut anchor = path;
    while !anchor.exists() {
        anchor = anchor
            .parent()
            .ok_or_else(|| "external LuaVM workspace root has no existing anchor".to_string())?;
    }
    reject_reparse_path(anchor)?;
    let relative = path
        .strip_prefix(anchor)
        .map_err(|_| "external LuaVM workspace root is invalid".to_string())?
        .to_path_buf();
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("external LuaVM workspace root is invalid".to_string());
    }
    let anchor = fs::canonicalize(anchor).map_err(|error| error.to_string())?;
    let anchor_directory =
        cap_std::fs::Dir::open_ambient_dir(&anchor, cap_std::ambient_authority())
            .map_err(|error| format!("external LuaVM workspace anchor failed to open: {error}"))?;
    let anchor_handle = anchor_directory
        .try_clone()
        .map_err(|error| error.to_string())?
        .into_std_file();
    validate_open_directory(&anchor_handle, &anchor, &anchor, true)?;
    if !relative.as_os_str().is_empty() {
        anchor_directory
            .create_dir_all(&relative)
            .map_err(|error| format!("external LuaVM workspace creation failed: {error}"))?;
    }
    let directory = if relative.as_os_str().is_empty() {
        anchor_directory
    } else {
        anchor_directory
            .open_dir(&relative)
            .map_err(|error| format!("external LuaVM workspace failed to open: {error}"))?
    };
    let root = anchor.join(relative);
    reject_reparse_path(&root)?;
    let root_handle = directory
        .try_clone()
        .map_err(|error| error.to_string())?
        .into_std_file();
    validate_open_directory(&root_handle, &root, &root, true)?;

    Ok((root, directory))
}

pub(super) fn luavm_workspace_root() -> Result<PathBuf, String> {
    documents_directory().map(|path| path.join("A7OMIC").join("workspace"))
}

#[cfg(windows)]
fn documents_directory() -> Result<PathBuf, String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    let path = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None)
            .map_err(|error| format!("Windows Documents folder is unavailable: {error}"))?
    };
    let value = unsafe {
        path.to_string()
            .map_err(|error| format!("Windows Documents folder is invalid: {error}"))
    };
    unsafe {
        CoTaskMemFree(Some(path.as_ptr().cast()));
    }
    let value = PathBuf::from(value?);
    if !value.is_absolute() {
        return Err("Windows Documents folder is not absolute".to_string());
    }

    Ok(value)
}

#[cfg(not(windows))]
fn documents_directory() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|path| path.join("Documents"))
        .ok_or_else(|| "Documents folder is unavailable".to_string())
}

#[cfg(all(windows, test))]
fn open_existing_no_follow(path: &Path, write: bool) -> io::Result<File> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ, OPEN_EXISTING,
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

#[cfg(not(windows))]
fn open_existing_no_follow(path: &Path, write: bool) -> io::Result<File> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "symlink"));
    }
    OpenOptions::new().read(true).write(write).open(path)
}

fn validate_open_file(file: &File, root: &Path, path: &Path) -> Result<u64, String> {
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

fn validate_open_directory(
    file: &File,
    root: &Path,
    path: &Path,
    allow_root: bool,
) -> Result<(), String> {
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_dir() || is_link_or_reparse(&metadata) {
        return Err("external LuaVM workspace path is not a regular directory".to_string());
    }
    let opened = opened_path(file, path)?;
    if !path_is_within(&opened, root)
        || (!allow_root && paths_equal(&opened, root))
        || !paths_equal(&opened, path)
    {
        return Err("external LuaVM workspace directory escapes its root".to_string());
    }

    Ok(())
}

#[cfg(windows)]
fn reject_open_file_links(file: &File) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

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
        FILE_NAME_NORMALIZED, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW,
        VOLUME_NAME_DOS,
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
            return Ok(normalize_windows_path(&PathBuf::from(OsString::from_wide(
                &buffer[..length],
            ))));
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
fn normalize_windows_path(path: &Path) -> PathBuf {
    let value = path.to_string_lossy();
    if let Some(value) = value.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{value}"));
    }
    if let Some(value) = value.strip_prefix(r"\\?\") {
        return PathBuf::from(value);
    }

    path.to_path_buf()
}

#[cfg(not(windows))]
fn normalize_windows_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

fn path_is_within(path: &Path, root: &Path) -> bool {
    let path = normalize_windows_path(path);
    let root = normalize_windows_path(root);
    let mut components = path.components();
    for expected in root.components() {
        let Some(actual) = components.next() else {
            return false;
        };
        if !path_component_eq(actual, expected) {
            return false;
        }
    }

    true
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    let left = normalize_windows_path(left);
    let right = normalize_windows_path(right);
    let mut left = left.components();
    let mut right = right.components();
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(left), Some(right)) if path_component_eq(left, right) => {}
            _ => return false,
        }
    }
}

#[cfg(windows)]
fn path_component_eq(left: Component<'_>, right: Component<'_>) -> bool {
    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}

#[cfg(not(windows))]
fn path_component_eq(left: Component<'_>, right: Component<'_>) -> bool {
    left == right
}

#[cfg(windows)]
fn windows_io_error(error: windows::core::Error) -> io::Error {
    let raw = (error.code().0 as u32 & 0xffff) as i32;
    io::Error::from_raw_os_error(raw)
}

#[cfg(windows)]
fn open_delete_no_follow(path: &Path, directory: bool) -> io::Result<File> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Storage::FileSystem::{
        CreateFileW, DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let access =
        DELETE.0 | FILE_READ_ATTRIBUTES.0 | if directory { FILE_LIST_DIRECTORY.0 } else { 0 };
    let mut flags = FILE_FLAG_OPEN_REPARSE_POINT;
    if directory {
        flags |= FILE_FLAG_BACKUP_SEMANTICS;
    }
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            flags,
            None,
        )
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

    use windows::Wdk::Storage::FileSystem::{
        FILE_RENAME_INFORMATION, FileRenameInformation, NtSetInformationFile,
    };
    use windows::Win32::Foundation::{HANDLE, RtlNtStatusToDosError};
    use windows::Win32::System::IO::IO_STATUS_BLOCK;

    let parent = parent
        .try_clone()
        .map_err(|error| error.to_string())?
        .into_std_file();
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
            u32::try_from(byte_length)
                .map_err(|_| "workspace replacement request is too large".to_string())?,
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
    use windows::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
    };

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

fn is_windows_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    let Some(suffix) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    else {
        return false;
    };

    matches!(
        suffix,
        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "⁰" | "¹" | "²" | "³"
    )
}

fn clean_relative(value: &str, file: bool, allow_root: bool) -> Result<PathBuf, String> {
    let value = value.trim();
    if value.len() > __workspace_path_limit || value.contains('\0') {
        return Err("external LuaVM workspace path is invalid".to_string());
    }
    if value.is_empty() {
        return allow_root
            .then(PathBuf::new)
            .ok_or_else(|| "external LuaVM workspace path is required".to_string());
    }
    let mut clean = PathBuf::new();
    let mut depth = 0;
    for component in Path::new(value).components() {
        let Component::Normal(component) = component else {
            return Err("external LuaVM workspace path must be relative".to_string());
        };
        let name = component
            .to_str()
            .ok_or_else(|| "external LuaVM workspace path is not valid Unicode".to_string())?;
        if name.is_empty()
            || name.ends_with([' ', '.'])
            || is_windows_device_name(name)
            || name.chars().any(|character| {
                character.is_control()
                    || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
            })
        {
            return Err("external LuaVM workspace path contains an invalid name".to_string());
        }
        clean.push(component);
        depth += 1;
        if depth > __workspace_depth_limit {
            return Err(format!(
                "external LuaVM workspace path exceeds {__workspace_depth_limit} levels"
            ));
        }
    }
    if file {
        let extension = clean
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| "external LuaVM workspace file extension is required".to_string())?;
        if !__file_extensions.contains(&extension.as_str()) {
            return Err(format!(
                "external LuaVM workspace .{extension} files are unavailable"
            ));
        }
    }

    Ok(clean)
}

fn missing_entries(root: &Path, target: &Path) -> Result<usize, String> {
    if !target.starts_with(root) {
        return Err("external LuaVM workspace path escapes its root".to_string());
    }
    let mut missing = 0_usize;
    let mut current = target;
    while current != root && !current.exists() {
        missing = missing
            .checked_add(1)
            .ok_or_else(|| "external LuaVM workspace entry count overflow".to_string())?;
        current = current
            .parent()
            .ok_or_else(|| "external LuaVM workspace path has no parent".to_string())?;
    }

    Ok(missing)
}

fn reject_reparse_path(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(format!(
                    "external LuaVM workspace path inspection failed: {error}"
                ));
            }
        };
        if is_link_or_reparse(&metadata) {
            return Err(
                "external LuaVM workspace links and reparse points are unavailable".to_string(),
            );
        }
    }

    Ok(())
}

fn is_link_or_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        return metadata.file_attributes() & 0x400 != 0;
    }
    #[cfg(not(windows))]
    false
}

fn workspace_stats(directory: &Dir, root: &Path) -> Result<(usize, usize), String> {
    workspace_stats_except(directory, root, None)
}

fn workspace_stats_except(
    directory: &Dir,
    root: &Path,
    ignored_file: Option<&Path>,
) -> Result<(usize, usize), String> {
    let mut total = 0_usize;
    let mut entries = 0_usize;
    let mut pending = vec![(
        directory.try_clone().map_err(|error| error.to_string())?,
        PathBuf::new(),
    )];
    while let Some((directory, relative)) = pending.pop() {
        for entry in directory.entries().map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let child = relative.join(entry.file_name());
            let path = root.join(&child);
            let file_type = entry.file_type().map_err(|error| error.to_string())?;
            entries += 1;
            if entries > __workspace_entry_limit {
                return Err(format!(
                    "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
                ));
            }
            if file_type.is_symlink() {
                return Err("external LuaVM workspace links are unavailable".to_string());
            }
            if file_type.is_dir() {
                let child_directory = entry.open_dir().map_err(|error| error.to_string())?;
                let handle = child_directory
                    .try_clone()
                    .map_err(|error| error.to_string())?
                    .into_std_file();
                validate_open_directory(&handle, root, &path, false)?;
                pending.push((child_directory, child));
            } else if file_type.is_file() {
                if ignored_file.is_some_and(|ignored| paths_equal(&child, ignored)) {
                    continue;
                }
                let mut options = CapOpenOptions::new();
                options.read(true);
                options.follow(FollowSymlinks::No);
                restrict_file_sharing(&mut options);
                let file = entry
                    .open_with(&options)
                    .map(cap_std::fs::File::into_std)
                    .map_err(|error| error.to_string())?;
                let length = validate_open_file(&file, root, &path)?;
                total = total
                    .checked_add(
                        usize::try_from(length)
                            .map_err(|_| "external LuaVM workspace size overflow".to_string())?,
                    )
                    .ok_or_else(|| "external LuaVM workspace size overflow".to_string())?;
            } else {
                return Err("external LuaVM workspace contains a non-file entry".to_string());
            }
        }
    }

    Ok((total, entries))
}

pub(super) fn install_filesystem(
    lua: &Lua,
    globals: &mlua::Table,
    host: LuaVmHost,
) -> mlua::Result<()> {
    let workspace = WorkspaceFs::new(host)?;
    let read = workspace.clone();
    globals.set(
        "readfile",
        lua.create_function(move |lua, path: String| lua.create_string(read.read(&path)?))?,
    )?;
    let write = workspace.clone();
    globals.set(
        "writefile",
        lua.create_function(move |_, (path, value): (String, LuaString)| {
            write.write(&path, value.as_bytes().as_ref(), false)
        })?,
    )?;
    let append = workspace.clone();
    globals.set(
        "appendfile",
        lua.create_function(move |_, (path, value): (String, LuaString)| {
            append.write(&path, value.as_bytes().as_ref(), true)
        })?,
    )?;
    let list = workspace.clone();
    globals.set(
        "listfiles",
        lua.create_function(move |lua, path: Option<String>| {
            let values = list.list(path.as_deref())?;
            let table = lua.create_table_with_capacity(values.len(), 0)?;
            for (index, value) in values.into_iter().enumerate() {
                table.set(index + 1, value)?;
            }
            Ok(table)
        })?,
    )?;
    let is_file = workspace.clone();
    globals.set(
        "isfile",
        lua.create_function(move |_, path: String| is_file.is_file(&path))?,
    )?;
    let is_folder = workspace.clone();
    globals.set(
        "isfolder",
        lua.create_function(move |_, path: String| is_folder.is_folder(&path))?,
    )?;
    let make_folder = workspace.clone();
    globals.set(
        "makefolder",
        lua.create_function(move |_, path: String| make_folder.make_folder(&path))?,
    )?;
    let delete_file = workspace.clone();
    globals.set(
        "delfile",
        lua.create_function(move |_, path: String| delete_file.delete_file(&path))?,
    )?;
    let delete_folder = workspace.clone();
    globals.set(
        "delfolder",
        lua.create_function(move |_, path: String| delete_folder.delete_folder(&path))?,
    )?;
    let load = workspace.clone();
    let loadfile = lua.create_function(move |lua, path: String| {
        let source = load.read(&path)?;
        match lua
            .load(&source)
            .set_name(&path)
            .set_mode(ChunkMode::Text)
            .into_function()
        {
            Ok(function) => Ok(MultiValue::from_vec(vec![Value::Function(function)])),
            Err(error) => Ok(MultiValue::from_vec(vec![
                Value::Nil,
                Value::String(lua.create_string(error.to_string())?),
            ])),
        }
    })?;
    globals.set("loadfile", loadfile.clone())?;
    globals.set(
        "dofile",
        lua.create_function(move |_, path: String| {
            let values: MultiValue = loadfile.call(path)?;
            let Some(Value::Function(function)) = values.front() else {
                return Err(lua_error(
                    values
                        .get(1)
                        .and_then(|value| value.as_string())
                        .map(|value| value.to_string_lossy())
                        .unwrap_or_else(|| "external LuaVM loadfile failed".to_string()),
                ));
            };
            function.call::<MultiValue>(())
        })?,
    )?;
    let resolve_module = workspace.clone();
    let resolve_module =
        lua.create_function(move |_, path: String| resolve_module.module_key(&path))?;
    let load_module = workspace;
    let load_module = lua.create_function(move |lua, path: String| {
        let source = load_module.read(&path)?;
        match lua
            .load(&source)
            .set_name(&path)
            .set_mode(ChunkMode::Text)
            .into_function()
        {
            Ok(function) => Ok(MultiValue::from_vec(vec![Value::Function(function)])),
            Err(error) => Ok(MultiValue::from_vec(vec![
                Value::Nil,
                Value::String(lua.create_string(error.to_string())?),
            ])),
        }
    })?;
    lua.load(
        r#"
            local resolve_module, load_module = ...
            local cache = {}
            local loading = {}

            require = function(path)
                if type(path) ~= "string" then
                    error("require path must be a string", 2)
                end
                local key = resolve_module(path)
                if cache[key] ~= nil then
                    return cache[key]
                end
                if loading[key] then
                    error("cyclic require for " .. key, 2)
                end
                local module, compile_error = load_module(key)
                if module == nil then
                    error(compile_error, 2)
                end
                loading[key] = true
                local result = table.pack(pcall(module))
                loading[key] = nil
                if not result[1] then
                    error(result[2], 2)
                end
                local value = result[2]
                if value == nil then value = true end
                cache[key] = value
                return value
            end
        "#,
    )
    .set_name("a7omic_require")
    .call::<()>((resolve_module, load_module))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_paths_stay_relative_and_use_bounded_file_types() {
        assert_eq!(
            clean_relative("scripts/test.luau", true, false).unwrap(),
            PathBuf::from("scripts/test.luau")
        );
        assert!(clean_relative("../settings.json", true, false).is_err());
        assert!(clean_relative("folder/../../settings.json", true, false).is_err());
        assert!(clean_relative("C:\\Windows\\win.ini", true, false).is_err());
        assert!(clean_relative("C:Windows\\win.ini", true, false).is_err());
        assert!(clean_relative(r"\\?\C:\Windows\win.ini", true, false).is_err());
        assert!(
            clean_relative(
                r"\\.\GLOBALROOT\Device\HarddiskVolumeShadowCopy1\x.txt",
                true,
                false
            )
            .is_err()
        );
        assert!(clean_relative(r"\??\C:\Windows\win.ini", true, false).is_err());
        assert!(clean_relative("\\\\server\\share\\file.txt", true, false).is_err());
        assert!(clean_relative("/Windows/win.ini", true, false).is_err());
        assert!(clean_relative("state.txt:payload", true, false).is_err());
        assert!(clean_relative("state.txt::$DATA", true, false).is_err());
        assert!(clean_relative("CON.txt", true, false).is_err());
        assert!(clean_relative("nul.JSON", true, false).is_err());
        assert!(clean_relative("NUL .txt", true, false).is_err());
        assert!(clean_relative("folder/COM1.lua", true, false).is_err());
        assert!(clean_relative("folder/COM⁰.lua", true, false).is_err());
        assert!(clean_relative("folder/COM¹.lua", true, false).is_err());
        assert!(clean_relative("folder/LPT⁰.cfg", true, false).is_err());
        assert!(clean_relative("folder/LPT9.cfg", true, false).is_err());
        assert!(clean_relative("CONIN$.txt", true, false).is_err());
        assert!(clean_relative("bad\u{0001}.txt", true, false).is_err());
        assert!(clean_relative("trailing.txt. ", true, false).is_err());
        assert!(clean_relative("payload.exe", true, false).is_err());
        assert!(clean_relative("payload.bat", true, false).is_err());
        assert!(clean_relative("payload.cmd", true, false).is_err());
        assert!(clean_relative("payload.com", true, false).is_err());
        assert!(clean_relative("payload.dll", true, false).is_err());
        assert!(clean_relative("payload.js", true, false).is_err());
        assert!(clean_relative("payload.msi", true, false).is_err());
        assert!(clean_relative("payload.pif", true, false).is_err());
        assert!(clean_relative("payload.ps1", true, false).is_err());
        assert!(clean_relative("payload.reg", true, false).is_err());
        assert!(clean_relative("payload.scr", true, false).is_err());
        assert!(clean_relative("payload.vbs", true, false).is_err());
        assert!(clean_relative("payload.lnk", true, false).is_err());
        assert!(clean_relative("payload.url", true, false).is_err());
        assert!(
            clean_relative("", false, true)
                .unwrap()
                .as_os_str()
                .is_empty()
        );
        assert!(
            reject_reparse_path(
                &std::env::temp_dir()
                    .join(format!("a7omic-luavm-path-test-{}", std::process::id()))
            )
            .is_ok()
        );
    }

    #[test]
    fn production_workspace_uses_the_windows_documents_folder() {
        let documents = documents_directory().unwrap();
        let workspace = luavm_workspace_root().unwrap();

        assert!(documents.is_absolute());
        assert_eq!(workspace, documents.join("A7OMIC").join("workspace"));
        assert!(!workspace.to_string_lossy().contains("LOCALAPPDATA"));
    }

    #[cfg(windows)]
    #[test]
    fn capability_root_handle_prevents_workspace_replacement() {
        let base = std::env::temp_dir().join(format!(
            "a7omic-luavm-cap-root-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let workspace = base.join("workspace");
        let moved = base.join("moved");
        fs::create_dir_all(&base).unwrap();
        let (_, directory) = open_workspace_root(&workspace).unwrap();

        assert!(fs::rename(&workspace, &moved).is_err());
        drop(directory);
        fs::rename(&workspace, &moved).unwrap();

        fs::remove_dir(&moved).unwrap();
        fs::remove_dir(&base).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn workspace_root_cannot_be_a_directory_link() {
        use std::os::windows::fs::symlink_dir;

        let base = std::env::temp_dir().join(format!(
            "a7omic-luavm-linked-root-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let outside = base.join("outside");
        let linked = base.join("workspace");
        fs::create_dir_all(&outside).unwrap();
        if let Err(symlink_error) = symlink_dir(&outside, &linked) {
            let junction = std::process::Command::new("cmd.exe")
                .args(["/d", "/c", "mklink", "/J"])
                .arg(&linked)
                .arg(&outside)
                .output()
                .unwrap();
            assert!(
                junction.status.success(),
                "directory-link fixture failed: {symlink_error}; junction fallback failed: {}",
                String::from_utf8_lossy(&junction.stderr)
            );
        }

        assert!(open_workspace_root(&linked).is_err());

        fs::remove_dir(&linked).unwrap();
        fs::remove_dir(&outside).unwrap();
        fs::remove_dir(&base).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn hard_link_files_are_rejected_after_open() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "a7omic-luavm-hard-link-{}-{nonce}",
            std::process::id()
        ));
        let root = base.join("workspace");
        let outside = base.join("outside.txt");
        let linked = root.join("linked.txt");
        fs::create_dir_all(&root).unwrap();
        fs::write(&outside, b"outside").unwrap();
        fs::hard_link(&outside, &linked).unwrap();

        let file = open_existing_no_follow(&linked, false).unwrap();
        assert!(validate_open_file(&file, &root, &linked).is_err());
        drop(file);

        fs::remove_file(&linked).unwrap();
        fs::remove_file(&outside).unwrap();
        fs::remove_dir(&root).unwrap();
        fs::remove_dir(&base).unwrap();
    }
}
