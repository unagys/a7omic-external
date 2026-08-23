use super::*;

fn meta_path() -> Result<PathBuf, String> {
    Ok(config_directory()?.join("config_meta.json"))
}

pub(super) fn read_meta() -> Result<Option<ConfigMeta>, String> {
    let path = meta_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| format!("invalid config metadata: {error}"))
}

pub(super) fn write_meta(meta: &ConfigMeta) -> Result<(), String> {
    let path = meta_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(meta).map_err(|error| error.to_string())?;
    fs::write(path, bytes).map_err(|error| error.to_string())
}
