#[cfg(not(windows))]
use std::fs::OpenOptions;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions as CapOpenOptions};

use super::*;

use handles::{validate_open_directory, validate_open_file};
#[cfg(not(windows))]
use handles::open_existing_no_follow;
#[cfg(windows)]
use handles::windows_io_error;
#[cfg(windows)]
use paths::normalize_windows_path;
use paths::{
    clean_relative, is_link_or_reparse, missing_entries, path_is_within, paths_equal, reject_reparse_path,
    workspace_stats, workspace_stats_except,
};

#[path = "filesystem/handles.rs"]
mod handles;
#[path = "filesystem/mutations.rs"]
mod mutations;
#[path = "filesystem/paths.rs"]
mod paths;
#[path = "filesystem/workspace.rs"]
mod workspace;

pub(super) const __workspace_file_limit: usize = 1 * 1_024 * 1_024;
pub(super) const __workspace_total_limit: usize = 16 * 1_024 * 1_024;
const __workspace_entry_limit: usize = 4_096;
const __workspace_list_limit: usize = 512;
const __workspace_path_limit: usize = 240;
const __workspace_depth_limit: usize = 16;
const __file_extensions: &[&str] = &["lua", "luau", "txt", "json", "cfg", "dat", "ini", "md", "csv", "log"];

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
pub(super) fn set_workspace_write_hook(path: PathBuf, callback: impl FnOnce(&Path) + Send + 'static) {

    let mut slot = workspace_write_hook().lock();
    assert!(slot.is_none(), "workspace write hook is already installed");
    *slot = Some(WorkspaceWriteHook { path, callback: Box::new(callback) });

}

#[cfg(not(test))]
fn run_workspace_write_hook(_path: &Path) {}

#[derive(Clone)]
struct WorkspaceFs {
    host: LuaVmHost,
    root: Arc<PathBuf>,
    directory: Arc<Dir>,
}

fn open_workspace_root(path: &Path) -> Result<(PathBuf, cap_std::fs::Dir), String> {

    if !path.is_absolute() {
        return Err("external LuaVM workspace root must be absolute".to_string());
    }
    let mut anchor = path;
    while !anchor.exists() {
        anchor = anchor.parent().ok_or_else(|| "external LuaVM workspace root has no existing anchor".to_string())?;
    }
    reject_reparse_path(anchor)?;
    let relative = path
        .strip_prefix(anchor)
        .map_err(|_| "external LuaVM workspace root is invalid".to_string())?
        .to_path_buf();
    if relative.components().any(|component| !matches!(component, Component::Normal(_))) {
        return Err("external LuaVM workspace root is invalid".to_string());
    }
    let anchor = fs::canonicalize(anchor).map_err(|error| error.to_string())?;
    let anchor_directory = cap_std::fs::Dir::open_ambient_dir(&anchor, cap_std::ambient_authority())
        .map_err(|error| format!("external LuaVM workspace anchor failed to open: {error}"))?;
    let anchor_handle = anchor_directory.try_clone().map_err(|error| error.to_string())?.into_std_file();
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
    let root_handle = directory.try_clone().map_err(|error| error.to_string())?.into_std_file();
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
    let value = unsafe { path.to_string().map_err(|error| format!("Windows Documents folder is invalid: {error}")) };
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
use test_support::open_existing_no_follow;

pub(super) fn install_filesystem(lua: &Lua, globals: &mlua::Table, host: LuaVmHost) -> mlua::Result<()> {

    let workspace = WorkspaceFs::new(host)?;
    let read = workspace.clone();
    globals.set("readfile", lua.create_function(move |lua, path: String| lua.create_string(read.read(&path)?))?)?;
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
    globals.set("isfile", lua.create_function(move |_, path: String| is_file.is_file(&path))?)?;
    let is_folder = workspace.clone();
    globals.set("isfolder", lua.create_function(move |_, path: String| is_folder.is_folder(&path))?)?;
    let make_folder = workspace.clone();
    globals.set("makefolder", lua.create_function(move |_, path: String| make_folder.make_folder(&path))?)?;
    let delete_file = workspace.clone();
    globals.set("delfile", lua.create_function(move |_, path: String| delete_file.delete_file(&path))?)?;
    let delete_folder = workspace.clone();
    globals.set("delfolder", lua.create_function(move |_, path: String| delete_folder.delete_folder(&path))?)?;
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
    let resolve_module = lua.create_function(move |_, path: String| resolve_module.module_key(&path))?;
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
#[path = "../../../tests/unit/services/external_luavm/filesystem/inline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/services/external_luavm/filesystem/test_support.rs"]
mod test_support;
#[cfg(test)]
use test_support::run_workspace_write_hook;
