use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;
use crate::shared::atomic_file::write_atomic;
use crate::state::GameProfile;

const __CONFIG_VERSION: u8 = 2;

#[path = "v3.rs"]
mod v3;
pub use v3::*;

#[path = "payload.rs"]
mod payload;
use payload::*;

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
    let mut settings = AppSettings::load();
    if let Some(loaded) = read_meta().ok().flatten().and_then(|meta| {
        let profile = meta.auto_load_profile.unwrap_or(GameProfile::BladeBall);
        meta.auto_load.and_then(|name| load(&name, profile).ok())
    }) {
        loaded.apply_to(&mut settings);
    }
    let _ = load_v3_auto(&mut settings);
    settings
}

pub fn list() -> Result<Vec<ConfigEntryDto>, String> {
    let directory = config_directory()?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let meta = read_meta()?.unwrap_or_default();
    let auto_profile = meta.auto_load_profile.unwrap_or(GameProfile::BladeBall);
    let mut entries = Vec::new();

    collect_directory(
        &directory,
        GameProfile::BladeBall,
        true,
        &meta.auto_load,
        auto_profile,
        &mut entries,
    )?;
    for profile in [
        GameProfile::Universal,
        GameProfile::BladeBall,
        GameProfile::ViolenceDistrict,
    ] {
        let profile_directory = profile_directory(profile)?;
        if profile_directory.is_dir() {
            collect_directory(
                &profile_directory,
                profile,
                false,
                &meta.auto_load,
                auto_profile,
                &mut entries,
            )?;
        }
    }
    entries.sort_by(|left, right| {
        right
            .modified_at_ms
            .cmp(&left.modified_at_ms)
            .then_with(|| left.name.cmp(&right.name))
    });
    entries.extend(list_v3()?);
    entries.sort_by(|left, right| {
        right
            .modified_at_ms
            .cmp(&left.modified_at_ms)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(entries)
}

#[allow(clippy::too_many_arguments)]
fn collect_directory(
    directory: &Path,
    fallback_profile: GameProfile,
    root: bool,
    auto_load: &Option<String>,
    auto_profile: GameProfile,
    entries: &mut Vec<ConfigEntryDto>,
) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if !path.is_file()
            || path.extension().and_then(|value| value.to_str()) != Some("json")
            || (root
                && path.file_name().and_then(|value| value.to_str()) == Some("config_meta.json"))
        {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if validate_name(name).is_err() {
            continue;
        }
        let loaded = read_config(&path, fallback_profile).ok();
        let profile = loaded
            .as_ref()
            .map(|loaded| loaded.profile)
            .unwrap_or(fallback_profile);
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        let modified_at_ms = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map(|value| value.as_millis() as u64)
            .unwrap_or_default();
        entries.push(ConfigEntryDto {
            id: format!("{profile:?}:{name}"),
            name: name.to_string(),
            scope: ConfigScope::from_profile(profile),
            profile: Some(profile),
            modified_at_ms,
            size: metadata.len(),
            version: __CONFIG_VERSION,
            auto_load: auto_profile == profile && auto_load.as_deref() == Some(name),
        });
    }
    Ok(())
}

pub fn save(name: &str, profile: GameProfile, settings: &AppSettings) -> Result<(), String> {
    let path = config_path(name, profile)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let payload = match profile {
        GameProfile::Universal => ConfigPayload::Universal(Box::new(settings.universal.clone())),
        GameProfile::BladeBall => {
            ConfigPayload::BladeBall(Box::new(BladeBallConfig::from_settings(settings)))
        }
        GameProfile::ViolenceDistrict => {
            ConfigPayload::ViolenceDistrict(Box::new(settings.violence_district.clone()))
        }
        GameProfile::Hypershoot => {
            return Err("game profile is unavailable".to_string());
        }
    };
    let bytes = serde_json::to_vec_pretty(&ScopedConfigFile {
        version: __CONFIG_VERSION,
        profile,
        payload,
    })
    .map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

pub fn load(name: &str, profile: GameProfile) -> Result<LoadedConfig, String> {
    let path = config_path(name, profile)?;
    if path.is_file() {
        return require_profile(read_config(&path, profile)?, profile);
    }
    if profile == GameProfile::BladeBall {
        let legacy = legacy_config_path(name)?;
        if legacy.is_file() {
            return require_profile(
                read_config(&legacy, GameProfile::BladeBall)?,
                GameProfile::BladeBall,
            );
        }
    }
    Err("config does not exist for the active profile".to_string())
}

fn read_config(path: &Path, fallback_profile: GameProfile) -> Result<LoadedConfig, String> {
    crate::games::require_available(fallback_profile)?;
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let raw = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
    if let Ok(file) = serde_json::from_slice::<ScopedConfigFile>(&bytes) {
        let payload_matches = matches!(
            (&file.profile, &file.payload),
            (GameProfile::Universal, ConfigPayload::Universal(_))
                | (GameProfile::BladeBall, ConfigPayload::BladeBall(_))
                | (
                    GameProfile::ViolenceDistrict,
                    ConfigPayload::ViolenceDistrict(_)
                )
        );
        if !matches!(file.version, 1 | __CONFIG_VERSION) || !payload_matches {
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
                .and_then(|value| value.pointer("/payload/settings/aim")),
        );
        return Ok(loaded);
    }
    if let Ok(file) = serde_json::from_slice::<LegacyConfigFile>(&bytes) {
        let payload = match file.profile {
            GameProfile::Universal => ConfigPayload::Universal(Box::new(file.settings.universal)),
            GameProfile::BladeBall => {
                ConfigPayload::BladeBall(Box::new(BladeBallConfig::from_settings(&file.settings)))
            }
            GameProfile::ViolenceDistrict => {
                ConfigPayload::ViolenceDistrict(Box::new(file.settings.violence_district))
            }
            GameProfile::Hypershoot => {
                return Err("game profile is unavailable".to_string());
            }
        };
        let mut loaded = LoadedConfig {
            profile: file.profile,
            payload,
        };
        loaded.migrate_runtime_v2(
            raw.as_ref()
                .and_then(|value| value.pointer("/settings/universal/aimbot")),
            raw.as_ref()
                .and_then(|value| value.pointer("/settings/violence_district/aim")),
        );
        return Ok(loaded);
    }
    serde_json::from_slice::<AppSettings>(&bytes)
        .map(|settings| {
            let payload = match fallback_profile {
                GameProfile::Universal => ConfigPayload::Universal(Box::new(settings.universal)),
                GameProfile::BladeBall => {
                    ConfigPayload::BladeBall(Box::new(BladeBallConfig::from_settings(&settings)))
                }
                GameProfile::ViolenceDistrict => {
                    ConfigPayload::ViolenceDistrict(Box::new(settings.violence_district))
                }
                GameProfile::Hypershoot => {
                    unreachable!("unavailable profiles cannot be config fallbacks")
                }
            };
            let mut loaded = LoadedConfig {
                profile: fallback_profile,
                payload,
            };
            loaded.migrate_runtime_v2(
                raw.as_ref()
                    .and_then(|value| value.pointer("/universal/aimbot")),
                raw.as_ref()
                    .and_then(|value| value.pointer("/violence_district/aim")),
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
    if path.exists() {
        fs::remove_file(path).map_err(|error| error.to_string())?;
    } else if profile == GameProfile::BladeBall {
        let legacy = legacy_config_path(name)?;
        if legacy.exists() {
            fs::remove_file(legacy).map_err(|error| error.to_string())?;
        }
    }
    let mut meta = read_meta()?.unwrap_or_default();
    let meta_profile = meta.auto_load_profile.unwrap_or(GameProfile::BladeBall);
    if meta_profile == profile && meta.auto_load.as_deref() == Some(name) {
        meta.auto_load = None;
        meta.auto_load_profile = None;
        write_meta(&meta)?;
    }
    Ok(())
}

pub fn set_auto_load(name: Option<&str>, profile: GameProfile) -> Result<(), String> {
    if let Some(name) = name {
        let current = load(name, profile)?;
        if current.profile != profile {
            return Err("config profile does not match the active profile".to_string());
        }
    }
    write_meta(&ConfigMeta {
        auto_load: name.map(str::to_string),
        auto_load_profile: name.map(|_| profile),
    })
}

fn config_directory() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("Fatomic").join("configs"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())
}

fn profile_directory(profile: GameProfile) -> Result<PathBuf, String> {
    let name = match profile {
        GameProfile::Universal => "universal",
        GameProfile::BladeBall => "blade_ball",
        GameProfile::ViolenceDistrict => "violence_district",
        GameProfile::Hypershoot => "hypershoot",
    };
    Ok(config_directory()?.join(name))
}

fn config_path(name: &str, profile: GameProfile) -> Result<PathBuf, String> {
    validate_name(name)?;
    Ok(profile_directory(profile)?.join(format!("{name}.json")))
}

fn legacy_config_path(name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    Ok(config_directory()?.join(format!("{name}.json")))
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

#[path = "meta.rs"]
mod meta;
use meta::*;

#[cfg(test)]
#[path = "tests.rs"]
mod store_tests;
