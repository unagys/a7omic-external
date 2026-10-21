#![allow(non_upper_case_globals)]

use super::*;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

use crate::shared::atomic_file::write_atomic;

const runtime_v2_backup: &str = "settings.pre_runtime_v2.json";
#[cfg(test)]
static temp_sequence: AtomicU64 = AtomicU64::new(0);

impl AppSettings {
    pub(crate) fn automatic_input_enabled(&self) -> bool {

        self.auto_parry.enabled
            || self.triggerbot.enabled
            || self.ability_triggerbot.enabled
            || self.auto_spam.enabled
            || self.manual_spam.enabled
            || self.auto_parry.auto_curve_enabled
            || self.auto_parry.preparry_enabled
            || self.auto_parry.kill_pre_parry

    }

    pub(crate) fn disable_automatic_input(&mut self) -> bool {

        let changed = self.automatic_input_enabled();
        self.auto_parry.enabled = false;
        self.triggerbot.enabled = false;
        self.ability_triggerbot.enabled = false;
        self.auto_spam.enabled = false;
        self.manual_spam.enabled = false;
        self.auto_parry.auto_curve_enabled = false;
        self.auto_parry.preparry_enabled = false;
        self.auto_parry.kill_pre_parry = false;

        changed

    }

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
            assist: Some(AssistPatch::default()),

            universal: Some(UniversalPatch {
                combat_v2: Some(UniversalCombatV2Patch::default()),
                aimbot: Some(UniversalAimbotPatch::default()),
                silent_aim: Some(UniversalSilentAimPatch::default()),
                triggerbot: Some(UniversalTriggerbotPatch::default()),
                esp: Some(UniversalEspPatch::default()),
                player_mods: Some(UniversalPlayerModsPatch::default()),
                fastflags: Some(UniversalFastFlagPatch::default()),
                utilities: Some(UniversalUtilitiesPatch::default()),
                ..Default::default()
            }),
            violence_district: Some(self.violence_district.clone()),

            auto_parry: Some(AutoParryPatch::default()),
            triggerbot: Some(TriggerbotPatch::default()),
            ability_triggerbot: Some(AbilityTriggerbotPatch::default()),
            auto_spam: Some(AutoSpamPatch::default()),
            manual_spam: Some(ManualSpamPatch::default()),

            esp: Some(EspPatch::default()),
            player_mods: Some(PlayerModsPatch::default()),
            player_bindings: Some(PlayerBindingsPatch::default()),
            fastflags: Some(FastFlagPatch::default()),

            ranked_tracker: Some(RankedTrackerPatch::default()),
            misc: Some(MiscPatch::default()),
            ..Default::default()
        })

    }

    pub fn apply(&mut self, patch: SettingsPatch) -> Result<(), String> {

        let mut next = self.clone();

        let enabling_assist = patch
            .assist
            .as_ref()
            .and_then(|patch| patch.binding.as_ref())
            .is_some_and(|binding| binding.enabled == Some(true));
        if let Some(value) = patch.assist {

            apply_bound(&mut next.assist.binding, value.binding)?;
            set(&mut next.assist.singularity_detection, value.singularity_detection);
            set(&mut next.assist.singularity_response, value.singularity_response);
            set(&mut next.assist.dribble_detection, value.dribble_detection);
            set(&mut next.assist.cooldown_protection, value.cooldown_protection);
            set(&mut next.assist.cue_mode, value.cue_mode);
            set(&mut next.assist.cue_advance_ms, value.cue_advance_ms);
            set(&mut next.assist.rescue_lead_ms, value.rescue_lead_ms);
            set(&mut next.assist.sound_volume, value.sound_volume);

            if next.assist.cue_advance_ms > 200 || next.assist.rescue_lead_ms > 500 || next.assist.sound_volume > 100 {
                return Err("Assist timing or volume is outside its supported range".to_string());
            }

        }

        if let Some(value) = patch.application {
            next.application.apply(value)?;
        }
        if let Some(value) = patch.universal {
            next.universal.apply(value)?;
        }
        if let Some(value) = patch.violence_district {

            value.validate()?;
            next.violence_district = value;

        }

        if let Some(value) = patch.team_check {
            next.team_check = value;
        }
        set(&mut next.combat_logic_mode, patch.combat_logic_mode);

        if let Some(value) = patch.auto_parry {
            next.auto_parry.apply(value)?;
        }
        if let Some(value) = patch.triggerbot {
            next.triggerbot.apply(value)?;
        }
        if let Some(value) = patch.ability_triggerbot {
            next.ability_triggerbot.apply(value)?;
        }
        if let Some(value) = patch.auto_spam {
            next.auto_spam.apply(value)?;
        }
        if let Some(value) = patch.manual_spam {
            next.manual_spam.apply(value)?;
        }

        if next.assist.binding.enabled {

            if !enabling_assist && next.automatic_input_enabled() {
                return Err("Turn off Assist before enabling automatic input".to_string());
            }
            next.disable_automatic_input();

        }

        if let Some(value) = patch.ball_stats {

            set(&mut next.ball_stats.debug_target, value.debug_target);
            set(&mut next.ball_stats.parry_visualizer, value.parry_visualizer);
            set(&mut next.ball_stats.targeting, value.targeting);
            set_color(&mut next.ball_stats.targeting_color, value.targeting_color)?;

            set(&mut next.ball_stats.speed, value.speed);
            set_color(&mut next.ball_stats.speed_color, value.speed_color)?;
            set(&mut next.ball_stats.peak_speed, value.peak_speed);
            set_color(&mut next.ball_stats.peak_speed_color, value.peak_speed_color)?;

            set(&mut next.ball_stats.distance, value.distance);
            set_color(&mut next.ball_stats.distance_color, value.distance_color)?;
            set(&mut next.ball_stats.dot, value.dot);
            set_color(&mut next.ball_stats.dot_color, value.dot_color)?;
            set(&mut next.ball_stats.curve_check, value.curve_check);
            set_color(&mut next.ball_stats.curve_check_color, value.curve_check_color)?;

        }

        if let Some(value) = patch.esp {

            set(&mut next.esp.enabled, value.enabled);
            set(&mut next.esp.names, value.names);
            set_color(&mut next.esp.names_color, value.names_color)?;

            set(&mut next.esp.ability_esp, value.ability_esp);
            set(&mut next.esp.ability_esp_keybind, value.ability_esp_keybind);
            set(&mut next.esp.ability_esp_mode, value.ability_esp_mode);
            set(&mut next.esp.ability_esp_notify, value.ability_esp_notify);
            set_color(&mut next.esp.ability_esp_color, value.ability_esp_color)?;

            set(&mut next.esp.distance, value.distance);
            set_color(&mut next.esp.distance_color, value.distance_color)?;
            set(&mut next.esp.layout, value.layout);
            validate_optional_key("ability ESP keybind", next.esp.ability_esp_keybind)?;

        }

        if let Some(value) = patch.player_mods {
            next.player_mods.apply(value)?;
        }
        if let Some(value) = patch.player_bindings {
            next.player_bindings.apply(value)?;
        }
        if let Some(value) = patch.fastflags {
            next.fastflags.apply(value)?;
        }
        if let Some(value) = patch.ranked_tracker {
            next.ranked_tracker.apply(value)?;
        }

        if let Some(value) = patch.misc {
            next.application.apply(ApplicationPatch {
                preferences: Some(PreferencesPatch {
                    behavior: Some(BehaviorPatch {
                        fast_loading: value.fast_loading,
                        auto_reconnect: value.auto_select_game,
                        display_fps: value.display_fps,
                        display_ping: value.display_ping,
                        staff_detection: value.staff_detection,
                        ..Default::default()
                    }),
                    keybinds: Some(KeybindsPatch {
                        menu_key_enabled: value.menu_key_enabled,
                        menu_keybind: value.menu_keybind,
                        menu_key_mode: value.menu_key_mode,
                        menu_key_notify: value.menu_key_notify,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                security: Some(SecurityPatch {
                    stream_proof: value.stream_proof,
                    stealth_mode: value.stealth_mode,
                    ..Default::default()
                }),
                ..Default::default()
            })?;
        }

        next.application.validate()?;

        *self = next;
        Ok(())

    }
}

fn load_path(path: &PathBuf) -> Result<(AppSettings, bool), String> {

    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let raw_value =
        serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|error| format!("invalid settings: {error}"))?;
    let mut settings = serde_json::from_value::<AppSettings>(raw_value.clone())
        .map_err(|error| format!("invalid settings: {error}"))?;

    let migrate_humanizer = raw_value.pointer("/auto_parry/humanizer_enabled").and_then(serde_json::Value::as_bool)
        == Some(true)
        && raw_value.pointer("/auto_parry/multiplier_timing").is_none();
    if migrate_humanizer {

        settings.auto_parry.multiplier_timing = true;
        if settings.auto_parry.accuracy < 0.5 {
            settings.auto_parry.accuracy = 1.5;
        }

    }

    settings.auto_spam.slashes_fury_rps = normalize_slashes_fury_rps(settings.auto_spam.slashes_fury_rps);
    settings.auto_spam.parry_type = ParryType::Keyboard;
    settings.manual_spam.parry_type = ParryType::Keyboard;
    settings.universal.migrate_legacy(&raw_value);
    settings.violence_district.aim.migrate_legacy(raw_value.pointer("/violence_district/aim"));

    settings.validate_for_persistence()?;
    Ok((settings, runtime_v2_required(&raw_value)))

}

fn migrate_file(path: &PathBuf, settings: &AppSettings) -> Result<(), String> {

    let parent = path.parent().ok_or_else(|| "settings directory is unavailable".to_string())?;
    let backup = parent.join(runtime_v2_backup);
    if !backup.exists() {
        fs::copy(path, &backup).map_err(|error| format!("settings backup failed: {error}"))?;
    }

    let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    write_atomic(path, &bytes)

}

fn runtime_v2_required(raw: &serde_json::Value) -> bool {

    raw.pointer("/universal/combat_v2").is_none()
        || [raw.pointer("/universal/aimbot"), raw.pointer("/violence_district/aim")].into_iter().flatten().any(
            |aimbot| {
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
            },
        )
        || raw
            .pointer("/universal/silent_aim")
            .is_some_and(|silent| silent.get("method").is_some() || silent.get("fov_style").is_some())

}

fn settings_path() -> Result<PathBuf, String> {

    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|path| path.join("Fatomic").join("settings.json"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())

}

#[cfg(test)]
#[path = "../../tests/unit/settings/apply/inline_tests.rs"]
mod tests;
