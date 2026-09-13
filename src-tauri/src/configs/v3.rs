use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::{
    AppSettings, ConfigEntryDto, GameProfile, ScopedConfigFile, config_directory, validate_name,
};
use crate::settings::{ApplicationSettings, UniversalSettings, ViolenceDistrictSettings};
use crate::shared::atomic_file::write_atomic;
use crate::shared::time::unix_ms;

const __format: &str = "a7omic_config";
const __version: u8 = 3;
const __max_import_bytes: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigScope {
    Settings,
    Universal,
    ViolenceDistrict,
    Bundle,
}

impl ConfigScope {
    fn directory(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Universal => "universal",
            Self::ViolenceDistrict => "violence_district",
            Self::Bundle => "bundle",
        }
    }

    fn profile(self) -> Option<GameProfile> {
        match self {
            Self::Universal => Some(GameProfile::Universal),
            Self::ViolenceDistrict => Some(GameProfile::ViolenceDistrict),
            Self::Settings | Self::Bundle => None,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct ConfigProfiles {
    universal: Option<UniversalSettings>,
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
            if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json")
            {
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
                version: __version,
                auto_load: meta.auto_load.get(&scope).map(String::as_str) == Some(name),
            });
        }
    }
    entries.sort_by(|left, right| {
        right
            .modified_at_ms
            .cmp(&left.modified_at_ms)
            .then_with(|| left.name.cmp(&right.name))
    });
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

pub fn load_v3(
    name: &str,
    scope: ConfigScope,
    settings: &AppSettings,
) -> Result<AppSettings, String> {
    let envelope = read_envelope(&config_path(name, scope)?)?;
    validate_envelope(&envelope)?;
    let mut next = settings.clone();
    apply_envelope(envelope, &mut next);
    next.validate_for_persistence()?;
    Ok(next)
}

pub fn delete_v3(name: &str, scope: ConfigScope) -> Result<(), String> {
    let path = config_path(name, scope)?;
    if !path.is_file() {
        return Err("config does not exist for this scope".to_string());
    }
    let mut meta = read_meta()?.unwrap_or_default();
    if meta.auto_load.get(&scope).map(String::as_str) == Some(name) {
        meta.auto_load.remove(&scope);
        write_meta(&meta)?;
    }
    fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn set_auto_load_v3(name: Option<&str>, scope: ConfigScope) -> Result<(), String> {
    if scope == ConfigScope::Bundle && name.is_some() {
        return Err("bundle auto-load is disabled by default".to_string());
    }
    if let Some(name) = name {
        let envelope = read_envelope(&config_path(name, scope)?)?;
        validate_envelope(&envelope)?;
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
    if content.len() > __max_import_bytes {
        return Err("config import exceeds the 8 MB limit".to_string());
    }
    let (envelope, migrated) = decode_import(content.as_bytes())?;
    validate_envelope(&envelope)?;
    let path = config_path(&envelope.name, envelope.scope)?;
    let existed = path.is_file();
    if existed && !replace {
        return Err("a config with this name and scope already exists".to_string());
    }
    let meta = read_meta()?.unwrap_or_default();
    let bytes = serde_json::to_vec_pretty(&envelope).map_err(|error| error.to_string())?;
    let entry = ConfigEntryDto {
        id: format!("{}:{}", envelope.scope.directory(), envelope.name),
        name: envelope.name.clone(),
        scope: envelope.scope,
        profile: envelope.scope.profile(),
        modified_at_ms: unix_ms(),
        size: bytes.len() as u64,
        version: __version,
        auto_load: meta.auto_load.get(&envelope.scope) == Some(&envelope.name),
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    write_atomic(&path, &bytes)?;
    Ok(ConfigImportResultDto {
        entry,
        migrated,
        replaced: existed,
    })
}

pub(super) fn load_v3_auto(settings: &mut AppSettings) -> Result<(), String> {
    let meta = read_meta()?.unwrap_or_default();
    let mut next = settings.clone();
    for scope in [
        ConfigScope::Settings,
        ConfigScope::Universal,
        ConfigScope::ViolenceDistrict,
    ] {
        let Some(name) = meta.auto_load.get(&scope) else {
            continue;
        };
        next = load_v3(name, scope, &next)?;
    }
    *settings = next;
    Ok(())
}

#[path = "v3/storage.rs"]
mod storage;
use storage::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_round_trip_keeps_all_scopes() {
        let settings = AppSettings::default();
        let value = envelope("bundle", ConfigScope::Bundle, &settings);
        validate_envelope(&value).expect("valid bundle");
        assert_eq!(affected_scopes(&value).len(), 3);
        let mut applied = AppSettings::default();
        apply_envelope(value, &mut applied);
        assert_eq!(applied, settings);
    }

    #[test]
    fn scope_mismatch_is_rejected() {
        let mut value = envelope("settings", ConfigScope::Settings, &AppSettings::default());
        value.profiles.universal = Some(UniversalSettings::default());
        assert!(validate_envelope(&value).is_err());
    }

    #[test]
    fn known_invalid_field_reports_its_path() {
        let mut content = serde_json::to_value(envelope(
            "settings",
            ConfigScope::Settings,
            &AppSettings::default(),
        ))
        .expect("serialize");
        *content
            .pointer_mut("/application/preferences/interface/scale")
            .expect("scale") = serde_json::Value::String("huge".to_string());
        let invalid = serde_json::to_vec(&content).expect("serialize invalid");
        let error = decode_import(&invalid).expect_err("invalid scale");
        assert!(error.contains("application.preferences.interface.scale"));
    }
}
