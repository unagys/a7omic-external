use super::*;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalScoreWeightsPatch {
    pub fov: Option<f32>,
    pub distance: Option<f32>,
    pub health: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalFovPatch {
    pub gate_enabled: Option<bool>,
    pub circle_visible: Option<bool>,
    pub unit: Option<UniversalFovUnit>,
    pub radius: Option<f32>,
    pub anchor: Option<UniversalFovAnchor>,
    pub filled: Option<bool>,
    pub color: Option<String>,
    pub glow: Option<bool>,
    pub glow_color: Option<String>,
    pub glow_thickness: Option<f32>,
    pub break_scale: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalProjectilePatch {
    pub available: Option<bool>,
    pub launch_speed: Option<f32>,
    pub gravity: Option<f32>,
    pub launch_delay_ms: Option<f32>,
    pub radius: Option<f32>,
    pub max_flight_ms: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalPredictionPatch {
    pub enabled: Option<bool>,
    pub motion_model: Option<UniversalMotionModel>,
    pub lead_mode: Option<UniversalLeadMode>,
    pub manual_horizontal_ms: Option<f32>,
    pub manual_vertical_ms: Option<f32>,
    pub network_model: Option<UniversalNetworkModel>,
    pub network_ratio: Option<f32>,
    pub user_bias_ms: Option<f32>,
    pub max_effective_ms: Option<f32>,
    pub projectile: Option<UniversalProjectilePatch>,
    pub debug_point: Option<bool>,
    pub debug_point_color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalMotionPatch {
    pub source: Option<UniversalMotionSource>,
    pub history_samples: Option<u8>,
    pub history_window_ms: Option<u16>,
    pub recent_half_life_ms: Option<f32>,
    pub residual_threshold_studs: Option<f32>,
    pub teleport_distance_studs: Option<f32>,
    pub teleport_speed_studs_per_second: Option<f32>,
    pub raw_fallback_confidence: Option<f32>,
    pub history_confidence: Option<f32>,
    pub acceleration_confidence: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalTargetingPatch {
    pub priority: Option<UniversalTargetPriority>,
    pub weights: Option<UniversalScoreWeightsPatch>,
    pub hit_part_mode: Option<UniversalHitPartMode>,
    pub fixed_part: Option<UniversalAimPart>,
    pub air_part_enabled: Option<bool>,
    pub air_part: Option<UniversalAimPart>,
    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub health_check: Option<bool>,
    pub forcefield_check: Option<bool>,
    pub render_bots: Option<bool>,
    pub range: Option<f32>,
    pub sticky: Option<bool>,
    pub dont_reacquire: Option<bool>,
    pub switch_margin: Option<f32>,
    pub switch_dwell_ms: Option<u16>,
    pub break_dwell_ms: Option<u16>,
    pub occlusion_break_ms: Option<u16>,
    pub fov: Option<UniversalFovPatch>,
    pub prediction: Option<UniversalPredictionPatch>,
    pub motion: Option<UniversalMotionPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalSmoothingPatch {
    pub method: Option<UniversalSmoothingMethod>,
    pub response_x_ms: Option<f32>,
    pub response_y_ms: Option<f32>,
    pub max_angular_rate_degrees_per_second: Option<f32>,
    pub max_angular_acceleration_degrees_per_second_squared: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalOutputPatch {
    pub mode: Option<UniversalCombatOutputMode>,
    pub smoothing: Option<UniversalSmoothingPatch>,
    pub sensitivity: Option<f32>,
    pub shake_enabled: Option<bool>,
    pub shake_speed: Option<f32>,
    pub shake_x: Option<f32>,
    pub shake_y: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalAimbotV2Patch {
    pub binding: Option<BoundFeaturePatch>,
    pub targeting: Option<UniversalTargetingPatch>,
    pub output: Option<UniversalOutputPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalTriggerV2Patch {
    pub binding: Option<BoundFeaturePatch>,
    pub targeting: Option<UniversalTargetingPatch>,
    pub hit_test: Option<UniversalTriggerHitTest>,
    pub precision: Option<UniversalTriggerPrecision>,
    pub delay_mode: Option<UniversalTriggerDelayMode>,
    pub delay_min_ms: Option<u16>,
    pub delay_max_ms: Option<u16>,
    pub release_ms: Option<u16>,
    pub cooldown_ms: Option<u16>,
    pub world_scale: Option<f32>,
    pub screen_padding_px: Option<f32>,
    pub fire_chance: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalSilentV2Patch {
    pub binding: Option<BoundFeaturePatch>,
    pub targeting: Option<UniversalTargetingPatch>,
    pub method: Option<UniversalSilentMethod>,
    pub hold_mode: Option<UniversalRedirectHoldMode>,
    pub redirect_hold_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalCombatV2Patch {
    pub runtime_mode: Option<UniversalCombatRuntimeMode>,
    pub aimbot: Option<UniversalAimbotV2Patch>,
    pub trigger: Option<UniversalTriggerV2Patch>,
    pub silent: Option<UniversalSilentV2Patch>,
}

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
