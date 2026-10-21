use super::{
    Arc, CapOpenOptions, Dir, File, FollowSymlinks, LuaVmHost, OpenOptionsFollowExt, Path, PathBuf, Read, WorkspaceFs,
    __workspace_file_limit, __workspace_list_limit, clean_relative, fs, io, is_link_or_reparse, lua_error,
    open_workspace_root, restrict_file_sharing, validate_open_directory, validate_open_file, workspace_mutation_lock,
};

impl WorkspaceFs {
    pub(super) fn new(host: LuaVmHost) -> mlua::Result<Self> {

        host.check()?;
        let (root, directory) = open_workspace_root(host.workspace_root.as_path()).map_err(lua_error)?;

        Ok(Self { host, root: Arc::new(root), directory: Arc::new(directory) })

    }

    pub(super) fn root(&self) -> mlua::Result<PathBuf> {

        self.host.check()?;

        Ok(self.root.as_ref().clone())

    }

    pub(super) fn relative(&self, value: &str, file: bool, allow_root: bool) -> mlua::Result<PathBuf> {

        self.host.check()?;

        clean_relative(value, file, allow_root).map_err(lua_error)

    }

    pub(super) fn open_file(&self, relative: &Path, write: bool) -> io::Result<File> {

        let mut options = CapOpenOptions::new();
        options.read(true).write(write);
        options.follow(FollowSymlinks::No);
        restrict_file_sharing(&mut options);

        self.directory.open_with(relative, &options).map(cap_std::fs::File::into_std)

    }

    pub(super) fn open_directory(&self, relative: &Path, allow_root: bool) -> mlua::Result<Dir> {

        let directory = if relative.as_os_str().is_empty() {
            self.directory.try_clone().map_err(lua_error)?
        } else {
            self.directory.open_dir(relative).map_err(lua_error)?
        };
        let handle = directory.try_clone().map_err(lua_error)?.into_std_file();
        let path = self.root.join(relative);
        validate_open_directory(&handle, self.root.as_path(), &path, allow_root).map_err(lua_error)?;

        Ok(directory)

    }

    pub(super) fn create_directories(&self, relative: &Path) -> mlua::Result<()> {

        if relative.as_os_str().is_empty() {
            return Ok(());
        }
        self.directory.create_dir_all(relative).map_err(lua_error)?;
        self.open_directory(relative, false)?;

        Ok(())

    }

    pub(super) fn read(&self, value: &str) -> mlua::Result<Vec<u8>> {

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
        file.take((__workspace_file_limit + 1) as u64).read_to_end(&mut bytes).map_err(lua_error)?;
        if bytes.len() > __workspace_file_limit {
            return Err(lua_error(format!(
                "external LuaVM workspace file exceeds {__workspace_file_limit} bytes"
            )));
        }

        Ok(bytes)

    }

    pub(super) fn module_key(&self, value: &str) -> mlua::Result<String> {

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

    pub(super) fn list(&self, value: Option<&str>) -> mlua::Result<Vec<String>> {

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

    pub(super) fn is_file(&self, value: &str) -> mlua::Result<bool> {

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

    pub(super) fn is_folder(&self, value: &str) -> mlua::Result<bool> {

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
}
