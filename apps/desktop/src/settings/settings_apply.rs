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
                npcs: None,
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
    let raw =
        serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|error| format!("invalid settings: {error}"))?;
    let mut settings =
        serde_json::from_value::<AppSettings>(raw.clone()).map_err(|error| format!("invalid settings: {error}"))?;
    if raw.pointer("/universal/radar").is_none()
        && let Some(radar) = raw.pointer("/violence_district/radar")
    {
        settings.universal.radar =
            serde_json::from_value(radar.clone()).map_err(|error| format!("invalid legacy radar settings: {error}"))?;
    }
    settings.universal.migrate_legacy(&raw);
    settings.validate_for_persistence()?;
    Ok((settings, migration_required(&raw)))

}

fn migrate_file(path: &PathBuf, settings: &AppSettings) -> Result<(), String> {

    let parent = path.parent().ok_or_else(|| "settings directory is unavailable".to_string())?;
    let backup = parent.join(__runtime_v2_backup);
    if !backup.exists() {
        fs::copy(path, &backup).map_err(|error| format!("settings backup failed: {error}"))?;
    }
    let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    write_atomic(path, &bytes)

}

fn migration_required(raw: &serde_json::Value) -> bool {

    raw.pointer("/universal/combat_v2").is_none()
        || (raw.pointer("/universal/radar").is_none() && raw.pointer("/violence_district/radar").is_some())
        || [raw.pointer("/universal/aimbot")].into_iter().flatten().any(|aimbot| {
            [
                "aiming_method",
                "smoothness_multiplier",
                "rage_method_enabled",
                "rage_method",
                "fov_style",
            ]
            .into_iter()
            .any(|key| aimbot.get(key).is_some())
                || ["output_mode", "smoothness_y", "sensitivity"].into_iter().any(|key| aimbot.get(key).is_none())
        })
        || raw
            .pointer("/universal/silent_aim")
            .is_some_and(|silent| {
                silent.get("method").is_some() || silent.get("fov_style").is_some()
            })
        || raw.pointer("/universal/esp").is_some_and(|esp| {
            esp.get("team_esp").is_none() && esp.get("team_check").and_then(serde_json::Value::as_bool).is_some()
        })

}

fn settings_path() -> Result<PathBuf, String> {

    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("A7OMIC").join("settings.json"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())

}

#[cfg(test)]
#[path = "../../tests/unit/settings/settings_apply/inline_tests.rs"]
mod tests;
