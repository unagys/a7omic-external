use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{AppSettings, UniversalSettings};
use crate::shared::atomic_file::write_atomic;
use crate::state::GameProfile;

const __config_version: u8 = 2;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "settings")]
enum ConfigPayload {
    Universal(Box<UniversalSettings>),
}

pub struct LoadedConfig {
    pub profile: GameProfile,
    payload: ConfigPayload,
}

impl LoadedConfig {
    fn migrate_universal(&mut self, aimbot: Option<&Value>, esp: Option<&Value>) {
        let ConfigPayload::Universal(universal) = &mut self.payload;
        universal.migrate_legacy_aimbot(aimbot);
        universal.migrate_legacy_esp(esp);
    }

    fn migrate_runtime_v2(
        &mut self,
        universal_aimbot: Option<&Value>,
        universal_esp: Option<&Value>,
    ) {
        self.migrate_universal(universal_aimbot, universal_esp);
    }

    pub fn apply_to(self, settings: &mut AppSettings) {
        let ConfigPayload::Universal(universal) = self.payload;
        settings.universal = *universal;
    }
}

#[path = "v3.rs"]
mod v3;
pub use v3::*;

#[derive(Clone, Debug, Serialize)]
pub struct ConfigEntryDto {
    pub id: String,
    pub name: String,
    pub scope: ConfigScope,
    pub profile: Option<GameProfile>,
    pub modified_at_ms: u64,
    pub size: u64,
    pub version: u8,
    pub auto_load: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ScopedConfigFile {
    version: u8,
    profile: GameProfile,
    payload: ConfigPayload,
}

#[derive(Clone, Debug, Deserialize)]
struct LegacyConfigFile {
    profile: GameProfile,
    settings: AppSettings,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct ConfigMeta {
    auto_load: Option<String>,
    #[serde(default)]
    auto_load_profile: Option<GameProfile>,
}

pub fn load_startup() -> AppSettings {
    let settings = AppSettings::load();
    let mut next = settings.clone();
    let result = (|| {
        if let Some(name) = read_meta()?.unwrap_or_default().auto_load {
            load(&name, GameProfile::Universal)?.apply_to(&mut next);
        }
        load_v3_auto(&mut next)?;
        next.validate_for_persistence()
    })();
    if result.is_ok() { next } else { settings }
}

pub fn list() -> Result<Vec<ConfigEntryDto>, String> {
    let directory = profile_directory(GameProfile::Universal)?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let meta = read_meta()?.unwrap_or_default();
    let mut entries = Vec::new();
    collect_directory(&directory, &meta.auto_load, &mut entries)?;
    entries.extend(list_v3()?);
    entries.sort_by(|left, right| {
        right
            .modified_at_ms
            .cmp(&left.modified_at_ms)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(entries)
}

fn collect_directory(
    directory: &Path,
    auto_load: &Option<String>,
    entries: &mut Vec<ConfigEntryDto>,
) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if validate_name(name).is_err() {
            continue;
        }
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        let modified_at_ms = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map(|value| value.as_millis() as u64)
            .unwrap_or_default();
        entries.push(ConfigEntryDto {
            id: format!("Universal:{name}"),
            name: name.to_string(),
            scope: ConfigScope::Universal,
            profile: Some(GameProfile::Universal),
            modified_at_ms,
            size: metadata.len(),
            version: __config_version,
            auto_load: auto_load.as_deref() == Some(name),
        });
    }
    Ok(())
}

pub fn save(name: &str, profile: GameProfile, settings: &AppSettings) -> Result<(), String> {
    let path = config_path(name, profile)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let payload = ConfigPayload::Universal(Box::new(settings.universal.clone()));
    let bytes = serde_json::to_vec_pretty(&ScopedConfigFile {
        version: __config_version,
        profile,
        payload,
    })
    .map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

pub fn load(name: &str, profile: GameProfile) -> Result<LoadedConfig, String> {
    let path = config_path(name, profile)?;
    if !path.is_file() {
        return Err("config does not exist for the active profile".to_string());
    }
    require_profile(read_config(&path, profile)?, profile)
}

fn read_config(path: &Path, fallback_profile: GameProfile) -> Result<LoadedConfig, String> {
    crate::games::require_available(fallback_profile)?;
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let raw = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
    if let Ok(file) = serde_json::from_slice::<ScopedConfigFile>(&bytes) {
        if !matches!(file.version, 1 | __config_version) {
            return Err("config profile payload is invalid".to_string());
        }
        let mut loaded = LoadedConfig {
            profile: file.profile,
            payload: file.payload,
        };
        loaded.migrate_runtime_v2(
            raw.as_ref()
                .and_then(|value| value.pointer("/payload/settings/aimbot")),
            raw.as_ref()
                .and_then(|value| value.pointer("/payload/settings/esp")),
        );
        return Ok(loaded);
    }
    if let Ok(file) = serde_json::from_slice::<LegacyConfigFile>(&bytes) {
        let mut loaded = LoadedConfig {
            profile: file.profile,
            payload: ConfigPayload::Universal(Box::new(file.settings.universal)),
        };
        loaded.migrate_runtime_v2(
            raw.as_ref()
                .and_then(|value| value.pointer("/settings/universal/aimbot")),
            raw.as_ref()
                .and_then(|value| value.pointer("/settings/universal/esp")),
        );
        return Ok(loaded);
    }
    serde_json::from_slice::<AppSettings>(&bytes)
        .map(|settings| {
            let mut loaded = LoadedConfig {
                profile: fallback_profile,
                payload: ConfigPayload::Universal(Box::new(settings.universal)),
            };
            loaded.migrate_runtime_v2(
                raw.as_ref()
                    .and_then(|value| value.pointer("/universal/aimbot")),
                raw.as_ref()
                    .and_then(|value| value.pointer("/universal/esp")),
            );
            loaded
        })
        .map_err(|error| format!("invalid config: {error}"))
}

fn require_profile(loaded: LoadedConfig, profile: GameProfile) -> Result<LoadedConfig, String> {
    if loaded.profile != profile {
        return Err("config profile does not match the active profile".to_string());
    }
    Ok(loaded)
}

pub fn delete(name: &str, profile: GameProfile) -> Result<(), String> {
    let path = config_path(name, profile)?;
    let mut meta = read_meta()?.unwrap_or_default();
    if meta.auto_load.as_deref() == Some(name) {
        meta.auto_load = None;
        meta.auto_load_profile = None;
        write_meta(&meta)?;
    }
    if path.exists() {
        fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn set_auto_load(name: Option<&str>, profile: GameProfile) -> Result<(), String> {
    if let Some(name) = name {
        let mut settings = AppSettings::default();
        load(name, profile)?.apply_to(&mut settings);
        settings.validate_for_persistence()?;
    }
    write_meta(&ConfigMeta {
        auto_load: name.map(str::to_string),
        auto_load_profile: name.map(|_| profile),
    })
}

fn config_directory() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("A7OMIC").join("configs"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())
}

fn profile_directory(profile: GameProfile) -> Result<PathBuf, String> {
    let _ = profile;
    Ok(config_directory()?.join("universal"))
}

fn config_path(name: &str, profile: GameProfile) -> Result<PathBuf, String> {
    validate_name(name)?;
    Ok(profile_directory(profile)?.join(format!("{name}.json")))
}

fn validate_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, ' ' | '-' | '_')
        });
    if !valid || name.trim() != name {
        return Err(
            "config name may use letters, numbers, spaces, hyphens, and underscores".to_string(),
        );
    }
    Ok(())
}

fn meta_path() -> Result<PathBuf, String> {
    Ok(config_directory()?.join("config_meta.json"))
}

fn read_meta() -> Result<Option<ConfigMeta>, String> {
    let path = meta_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| format!("invalid config metadata: {error}"))
}

fn write_meta(meta: &ConfigMeta) -> Result<(), String> {
    let path = meta_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(meta).map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

#[cfg(test)]
#[path = "configs_tests.rs"]
mod store_tests;
