use super::{
    CapOpenOptions, Component, Dir, FollowSymlinks, OpenOptionsFollowExt, Path, PathBuf, __file_extensions,
    __workspace_depth_limit, __workspace_entry_limit, __workspace_path_limit, fs, restrict_file_sharing,
    validate_open_directory, validate_open_file,
};

#[cfg(windows)]
pub(super) fn normalize_windows_path(path: &Path) -> PathBuf {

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
pub(super) fn normalize_windows_path(path: &Path) -> PathBuf {

    path.to_path_buf()

}

pub(super) fn path_is_within(path: &Path, root: &Path) -> bool {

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

pub(super) fn paths_equal(left: &Path, right: &Path) -> bool {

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

    left.as_os_str().to_string_lossy().eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())

}

#[cfg(not(windows))]
fn path_component_eq(left: Component<'_>, right: Component<'_>) -> bool {

    left == right

}

fn is_windows_device_name(name: &str) -> bool {

    let stem = name.split('.').next().unwrap_or(name).trim_end_matches([' ', '.']).to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    let Some(suffix) = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")) else {
        return false;
    };

    matches!(
        suffix,
        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "⁰" | "¹" | "²" | "³"
    )

}

pub(super) fn clean_relative(value: &str, file: bool, allow_root: bool) -> Result<PathBuf, String> {

    let value = value.trim();
    if value.len() > __workspace_path_limit || value.contains('\0') {
        return Err("external LuaVM workspace path is invalid".to_string());
    }
    if value.is_empty() {
        return allow_root.then(PathBuf::new).ok_or_else(|| "external LuaVM workspace path is required".to_string());
    }
    let mut clean = PathBuf::new();
    let mut depth = 0;
    for component in Path::new(value).components() {

        let Component::Normal(component) = component else {
            return Err("external LuaVM workspace path must be relative".to_string());
        };
        let name =
            component.to_str().ok_or_else(|| "external LuaVM workspace path is not valid Unicode".to_string())?;
        if name.is_empty()
            || name.ends_with([' ', '.'])
            || is_windows_device_name(name)
            || name
                .chars()
                .any(|character| {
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

pub(super) fn missing_entries(root: &Path, target: &Path) -> Result<usize, String> {

    if !target.starts_with(root) {
        return Err("external LuaVM workspace path escapes its root".to_string());
    }
    let mut missing = 0_usize;
    let mut current = target;
    while current != root && !current.exists() {

        missing = missing.checked_add(1).ok_or_else(|| "external LuaVM workspace entry count overflow".to_string())?;
        current = current.parent().ok_or_else(|| "external LuaVM workspace path has no parent".to_string())?;

    }

    Ok(missing)

}

pub(super) fn reject_reparse_path(path: &Path) -> Result<(), String> {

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
            return Err("external LuaVM workspace links and reparse points are unavailable".to_string());
        }

    }

    Ok(())

}

pub(super) fn is_link_or_reparse(metadata: &fs::Metadata) -> bool {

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

pub(super) fn workspace_stats(directory: &Dir, root: &Path) -> Result<(usize, usize), String> {

    workspace_stats_except(directory, root, None)

}

pub(super) fn workspace_stats_except(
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
                let handle = child_directory.try_clone().map_err(|error| error.to_string())?.into_std_file();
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
                let file =
                    entry.open_with(&options).map(cap_std::fs::File::into_std).map_err(|error| error.to_string())?;
                let length = validate_open_file(&file, root, &path)?;
                total = total
                    .checked_add(
                        usize::try_from(length).map_err(|_| "external LuaVM workspace size overflow".to_string())?,
                    )
                    .ok_or_else(|| "external LuaVM workspace size overflow".to_string())?;

            } else {
                return Err("external LuaVM workspace contains a non-file entry".to_string());
            }

        }
    }

    Ok((total, entries))

}
