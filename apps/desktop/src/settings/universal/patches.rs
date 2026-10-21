use super::*;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalAimbotPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,

    pub output_mode: Option<UniversalOutputMode>,
    pub aim_logic: Option<UniversalAimLogic>,
    pub sticky_aim: Option<bool>,
    pub dont_reacquire: Option<bool>,

    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub health_check: Option<bool>,
    pub render_bots: Option<bool>,
    pub fov: Option<f32>,
    pub range: Option<f32>,

    pub smoothing_enabled: Option<bool>,
    pub smoothness: Option<f32>,
    pub smoothness_y: Option<f32>,
    pub sensitivity: Option<f32>,
    pub resolver: Option<bool>,
    pub target_bone: Option<UniversalAimPart>,
    pub airpart_enabled: Option<bool>,
    pub air_target_bone: Option<UniversalAimPart>,

    pub prediction_enabled: Option<bool>,
    pub prediction_keybind: Option<u16>,
    pub prediction_mode: Option<FeatureMode>,
    pub prediction_notify: Option<bool>,
    pub prediction_type: Option<UniversalPredictionType>,
    pub prediction_math_mode: Option<UniversalPredictionMathMode>,
    pub prediction_time_x: Option<f32>,
    pub prediction_time_y: Option<f32>,
    pub prediction_only_fov: Option<bool>,
    pub prediction_point: Option<bool>,
    pub prediction_point_color: Option<String>,

    pub dampen_fall: Option<bool>,
    pub dampen_fall_multiplier: Option<f32>,
    pub fall_multiplier_enabled: Option<bool>,
    pub fall_multiplier_value: Option<f32>,
    pub invert_fall: Option<bool>,
    pub invert_fall_multiplier: Option<f32>,

    pub shake_enabled: Option<bool>,
    pub shake_keybind: Option<u16>,
    pub shake_mode: Option<FeatureMode>,
    pub shake_notify: Option<bool>,
    pub shake_speed: Option<f32>,
    pub shake_smoothness: Option<f32>,
    pub shake_x: Option<f32>,
    pub shake_y: Option<f32>,

    pub show_fov_circle: Option<bool>,
    pub fov_filled: Option<bool>,
    pub fov_color: Option<String>,
    pub fov_glow: Option<bool>,
    pub fov_glow_color: Option<String>,
    pub fov_glow_thickness: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalSilentAimPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,

    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub health_check: Option<bool>,
    pub sticky_aim: Option<bool>,
    pub render_bots: Option<bool>,
    pub range: Option<f32>,
    pub target_bone: Option<UniversalAimPart>,
    pub resolver: Option<bool>,

    pub prediction_enabled: Option<bool>,
    pub prediction_type: Option<UniversalPredictionType>,
    pub prediction_math_mode: Option<UniversalPredictionMathMode>,
    pub prediction_time_x: Option<f32>,
    pub prediction_time_y: Option<f32>,

    pub show_fov_circle: Option<bool>,
    pub fov: Option<f32>,
    pub fov_filled: Option<bool>,
    pub fov_color: Option<String>,
    pub fov_glow: Option<bool>,
    pub fov_glow_color: Option<String>,

    pub redirect_hold_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalTriggerbotPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,

    pub delay_ms: Option<u16>,
    pub release_ms: Option<u16>,
    pub hitbox_multiplier: Option<f32>,
    pub fov: Option<f32>,
    pub fov_check: Option<bool>,
    pub threshold: Option<f32>,
    pub hitchance: Option<u8>,

    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub forcefield_check: Option<bool>,
    pub render_bots: Option<bool>,
    pub target_bone: Option<UniversalAimPart>,

    pub prediction_enabled: Option<bool>,
    pub prediction_keybind: Option<u16>,
    pub prediction_mode: Option<FeatureMode>,
    pub prediction_notify: Option<bool>,
    pub prediction_type: Option<UniversalPredictionType>,
    pub prediction_math_mode: Option<UniversalPredictionMathMode>,
    pub prediction_time_x: Option<f32>,
    pub prediction_time_y: Option<f32>,
    pub prediction_only_fov: Option<bool>,
    pub prediction_point: Option<bool>,
    pub prediction_point_color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalEspPatch {
    pub enabled: Option<bool>,
    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub render_bots: Option<bool>,
    pub max_distance: Option<f32>,

    pub visible_color: Option<String>,
    pub text_color: Option<String>,
    pub not_visible_color: Option<String>,

    pub box_enabled: Option<bool>,
    pub name: Option<bool>,
    pub display_name: Option<bool>,

    pub health_bar: Option<bool>,
    pub health_bar_color: Option<String>,
    pub health_text: Option<bool>,

    pub distance: Option<bool>,
    pub weapons: Option<bool>,
    pub skeleton: Option<bool>,
    pub tracers: Option<bool>,
    pub indicator: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalModifierPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub value: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalPlayerModsPatch {
    pub walkspeed: Option<UniversalModifierPatch>,
    pub jump_power: Option<UniversalModifierPatch>,
    pub camera_fov: Option<UniversalModifierPatch>,

    pub noclip: Option<BoundFeaturePatch>,
    pub fly: Option<UniversalModifierPatch>,
    pub spinbot: Option<UniversalModifierPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalFastFlagPatch {
    pub continuously_set_fastflags: Option<bool>,
    pub fps_boost: Option<bool>,
    pub gray_sky: Option<bool>,
    pub force_region: Option<bool>,
    pub lag_ball: Option<bool>,
    pub disable_shadows: Option<bool>,
    pub disable_shadows_value: Option<i32>,

    pub ping_boost: Option<bool>,
    pub low_quality: Option<bool>,
    pub low_quality_value: Option<i32>,
    pub display_roblox_fps: Option<bool>,
    pub fps_ping_boost_streamable: Option<bool>,

    pub custom_values: Option<serde_json::Map<String, serde_json::Value>>,
    pub excluded_flags: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalPatch {
    pub avatar_visuals: Option<UniversalAvatarVisualPatch>,

    pub combat_v2: Option<UniversalCombatV2Patch>,
    pub aimbot: Option<UniversalAimbotPatch>,
    pub silent_aim: Option<UniversalSilentAimPatch>,
    pub triggerbot: Option<UniversalTriggerbotPatch>,

    pub esp: Option<UniversalEspPatch>,
    pub player_mods: Option<UniversalPlayerModsPatch>,
    pub fastflags: Option<UniversalFastFlagPatch>,
    pub utilities: Option<UniversalUtilitiesPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniversalAvatarVisualPatch {
    pub headless: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalUtilitiesPatch {
    pub array_list_enabled: Option<bool>,
    pub damage_reticles_enabled: Option<bool>,
    pub lag_notifier_enabled: Option<bool>,
    pub music_player_enabled: Option<bool>,
    pub target_hud_enabled: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct RankedTrackerPatch {
    pub enabled: Option<bool>,
    pub webhook_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BallStatsPatch {
    pub debug_target: Option<bool>,
    pub parry_visualizer: Option<bool>,
    pub targeting: Option<bool>,
    pub targeting_color: Option<String>,

    pub speed: Option<bool>,
    pub speed_color: Option<String>,
    pub peak_speed: Option<bool>,
    pub peak_speed_color: Option<String>,

    pub distance: Option<bool>,
    pub distance_color: Option<String>,
    pub dot: Option<bool>,
    pub dot_color: Option<String>,

    pub curve_check: Option<bool>,
    pub curve_check_color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MiscPatch {
    pub display_fps: Option<bool>,
    pub display_ping: Option<bool>,

    pub stream_proof: Option<bool>,
    pub stealth_mode: Option<bool>,

    pub fast_loading: Option<bool>,
    pub auto_select_game: Option<bool>,

    pub menu_key_enabled: Option<bool>,
    pub menu_keybind: Option<u16>,
    pub menu_key_mode: Option<FeatureMode>,
    pub menu_key_notify: Option<bool>,

    pub staff_detection: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsPatch {
    pub assist: Option<AssistPatch>,
    pub application: Option<ApplicationPatch>,
    pub universal: Option<UniversalPatch>,
    pub violence_district: Option<ViolenceDistrictSettings>,

    pub team_check: Option<bool>,
    pub combat_logic_mode: Option<CombatLogicMode>,
    pub auto_parry: Option<AutoParryPatch>,
    pub triggerbot: Option<TriggerbotPatch>,
    pub ability_triggerbot: Option<AbilityTriggerbotPatch>,
    pub auto_spam: Option<AutoSpamPatch>,
    pub manual_spam: Option<ManualSpamPatch>,

    pub ball_stats: Option<BallStatsPatch>,
    pub esp: Option<EspPatch>,
    pub player_mods: Option<PlayerModsPatch>,
    pub player_bindings: Option<PlayerBindingsPatch>,
    pub fastflags: Option<FastFlagPatch>,

    pub ranked_tracker: Option<RankedTrackerPatch>,
    pub misc: Option<MiscPatch>,
}
