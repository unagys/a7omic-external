use super::*;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

use crate::shared::atomic_file::write_atomic;

const __runtime_v2_backup: &str = "settings.pre_runtime_v2.json";
#[cfg(test)]
static __temp_sequence: AtomicU64 = AtomicU64::new(0);

impl AppSettings {
    pub fn load() -> Self {
        let Ok(path) = settings_path() else {
            return Self::default();
        };
        let Ok((settings, migrated)) = load_path(&path) else {
            return Self::default();
        };
        if migrated && migrate_file(&path, &settings).is_err() {
            return Self::default();
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        let path = settings_path()?;
        self.validate_for_persistence()?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        write_atomic(&path, &bytes)
    }

    pub(crate) fn validate_for_persistence(&self) -> Result<(), String> {
        let mut checked = self.clone();
        checked.apply(SettingsPatch {
            application: Some(ApplicationPatch::default()),
            blade_ball: Some(BladeBallPatch::default()),
            universal: Some(UniversalPatch {
                combat_v2: Some(UniversalCombatV2Patch::default()),
                aimbot: Some(UniversalAimbotPatch::default()),
                silent_aim: Some(UniversalSilentAimPatch::default()),
                triggerbot: Some(UniversalTriggerbotPatch::default()),
                esp: Some(UniversalEspPatch::default()),
                radar: Some(ViolenceDistrictRadarPatch::default()),
                player_mods: Some(UniversalPlayerModsPatch::default()),
                world: Some(UniversalWorldPatch::default()),
                utilities: Some(UniversalUtilitiesPatch::default()),
                fastflags: Some(UniversalFastFlagPatch::default()),
            }),
            violence_district: Some(ViolenceDistrictPatch::default()),
        })
    }

    pub fn apply(&mut self, patch: SettingsPatch) -> Result<(), String> {
        let mut next = self.clone();

        if let Some(value) = patch.application {
            next.application.apply(value)?;
        }

        if let Some(value) = patch.blade_ball {
            next.blade_ball.apply(value)?;
        }

        if let Some(value) = patch.universal {
            next.universal.apply(value)?;
        }

        if let Some(value) = patch.violence_district {
            next.violence_district.apply(value)?;
        }

        next.application.validate()?;
        *self = next;
        Ok(())
    }
}

fn load_path(path: &PathBuf) -> Result<(AppSettings, bool), String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let raw = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| format!("invalid settings: {error}"))?;
    let mut settings = serde_json::from_value::<AppSettings>(raw.clone())
        .map_err(|error| format!("invalid settings: {error}"))?;
    if raw.pointer("/universal/radar").is_none()
        && let Some(radar) = raw.pointer("/violence_district/radar")
    {
        settings.universal.radar = serde_json::from_value(radar.clone())
            .map_err(|error| format!("invalid legacy radar settings: {error}"))?;
    }
    settings.universal.migrate_legacy(&raw);
    settings.validate_for_persistence()?;
    Ok((settings, runtime_v2_required(&raw)))
}

fn migrate_file(path: &PathBuf, settings: &AppSettings) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "settings directory is unavailable".to_string())?;
    let backup = parent.join(__runtime_v2_backup);
    if !backup.exists() {
        fs::copy(path, &backup).map_err(|error| format!("settings backup failed: {error}"))?;
    }
    let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    write_atomic(path, &bytes)
}

fn runtime_v2_required(raw: &serde_json::Value) -> bool {
    raw.pointer("/universal/combat_v2").is_none()
        || (raw.pointer("/universal/radar").is_none()
            && raw.pointer("/violence_district/radar").is_some())
        || [raw.pointer("/universal/aimbot")]
            .into_iter()
            .flatten()
            .any(|aimbot| {
                [
                    "aiming_method",
                    "smoothness_multiplier",
                    "rage_method_enabled",
                    "rage_method",
                    "fov_style",
                ]
                .into_iter()
                .any(|key| aimbot.get(key).is_some())
                    || ["output_mode", "smoothness_y", "sensitivity"]
                        .into_iter()
                        .any(|key| aimbot.get(key).is_none())
            })
        || raw.pointer("/universal/silent_aim").is_some_and(|silent| {
            silent.get("method").is_some() || silent.get("fov_style").is_some()
        })
}

fn settings_path() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("A7OMIC").join("settings.json"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_directory(label: &str) -> PathBuf {
        let sequence = __temp_sequence.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "a7omic-settings-{label}-{}-{sequence}",
            std::process::id()
        ))
    }

    #[test]
    fn runtime_v2_migration_is_atomic_backed_up_and_idempotent() {
        let directory = test_directory("migration");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");
        let backup = directory.join(__runtime_v2_backup);
        let legacy = serde_json::to_vec_pretty(&serde_json::json!({
            "universal": {
                "aimbot": {
                    "aiming_method": "memory",
                    "smoothness": 0.3,
                    "smoothness_multiplier": 1.8
                }
            }
        }))
        .unwrap();
        fs::write(&path, &legacy).unwrap();

        let (settings, migrated) = load_path(&path).unwrap();
        assert!(migrated);
        migrate_file(&path, &settings).unwrap();

        assert_eq!(fs::read(&backup).unwrap(), legacy);
        let canonical =
            serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
        let aimbot = canonical.pointer("/universal/aimbot").unwrap();
        assert_eq!(aimbot.get("output_mode").unwrap(), "camera_smooth");
        assert_eq!(aimbot.get("sensitivity").unwrap(), 1.8);
        assert!(aimbot.get("aiming_method").is_none());
        assert!(aimbot.get("smoothness_multiplier").is_none());

        let (_, migrated_again) = load_path(&path).unwrap();
        assert!(!migrated_again);
        assert_eq!(fs::read(&backup).unwrap(), legacy);

        fs::remove_file(path).unwrap();
        fs::remove_file(backup).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn invalid_settings_leave_the_original_file_untouched() {
        let directory = test_directory("invalid");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");
        let original = br#"{"universal":{"aimbot":{"output_mode":"broken"}}}"#;
        fs::write(&path, original).unwrap();

        assert!(load_path(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!directory.join(__runtime_v2_backup).exists());

        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
