use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::payload::BladeBallConfig;
use super::{
    AppSettings, ConfigEntryDto, GameProfile, ScopedConfigFile, config_directory, validate_name,
};
use crate::settings::{ApplicationSettings, UniversalSettings, ViolenceDistrictSettings};
use crate::shared::atomic_file::write_atomic;

const __FORMAT: &str = "a7omic_config";
const __VERSION: u8 = 3;
const __MAX_IMPORT_BYTES: usize = 8 * 1024 * 1024;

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
                version: __VERSION,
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
    if content.len() > __MAX_IMPORT_BYTES {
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
    Ok(ConfigImportResultDto {
        entry,
        migrated,
        replaced: existed,
    })
}

pub(super) fn load_v3_auto(settings: &mut AppSettings) -> Result<(), String> {
    let meta = read_meta()?.unwrap_or_default();
    for scope in [
        ConfigScope::Settings,
        ConfigScope::Universal,
        ConfigScope::BladeBall,
        ConfigScope::ViolenceDistrict,
    ] {
        let Some(name) = meta.auto_load.get(&scope) else {
            continue;
        };
        *settings = load_v3(name, scope, settings)?;
    }
    Ok(())
}

fn envelope(name: &str, scope: ConfigScope, settings: &AppSettings) -> ConfigEnvelope {
    let mut value = ConfigEnvelope {
        format: __FORMAT.to_string(),
        version: __VERSION,
        scope,
        name: name.to_string(),
        created_at_ms: unix_ms(),
        application: None,
        profiles: ConfigProfiles::default(),
    };
    match scope {
        ConfigScope::Settings => value.application = Some(settings.application.clone()),
        ConfigScope::Universal => value.profiles.universal = Some(settings.universal.clone()),
        ConfigScope::BladeBall => {
            value.profiles.blade_ball = Some(BladeBallConfig::from_settings(settings));
        }
        ConfigScope::ViolenceDistrict => {
            value.profiles.violence_district = Some(settings.violence_district.clone());
        }
        ConfigScope::Bundle => {
            value.application = Some(settings.application.clone());
            value.profiles.universal = Some(settings.universal.clone());
            value.profiles.blade_ball = Some(BladeBallConfig::from_settings(settings));
            value.profiles.violence_district = Some(settings.violence_district.clone());
        }
    }
    value
}

fn validate_envelope(value: &ConfigEnvelope) -> Result<(), String> {
    if value.format != __FORMAT {
        return Err("format must be a7omic_config".to_string());
    }
    if value.version != __VERSION {
        return Err(format!("version {} is unsupported", value.version));
    }
    validate_name(&value.name)?;
    let application = value.application.is_some();
    let universal = value.profiles.universal.is_some();
    let blade_ball = value.profiles.blade_ball.is_some();
    let violence = value.profiles.violence_district.is_some();
    let valid = match value.scope {
        ConfigScope::Settings => application && !universal && !blade_ball && !violence,
        ConfigScope::Universal => !application && universal && !blade_ball && !violence,
        ConfigScope::BladeBall => !application && !universal && blade_ball && !violence,
        ConfigScope::ViolenceDistrict => !application && !universal && !blade_ball && violence,
        ConfigScope::Bundle => application && universal && blade_ball && violence,
    };
    if !valid {
        return Err("scope payload does not match the declared scope".to_string());
    }
    let mut check = AppSettings::default();
    apply_envelope(value.clone(), &mut check);
    check.validate_for_persistence()
}

fn apply_envelope(value: ConfigEnvelope, settings: &mut AppSettings) {
    if let Some(application) = value.application {
        settings.application = application;
    }
    if let Some(universal) = value.profiles.universal {
        settings.universal = universal;
    }
    if let Some(blade_ball) = value.profiles.blade_ball {
        blade_ball.apply_to(settings);
    }
    if let Some(violence) = value.profiles.violence_district {
        settings.violence_district = violence;
    }
}

fn affected_scopes(value: &ConfigEnvelope) -> Vec<ConfigScope> {
    let mut scopes = Vec::new();
    if value.application.is_some() {
        scopes.push(ConfigScope::Settings);
    }
    if value.profiles.universal.is_some() {
        scopes.push(ConfigScope::Universal);
    }
    if value.profiles.blade_ball.is_some() {
        scopes.push(ConfigScope::BladeBall);
    }
    if value.profiles.violence_district.is_some() {
        scopes.push(ConfigScope::ViolenceDistrict);
    }
    scopes
}

fn change_labels(value: &ConfigEnvelope) -> Vec<String> {
    affected_scopes(value)
        .into_iter()
        .map(|scope| format!("replace {} settings", scope.directory()))
        .collect()
}

fn decode_import(bytes: &[u8]) -> Result<(ConfigEnvelope, bool), String> {
    let raw = serde_json::from_slice::<serde_json::Value>(bytes)
        .map_err(|error| format!("invalid config JSON: {error}"))?;
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    match serde_path_to_error::deserialize::<_, ConfigEnvelope>(&mut deserializer) {
        Ok(value) => return Ok((value, false)),
        Err(v3_error) => {
            if raw.get("format").is_some() {
                return Err(format!(
                    "invalid config at {}: {}",
                    v3_error.path(),
                    v3_error.inner()
                ));
            }
            if let Ok(file) = serde_json::from_slice::<ScopedConfigFile>(bytes) {
                let mut settings = AppSettings::default();
                super::LoadedConfig {
                    profile: file.profile,
                    payload: file.payload,
                }
                .apply_to(&mut settings);
                let scope = ConfigScope::from_profile(file.profile);
                return Ok((envelope("imported config", scope, &settings), true));
            }
            let looks_like_settings = raw.get("application").is_some()
                || raw.get("universal").is_some()
                || raw.get("auto_parry").is_some()
                || raw.get("misc").is_some();
            if looks_like_settings
                && let Ok(settings) = serde_json::from_slice::<AppSettings>(bytes)
            {
                return Ok((
                    envelope("imported config", ConfigScope::Bundle, &settings),
                    true,
                ));
            }
            return Err(format!(
                "invalid config at {}: {}",
                v3_error.path(),
                v3_error.inner()
            ));
        }
    }
}

fn write_envelope(value: &ConfigEnvelope) -> Result<(), String> {
    let path = config_path(&value.name, value.scope)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

fn read_envelope(path: &Path) -> Result<ConfigEnvelope, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let mut deserializer = serde_json::Deserializer::from_slice(&bytes);
    serde_path_to_error::deserialize(&mut deserializer)
        .map_err(|error| format!("invalid config at {}: {}", error.path(), error.inner()))
}

fn entry_for(path: &Path, value: &ConfigEnvelope) -> Result<ConfigEntryDto, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let modified_at_ms = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis() as u64)
        .unwrap_or_default();
    let meta = read_meta()?.unwrap_or_default();
    Ok(ConfigEntryDto {
        id: format!("{}:{}", value.scope.directory(), value.name),
        name: value.name.clone(),
        scope: value.scope,
        profile: value.scope.profile(),
        modified_at_ms,
        size: metadata.len(),
        version: __VERSION,
        auto_load: meta.auto_load.get(&value.scope) == Some(&value.name),
    })
}

fn root_directory() -> Result<PathBuf, String> {
    Ok(config_directory()?.join("v3"))
}

fn scope_directory(scope: ConfigScope) -> Result<PathBuf, String> {
    Ok(root_directory()?.join(scope.directory()))
}

fn config_path(name: &str, scope: ConfigScope) -> Result<PathBuf, String> {
    validate_name(name)?;
    Ok(scope_directory(scope)?.join(format!("{name}.json")))
}

fn meta_path() -> Result<PathBuf, String> {
    Ok(root_directory()?.join("config_meta.json"))
}

fn read_meta() -> Result<Option<ConfigMetaV3>, String> {
    let path = meta_path()?;
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| format!("invalid v3 config metadata: {error}"))
}

fn write_meta(value: &ConfigMetaV3) -> Result<(), String> {
    let path = meta_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_round_trip_keeps_all_scopes() {
        let settings = AppSettings::default();
        let value = envelope("bundle", ConfigScope::Bundle, &settings);
        validate_envelope(&value).expect("valid bundle");
        assert_eq!(affected_scopes(&value).len(), 4);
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
