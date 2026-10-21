#![allow(non_upper_case_globals)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::payload::BladeBallConfig;
use super::{AppSettings, ConfigEntryDto, GameProfile, ScopedConfigFile, config_directory, validate_name};
use crate::settings::{ApplicationSettings, UniversalSettings, ViolenceDistrictSettings};
use crate::shared::atomic_file::write_atomic;

const config_format: &str = "a7omic_config";
const envelope_version: u8 = 3;
const max_import_bytes: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigScope {
    Settings,
    Universal,
    BladeBall,
    ViolenceDistrict,
    Bundle,
}

impl ConfigScope {
    pub(super) fn from_profile(profile: GameProfile) -> Self {

        match profile {

            GameProfile::Universal => Self::Universal,
            GameProfile::BladeBall => Self::BladeBall,
            GameProfile::ViolenceDistrict => Self::ViolenceDistrict,
            GameProfile::Hypershoot => Self::Bundle,

        }

    }

    fn directory(self) -> &'static str {

        match self {

            Self::Settings => "settings",
            Self::Universal => "universal",
            Self::BladeBall => "blade_ball",
            Self::ViolenceDistrict => "violence_district",
            Self::Bundle => "bundle",

        }

    }

    fn profile(self) -> Option<GameProfile> {

        match self {

            Self::Universal => Some(GameProfile::Universal),
            Self::BladeBall => Some(GameProfile::BladeBall),
            Self::ViolenceDistrict => Some(GameProfile::ViolenceDistrict),
            Self::Settings | Self::Bundle => None,

        }

    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct ConfigProfiles {
    universal: Option<UniversalSettings>,
    blade_ball: Option<BladeBallConfig>,
    violence_district: Option<ViolenceDistrictSettings>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ConfigEnvelope {
    format: String,
    version: u8,
    scope: ConfigScope,
    name: String,
    created_at_ms: u64,
    application: Option<ApplicationSettings>,
    #[serde(default)]
    profiles: ConfigProfiles,
}

pub(crate) struct PreparedConfig(ConfigEnvelope);

impl PreparedConfig {
    pub(crate) fn apply_to(self, settings: &mut AppSettings) -> Result<(), String> {

        apply_envelope(self.0, settings);
        settings.validate_for_persistence()

    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ConfigPreviewDto {
    pub name: String,
    pub scope: ConfigScope,
    pub affected_scopes: Vec<ConfigScope>,
    pub changes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConfigImportResultDto {
    pub entry: ConfigEntryDto,
    pub migrated: bool,
    pub replaced: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct ConfigMetaV3 {
    auto_load: BTreeMap<ConfigScope, String>,
}

pub fn list_v3() -> Result<Vec<ConfigEntryDto>, String> {

    let root = root_directory()?;
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let meta = read_meta()?.unwrap_or_default();
    let mut entries = Vec::new();
    for scope in [
        ConfigScope::Settings,
        ConfigScope::Universal,
        ConfigScope::BladeBall,
        ConfigScope::ViolenceDistrict,
        ConfigScope::Bundle,
    ] {

        let directory = scope_directory(scope)?;
        if !directory.is_dir() {
            continue;
        }
        for item in fs::read_dir(directory).map_err(|error| error.to_string())? {

            let item = item.map_err(|error| error.to_string())?;
            let path = item.path();
            if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
                continue;
            };
            if validate_name(name).is_err() {
                continue;
            }
            let metadata = item.metadata().map_err(|error| error.to_string())?;
            let modified_at_ms = metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_millis() as u64)
                .unwrap_or_default();
            entries.push(ConfigEntryDto {
                id: format!("{}:{name}", scope.directory()),
                name: name.to_string(),
                scope,
                profile: scope.profile(),
                modified_at_ms,
                size: metadata.len(),
                version: envelope_version,
                auto_load: meta.auto_load.get(&scope).map(String::as_str) == Some(name),
            });

        }

    }
    Ok(entries)

}

pub fn save_v3(name: &str, scope: ConfigScope, settings: &AppSettings) -> Result<(), String> {

    validate_name(name)?;
    if config_path(name, scope)?.is_file() {
        return Err("a config with this name and scope already exists".to_string());
    }
    if scope == ConfigScope::Bundle {

        let meta = read_meta()?.unwrap_or_default();
        if meta.auto_load.contains_key(&ConfigScope::Bundle) {
            return Err("bundle auto-load must be cleared before replacing it".to_string());
        }

    }
    let envelope = envelope(name, scope, settings);
    validate_envelope(&envelope)?;
    write_envelope(&envelope)

}

pub fn preview_v3(name: &str, scope: ConfigScope) -> Result<ConfigPreviewDto, String> {

    let envelope = read_envelope(&config_path(name, scope)?)?;
    validate_envelope(&envelope)?;
    let affected_scopes = affected_scopes(&envelope);
    let changes = change_labels(&envelope);
    Ok(ConfigPreviewDto {
        name: envelope.name,
        scope: envelope.scope,
        affected_scopes,
        changes,
    })

}

pub fn load_v3(name: &str, scope: ConfigScope, settings: &AppSettings) -> Result<AppSettings, String> {

    let prepared = prepare_v3(name, scope)?;
    let mut next = settings.clone();
    prepared.apply_to(&mut next)?;
    Ok(next)

}

pub(crate) fn prepare_v3(name: &str, scope: ConfigScope) -> Result<PreparedConfig, String> {

    let envelope = read_envelope(&config_path(name, scope)?)?;
    validate_envelope(&envelope)?;
    Ok(PreparedConfig(envelope))

}

pub fn delete_v3(name: &str, scope: ConfigScope) -> Result<(), String> {

    let path = config_path(name, scope)?;
    if !path.is_file() {
        return Err("config does not exist for this scope".to_string());
    }
    fs::remove_file(path).map_err(|error| error.to_string())?;
    let mut meta = read_meta()?.unwrap_or_default();
    if meta.auto_load.get(&scope).map(String::as_str) == Some(name) {

        meta.auto_load.remove(&scope);
        write_meta(&meta)?;

    }
    Ok(())

}

pub fn set_auto_load_v3(name: Option<&str>, scope: ConfigScope) -> Result<(), String> {

    if scope == ConfigScope::Bundle && name.is_some() {
        return Err("bundle auto-load is disabled by default".to_string());
    }
    if let Some(name) = name {
        read_envelope(&config_path(name, scope)?)?;
    }
    let mut meta = read_meta()?.unwrap_or_default();
    if let Some(name) = name {
        meta.auto_load.insert(scope, name.to_string());
    } else {
        meta.auto_load.remove(&scope);
    }
    write_meta(&meta)

}

pub fn export_v3(name: &str, scope: ConfigScope) -> Result<String, String> {

    let bytes = fs::read(config_path(name, scope)?).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|_| "config is not valid UTF-8".to_string())

}

pub fn import_v3(content: &str, replace: bool) -> Result<ConfigImportResultDto, String> {

    if content.len() > max_import_bytes {
        return Err("config import exceeds the 8 MB limit".to_string());
    }
    let (envelope, migrated) = decode_import(content.as_bytes())?;
    validate_envelope(&envelope)?;
    let path = config_path(&envelope.name, envelope.scope)?;
    let existed = path.is_file();
    if existed && !replace {
        return Err("a config with this name and scope already exists".to_string());
    }
    write_envelope(&envelope)?;
    let entry = entry_for(&path, &envelope)?;
    Ok(ConfigImportResultDto { entry, migrated, replaced: existed })

}

pub(super) fn load_v3_auto(settings: &mut AppSettings) -> Result<(), String> {

    let meta = read_meta()?.unwrap_or_default();
    let mut failures = Vec::new();
    for scope in [
        ConfigScope::Settings,
        ConfigScope::Universal,
        ConfigScope::BladeBall,
        ConfigScope::ViolenceDistrict,
    ] {

        let Some(name) = meta.auto_load.get(&scope) else {
            continue;
        };
        match load_v3(name, scope, settings) {

            Ok(loaded) => *settings = loaded,
            Err(error) => failures.push(format!("{}:{name}: {error}", scope.directory())),

        }

    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }

}

#[path = "v3/storage.rs"]
mod storage;
use storage::*;

#[cfg(test)]
#[path = "../../tests/unit/configs/v3/inline_tests.rs"]
mod tests;
