use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalModifierSettings {
    pub binding: BoundFeatureSettings,
    pub value: f32,
}

impl UniversalModifierSettings {
    fn with_value(value: f32) -> Self {

        Self { binding: BoundFeatureSettings::default(), value }

    }
}

impl Default for UniversalModifierSettings {
    fn default() -> Self {

        Self::with_value(0.0)

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalPlayerModsSettings {
    pub walkspeed: UniversalModifierSettings,
    pub jump_power: UniversalModifierSettings,
    pub camera_fov: UniversalModifierSettings,

    pub noclip: BoundFeatureSettings,
    pub fly: UniversalModifierSettings,
    pub spinbot: UniversalModifierSettings,
}

impl Default for UniversalPlayerModsSettings {
    fn default() -> Self {

        Self {
            walkspeed: UniversalModifierSettings::with_value(32.0),
            jump_power: UniversalModifierSettings::with_value(50.0),
            camera_fov: UniversalModifierSettings::with_value(70.0),

            noclip: BoundFeatureSettings::default(),
            fly: UniversalModifierSettings::with_value(50.0),
            spinbot: UniversalModifierSettings::with_value(1.0),
        }

    }
}

impl UniversalPlayerModsSettings {
    pub(crate) fn as_player_mods(&self) -> PlayerModsSettings {

        PlayerModsSettings {
            walkspeed_enabled: self.walkspeed.binding.enabled,
            walkspeed: self.walkspeed.value,
            jump_power_enabled: self.jump_power.binding.enabled,
            jump_power: self.jump_power.value,
            camera_fov_enabled: self.camera_fov.binding.enabled,
            camera_fov_degrees: self.camera_fov.value,

            noclip_enabled: self.noclip.enabled,
            fly_enabled: self.fly.binding.enabled,
            fly_speed: self.fly.value,
            spinbot_enabled: self.spinbot.binding.enabled,
            spinbot_speed: self.spinbot.value,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalFastFlagSettings {
    pub continuously_set_fastflags: bool,
    pub fps_boost: bool,
    pub gray_sky: bool,
    pub force_region: bool,
    pub lag_ball: bool,

    pub disable_shadows: bool,
    pub disable_shadows_value: i32,
    pub ping_boost: bool,
    pub low_quality: bool,
    pub low_quality_value: i32,
    pub display_roblox_fps: bool,
    pub fps_ping_boost_streamable: bool,

    pub custom_values: serde_json::Map<String, serde_json::Value>,
    pub excluded_flags: Vec<String>,
}

impl Default for UniversalFastFlagSettings {
    fn default() -> Self {

        Self {
            continuously_set_fastflags: true,
            fps_boost: false,
            gray_sky: false,
            force_region: false,
            lag_ball: false,

            disable_shadows: false,
            disable_shadows_value: 1,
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

impl UniversalFastFlagSettings {
    pub fn as_fastflags(&self) -> FastFlagSettings {

        FastFlagSettings {
            continuously_set_fastflags: self.continuously_set_fastflags,
            fps_boost: self.fps_boost,
            gray_sky: self.gray_sky,
            force_region: self.force_region,
            lag_ball: self.lag_ball,

            disable_shadows: self.disable_shadows,
            disable_shadows_value: self.disable_shadows_value,
            hide_gui: false,
            ping_boost: self.ping_boost,
            low_quality: self.low_quality,
            low_quality_value: self.low_quality_value,
            display_roblox_fps: self.display_roblox_fps,
            fps_ping_boost_streamable: self.fps_ping_boost_streamable,

            custom_values: self.custom_values.clone(),
            excluded_flags: self.excluded_flags.clone(),
        }

    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalSettings {
    pub avatar_visuals: UniversalAvatarVisualSettings,

    pub combat_v2: UniversalCombatSettingsV2,
    pub aimbot: UniversalAimbotSettings,
    pub silent_aim: UniversalSilentAimSettings,
    pub triggerbot: UniversalTriggerbotSettings,

    pub esp: UniversalEspSettings,
    pub player_mods: UniversalPlayerModsSettings,

    pub fastflags: UniversalFastFlagSettings,
    pub utilities: UniversalUtilitiesSettings,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalAvatarVisualSettings {
    pub headless: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalUtilitiesSettings {
    pub array_list_enabled: bool,
    pub damage_reticles_enabled: bool,
    pub lag_notifier_enabled: bool,
    pub music_player_enabled: bool,
    pub target_hud_enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct RankedTrackerSettings {
    pub enabled: bool,
    pub webhook_url: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BallStatsSettings {
    pub debug_target: bool,
    pub parry_visualizer: bool,

    pub targeting: bool,
    pub targeting_color: String,
    pub speed: bool,
    pub speed_color: String,
    pub peak_speed: bool,
    pub peak_speed_color: String,
    pub distance: bool,
    pub distance_color: String,
    pub dot: bool,
    pub dot_color: String,
    pub curve_check: bool,
    pub curve_check_color: String,
}

impl Default for BallStatsSettings {
    fn default() -> Self {

        Self {
            debug_target: false,
            parry_visualizer: false,

            targeting: false,
            targeting_color: "#FFFFFF".to_string(),
            speed: false,
            speed_color: "#00F1FF".to_string(),
            peak_speed: false,
            peak_speed_color: "#00FFFF".to_string(),
            distance: false,
            distance_color: "#FFFFFF".to_string(),
            dot: false,
            dot_color: "#FFFFFF".to_string(),
            curve_check: false,
            curve_check_color: "#FFFFFF".to_string(),
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct MiscSettings {
    pub display_fps: bool,
    pub display_ping: bool,

    pub stream_proof: bool,
    pub stealth_mode: bool,
    pub fast_loading: bool,
    pub auto_select_game: bool,

    pub menu_key_enabled: bool,
    pub menu_keybind: u16,
    pub menu_key_mode: FeatureMode,
    pub menu_key_notify: bool,

    pub staff_detection: bool,
}

impl Default for MiscSettings {
    fn default() -> Self {

        Self {
            display_fps: false,
            display_ping: false,

            stream_proof: true,
            stealth_mode: false,
            fast_loading: true,
            auto_select_game: false,

            menu_key_enabled: true,
            menu_keybind: 45,
            menu_key_mode: FeatureMode::Toggle,
            menu_key_notify: false,

            staff_detection: false,
        }

    }
}
