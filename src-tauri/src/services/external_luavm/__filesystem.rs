use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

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

#[derive(Clone)]
struct WorkspaceFs {
    host: LuaVmHost,
}

impl WorkspaceFs {
    fn root(&self) -> mlua::Result<PathBuf> {
        self.host.check()?;
        fs::create_dir_all(self.host.workspace_root.as_path()).map_err(lua_error)?;
        let root = fs::canonicalize(self.host.workspace_root.as_path()).map_err(lua_error)?;
        let metadata = fs::symlink_metadata(&root).map_err(lua_error)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(lua_error("external LuaVM workspace root is invalid"));
        }

        Ok(root)
    }

    fn resolve(&self, value: &str, file: bool, allow_root: bool) -> mlua::Result<PathBuf> {
        let relative = clean_relative(value, file, allow_root).map_err(lua_error)?;
        let root = self.root()?;
        let target = root.join(relative);
        if target.exists() {
            let metadata = fs::symlink_metadata(&target).map_err(lua_error)?;
            if metadata.file_type().is_symlink() {
                return Err(lua_error("external LuaVM workspace links are unavailable"));
            }
            let canonical = fs::canonicalize(&target).map_err(lua_error)?;
            if !canonical.starts_with(&root) {
                return Err(lua_error("external LuaVM workspace path escapes its root"));
            }

            return Ok(canonical);
        }
        let mut parent = target.parent();
        while let Some(candidate) = parent {
            if candidate.exists() {
                let canonical = fs::canonicalize(candidate).map_err(lua_error)?;
                if !canonical.starts_with(&root) {
                    return Err(lua_error("external LuaVM workspace path escapes its root"));
                }
                break;
            }
            parent = candidate.parent();
        }

        Ok(target)
    }

    fn read(&self, value: &str) -> mlua::Result<Vec<u8>> {
        let path = self.resolve(value, true, false)?;
        let metadata = fs::metadata(&path).map_err(lua_error)?;
        if !metadata.is_file() {
            return Err(lua_error("external LuaVM workspace path is not a file"));
        }
        if metadata.len() > __workspace_file_limit as u64 {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        File::open(path)
            .map_err(lua_error)?
            .take((__workspace_file_limit + 1) as u64)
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
        let path = self.resolve(value, true, false)?;
        if !path.is_file() {
            return Err(lua_error("external LuaVM module file does not exist"));
        }
        let root = self.root()?;
        let relative = path.strip_prefix(root).map_err(lua_error)?;

        Ok(relative.to_string_lossy().replace('\\', "/"))
    }

    fn write(&self, value: &str, bytes: &[u8], append: bool) -> mlua::Result<()> {
        if bytes.len() > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace write exceeds {__workspace_file_limit} bytes"
            )));
        }
        let _mutation = workspace_mutation_lock().lock();
        let path = self.resolve(value, true, false)?;
        let old_size = fs::metadata(&path)
            .ok()
            .filter(|metadata| metadata.is_file())
            .map(|metadata| metadata.len() as usize)
            .unwrap_or(0);
        let new_size = if append {
            old_size
                .checked_add(bytes.len())
                .ok_or_else(|| lua_error("external LuaVM workspace file size overflow"))?
        } else {
            bytes.len()
        };
        if new_size > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }
        let root = self.root()?;
        let (total, entries) = workspace_stats(&root).map_err(lua_error)?;
        let added_entries = missing_entries(&root, &path).map_err(lua_error)?;
        if entries
            .checked_add(added_entries)
            .is_none_or(|entries| entries > __workspace_entry_limit)
        {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        let next_total = total
            .saturating_sub(old_size)
            .checked_add(new_size)
            .ok_or_else(|| lua_error("external LuaVM workspace size overflow"))?;
        if next_total > __workspace_total_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_total_limit} bytes"
            )));
        }
        let parent = path
            .parent()
            .ok_or_else(|| lua_error("external LuaVM workspace file has no parent"))?;
        fs::create_dir_all(parent).map_err(lua_error)?;
        let path = self.resolve(value, true, false)?;
        let mut options = OpenOptions::new();
        options.create(true).write(true);
        if append {
            options.append(true);
        } else {
            options.truncate(true);
        }
        options
            .open(path)
            .map_err(lua_error)?
            .write_all(bytes)
            .map_err(lua_error)?;

        Ok(())
    }

    fn list(&self, value: Option<&str>) -> mlua::Result<Vec<String>> {
        let path = self.resolve(value.unwrap_or(""), false, true)?;
        if !path.is_dir() {
            return Err(lua_error("external LuaVM workspace path is not a folder"));
        }
        let root = self.root()?;
        let mut values = Vec::new();
        for entry in fs::read_dir(path).map_err(lua_error)? {
            self.host.guard.check()?;
            let entry = entry.map_err(lua_error)?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(lua_error)?;
            if metadata.file_type().is_symlink() {
                continue;
            }
            let canonical = fs::canonicalize(entry.path()).map_err(lua_error)?;
            if !canonical.starts_with(&root) {
                continue;
            }
            let relative = canonical
                .strip_prefix(&root)
                .map_err(lua_error)?
                .to_string_lossy()
                .replace('\\', "/");
            values.push(relative);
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
        Ok(self.resolve(value, true, false)?.is_file())
    }

    fn is_folder(&self, value: &str) -> mlua::Result<bool> {
        Ok(self.resolve(value, false, false)?.is_dir())
    }

    fn make_folder(&self, value: &str) -> mlua::Result<()> {
        let _mutation = workspace_mutation_lock().lock();
        let path = self.resolve(value, false, false)?;
        let root = self.root()?;
        let (_, entries) = workspace_stats(&root).map_err(lua_error)?;
        let added_entries = missing_entries(&root, &path).map_err(lua_error)?;
        if entries
            .checked_add(added_entries)
            .is_none_or(|entries| entries > __workspace_entry_limit)
        {
            return Err(lua_error(format!(
                "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
            )));
        }
        fs::create_dir_all(&path).map_err(lua_error)?;
        self.resolve(value, false, false)?;

        Ok(())
    }

    fn delete_file(&self, value: &str) -> mlua::Result<()> {
        let _mutation = workspace_mutation_lock().lock();
        let path = self.resolve(value, true, false)?;
        if !path.is_file() {
            return Err(lua_error("external LuaVM workspace path is not a file"));
        }
        fs::remove_file(path).map_err(lua_error)?;

        Ok(())
    }

    fn delete_folder(&self, value: &str) -> mlua::Result<()> {
        let _mutation = workspace_mutation_lock().lock();
        let path = self.resolve(value, false, false)?;
        if !path.is_dir() {
            return Err(lua_error("external LuaVM workspace path is not a folder"));
        }
        if path == self.root()? {
            return Err(lua_error("external LuaVM workspace root cannot be deleted"));
        }
        fs::remove_dir_all(path).map_err(lua_error)?;

        Ok(())
    }
}

pub(super) fn luavm_workspace_root() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("A7OMIC").join("luavm").join("workspace"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable for the external LuaVM workspace".to_string())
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
        let name = component.to_string_lossy();
        if name.is_empty()
            || name.ends_with([' ', '.'])
            || name
                .chars()
                .any(|character| matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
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

fn workspace_stats(root: &Path) -> Result<(usize, usize), String> {
    let mut total = 0_usize;
    let mut entries = 0_usize;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
            entries += 1;
            if entries > __workspace_entry_limit {
                return Err(format!(
                    "external LuaVM workspace exceeds {__workspace_entry_limit} entries"
                ));
            }
            if metadata.file_type().is_symlink() {
                return Err("external LuaVM workspace links are unavailable".to_string());
            }
            if metadata.is_dir() {
                pending.push(entry.path());
            } else if metadata.is_file() {
                total = total
                    .checked_add(metadata.len() as usize)
                    .ok_or_else(|| "external LuaVM workspace size overflow".to_string())?;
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
    let workspace = WorkspaceFs { host };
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
        assert!(clean_relative("C:\\Windows\\win.ini", true, false).is_err());
        assert!(clean_relative("payload.exe", true, false).is_err());
        assert!(
            clean_relative("", false, true)
                .unwrap()
                .as_os_str()
                .is_empty()
        );
    }
}
