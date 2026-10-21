#![allow(non_upper_case_globals)]

use super::*;

pub(crate) const slashes_fury_default_rps: u16 = 500;
pub(crate) const slashes_fury_max_rps: u16 = 500;

pub(crate) fn normalize_slashes_fury_rps(value: u16) -> u16 {

    if value == 1_000 {
        slashes_fury_default_rps
    } else {
        value.clamp(50, slashes_fury_max_rps)
    }

}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TriggerbotSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub parry_type: ParryType,

    pub reaction_time_ms: u16,
    pub no_click_on_spawn: bool,
    pub minimum_speed: f32,
    pub auto_turn_off_auto_parry: bool,

    pub singularity_detection: BoundFeatureSettings,
    pub dribble_detection: BoundFeatureSettings,

    pub randomized_reaction_time: bool,
    pub min_reaction_time_ms: u16,
    pub max_reaction_time_ms: u16,
}

impl Default for TriggerbotSettings {
    fn default() -> Self {

        Self {
            enabled: false,
            keybind: 86,
            mode: FeatureMode::Hold,
            notify: false,
            parry_type: ParryType::Keyboard,

            reaction_time_ms: 0,
            no_click_on_spawn: false,
            minimum_speed: 10.0,
            auto_turn_off_auto_parry: true,

            singularity_detection: BoundFeatureSettings::default(),
            dribble_detection: BoundFeatureSettings::default(),

            randomized_reaction_time: false,
            min_reaction_time_ms: 0,
            max_reaction_time_ms: 100,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AbilityTriggerbotSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,

    pub reaction_time_ms: u16,
    pub no_click_on_spawn: bool,
    pub minimum_speed: f32,

    pub singularity_detection: BoundFeatureSettings,

    pub randomized_reaction_time: bool,
    pub min_reaction_time_ms: u16,
    pub max_reaction_time_ms: u16,
}

impl Default for AbilityTriggerbotSettings {
    fn default() -> Self {

        Self {
            enabled: false,
            keybind: 66,
            mode: FeatureMode::Hold,
            notify: false,

            reaction_time_ms: 0,
            no_click_on_spawn: false,
            minimum_speed: 10.0,

            singularity_detection: BoundFeatureSettings::default(),

            randomized_reaction_time: false,
            min_reaction_time_ms: 0,
            max_reaction_time_ms: 100,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AutoSpamSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,

    #[serde(rename = "kps", alias = "rps")]
    pub rps: u16,
    pub slashes_fury: bool,
    #[serde(rename = "slashes_fury_kps", alias = "slashes_fury_rps")]
    pub slashes_fury_rps: u16,
    pub parry_type: ParryType,

    pub spam_threshold: f32,
    pub min_spam_distance_speed_divisor: f32,
    pub min_spam_distance: f32,
    pub max_speed_divisor: f32,
    pub max_spam_distance: f32,

    pub singularity_check: BoundFeatureSettings,
    pub dribble_detection: BoundFeatureSettings,
    pub pulse_detection: BoundFeatureSettings,

    pub tuning: AutoSpamTuningSettings,
}

impl Default for AutoSpamSettings {
    fn default() -> Self {

        Self {
            enabled: false,
            keybind: 121,
            mode: FeatureMode::Toggle,
            notify: true,

            rps: 300,
            slashes_fury: true,
            slashes_fury_rps: slashes_fury_default_rps,
            parry_type: ParryType::Keyboard,

            spam_threshold: 1.5,
            min_spam_distance_speed_divisor: 5.0,
            min_spam_distance: 26.0,
            max_speed_divisor: 5.0,
            max_spam_distance: 70.0,

            singularity_check: BoundFeatureSettings::default(),
            dribble_detection: BoundFeatureSettings::default(),
            pulse_detection: BoundFeatureSettings::default(),

            tuning: AutoSpamTuningSettings::default(),
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ManualSpamSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    #[serde(rename = "kps", alias = "target_cps", alias = "rps")]
    pub target_cps: u16,
    pub parry_type: ParryType,
}

impl Default for ManualSpamSettings {
    fn default() -> Self {

        Self {
            enabled: false,
            keybind: 122,
            mode: FeatureMode::Hold,
            notify: true,
            target_cps: 300,
            parry_type: ParryType::Keyboard,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct EspSettings {
    pub enabled: bool,

    pub names: bool,
    pub names_color: String,

    pub ability_esp: bool,
    pub ability_esp_keybind: u16,
    pub ability_esp_mode: FeatureMode,
    pub ability_esp_notify: bool,
    pub ability_esp_color: String,

    pub distance: bool,
    pub distance_color: String,

    pub layout: EspLayout,
}

impl Default for EspSettings {
    fn default() -> Self {

        Self {
            enabled: false,

            names: false,
            names_color: "#FFFFFF".to_string(),

            ability_esp: false,
            ability_esp_keybind: 0,
            ability_esp_mode: FeatureMode::Toggle,
            ability_esp_notify: false,
            ability_esp_color: "#FFFFFF".to_string(),

            distance: false,
            distance_color: "#2FD4B1".to_string(),

            layout: EspLayout::Combined,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PlayerModsSettings {
    pub walkspeed_enabled: bool,
    pub walkspeed: f32,

    pub jump_power_enabled: bool,
    pub jump_power: f32,

    pub camera_fov_enabled: bool,
    pub camera_fov_degrees: f32,

    pub noclip_enabled: bool,

    pub fly_enabled: bool,
    pub fly_speed: f32,

    pub spinbot_enabled: bool,
    pub spinbot_speed: f32,
}

impl Default for PlayerModsSettings {
    fn default() -> Self {

        Self {
            walkspeed_enabled: false,
            walkspeed: 32.0,

            jump_power_enabled: false,
            jump_power: 50.0,

            camera_fov_enabled: false,
            camera_fov_degrees: 70.0,

            noclip_enabled: false,

            fly_enabled: false,
            fly_speed: 50.0,

            spinbot_enabled: false,
            spinbot_speed: 1.0,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FeatureBindingSettings {
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
}

impl Default for FeatureBindingSettings {
    fn default() -> Self {

        Self { keybind: 0, mode: FeatureMode::Toggle, notify: false }

    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PlayerBindingsSettings {
    pub walkspeed: FeatureBindingSettings,
    pub jump_power: FeatureBindingSettings,
    pub camera_fov: FeatureBindingSettings,

    pub noclip: FeatureBindingSettings,
    pub fly: FeatureBindingSettings,
    pub spinbot: FeatureBindingSettings,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FastFlagSettings {
    pub continuously_set_fastflags: bool,
    pub fps_boost: bool,
    pub gray_sky: bool,
    pub force_region: bool,
    pub lag_ball: bool,

    pub disable_shadows: bool,
    pub disable_shadows_value: i32,
    pub hide_gui: bool,
    pub ping_boost: bool,
    pub low_quality: bool,
    pub low_quality_value: i32,
    pub display_roblox_fps: bool,
    pub fps_ping_boost_streamable: bool,

    pub custom_values: serde_json::Map<String, serde_json::Value>,
    pub excluded_flags: Vec<String>,
}

impl Default for FastFlagSettings {
    fn default() -> Self {

        Self {
            continuously_set_fastflags: true,
            fps_boost: false,
            gray_sky: false,
            force_region: false,
            lag_ball: false,

            disable_shadows: false,
            disable_shadows_value: 1,
            hide_gui: false,
            ping_boost: false,
            low_quality: false,
            low_quality_value: 44,
            display_roblox_fps: false,
            fps_ping_boost_streamable: false,

            custom_values: serde_json::Map::new(),
            excluded_flags: Vec::new(),
        }

    }
}
