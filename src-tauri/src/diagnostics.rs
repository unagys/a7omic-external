use std::path::PathBuf;

mod explorer;
mod scan;

pub(crate) use explorer::*;
pub(crate) use scan::*;

pub(crate) fn diagnostics_root() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|root| root.join("A7OMIC").join("diagnostics"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())
}
