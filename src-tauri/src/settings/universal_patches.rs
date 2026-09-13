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
    pub thickness: Option<f32>,
    pub opacity: Option<f32>,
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
    pub ignore_friends: Option<bool>,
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
    pub fire_chance: Option<u8>,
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
    pub arrow_distance: Option<f32>,
    pub arrow_opacity: Option<f32>,
    pub arrow_size: Option<f32>,
    pub box_fill_opacity: Option<f32>,
    pub box_filled: Option<bool>,
    pub box_outline: Option<bool>,
    pub box_thickness: Option<f32>,
    pub box_type: Option<String>,
    pub fixed_height: Option<f32>,
    pub sizing_type: Option<String>,
    pub chams_enabled: Option<bool>,
    pub chams_fill: Option<bool>,
    pub chams_fill_opacity: Option<f32>,
    pub chams_hidden_fill_color: Option<String>,
    pub chams_outline: Option<bool>,
    pub chams_outline_opacity: Option<f32>,
    pub chams_target_fill_color: Option<String>,
    pub chams_team_fill_color: Option<String>,
    pub chams_through_walls: Option<bool>,
    pub direction_length: Option<f32>,
    pub enemy_esp: Option<bool>,
    pub enabled: Option<bool>,
    pub fade_distance: Option<f32>,
    pub font: Option<String>,
    pub font_size: Option<f32>,
    pub glow: Option<bool>,
    pub glow_color: Option<String>,
    pub glow_thickness: Option<f32>,
    pub head_dot: Option<bool>,
    pub head_dot_glow: Option<bool>,
    pub head_dot_glow_color: Option<String>,
    pub head_dot_glow_size: Option<f32>,
    pub ignore_friends: Option<bool>,
    pub team_check: Option<bool>,
    pub wallcheck: Option<bool>,
    pub render_bots: Option<bool>,
    pub self_esp: Option<bool>,
    pub max_distance: Option<f32>,
    pub visible_color: Option<String>,
    pub text_color: Option<String>,
    pub not_visible_color: Option<String>,
    pub box_enabled: Option<bool>,
    pub name: Option<bool>,
    pub display_name: Option<bool>,
    pub offscreen_style: Option<String>,
    pub health_bar: Option<bool>,
    pub health_bar_color: Option<String>,
    pub health_based_color: Option<bool>,
    pub health_high_color: Option<String>,
    pub health_low_color: Option<String>,
    pub health_text: Option<bool>,
    pub health_text_position: Option<String>,
    pub distance: Option<bool>,
    pub weapons: Option<bool>,
    pub skeleton: Option<bool>,
    pub tracers: Option<bool>,
    pub indicator: Option<bool>,
    pub joint_dots: Option<bool>,
    pub look_direction: Option<bool>,
    pub prediction_dot: Option<bool>,
    pub profile_picture: Option<bool>,
    pub skeleton_thickness: Option<f32>,
    pub snapline: Option<bool>,
    pub target_color: Option<String>,
    pub target_highlight: Option<bool>,
    pub target_line: Option<bool>,
    pub target_part_dot: Option<bool>,
    pub team_color: Option<String>,
    pub team_esp: Option<bool>,
    pub team_label: Option<bool>,
    pub text_background: Option<bool>,
    pub text_background_color: Option<String>,
    pub text_gradient: Option<bool>,
    pub text_gradient_color: Option<String>,
    pub text_outline: Option<bool>,
    pub text_shadow: Option<bool>,
    pub tracer_origin: Option<String>,
    pub tracer_thickness: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalModifierPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub value: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalClickTpPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub notify: Option<bool>,
    pub max_distance: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalHitboxPatch {
    pub enabled: Option<bool>,
    pub visualize: Option<bool>,
    pub team_check: Option<bool>,
    pub health_check: Option<bool>,
    pub size: Option<f32>,
    pub part: Option<UniversalHitboxPart>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalBacktrackPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub use_tick: Option<bool>,
    pub interval_ms: Option<u16>,
    pub visualize: Option<bool>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalTargetHoveringPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub display_circle: Option<bool>,
    pub color: Option<String>,
    pub radius: Option<f32>,
    pub speed: Option<f32>,
    pub team_check: Option<bool>,
    pub health_check: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalDesyncPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub remove_walk_animation: Option<bool>,
    pub display_server_position: Option<bool>,
    pub reset_on_desync_off: Option<bool>,
    pub use_tick: Option<bool>,
    pub interval_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalTimerPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub multiply: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalPlayerModsPatch {
    pub walkspeed: Option<UniversalModifierPatch>,
    pub jump_power: Option<UniversalModifierPatch>,
    pub infinite_jump: Option<BoundFeaturePatch>,
    pub anti_fling: Option<BoundFeaturePatch>,
    pub click_tp: Option<UniversalClickTpPatch>,
    pub hitbox_extender: Option<UniversalHitboxPatch>,
    pub backtrack: Option<UniversalBacktrackPatch>,
    pub target_hovering: Option<UniversalTargetHoveringPatch>,
    pub desync: Option<UniversalDesyncPatch>,
    pub timer: Option<UniversalTimerPatch>,
    pub camera_fov: Option<UniversalModifierPatch>,
    pub noclip: Option<BoundFeaturePatch>,
    pub fly: Option<UniversalModifierPatch>,
    pub float: Option<UniversalModifierPatch>,
    pub spinbot: Option<UniversalModifierPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalWorldValuePatch {
    pub enabled: Option<bool>,
    pub value: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalWorldColorPatch {
    pub enabled: Option<bool>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalFogPatch {
    pub enabled: Option<bool>,
    pub start: Option<f32>,
    pub end: Option<f32>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalSkyPatch {
    pub enabled: Option<bool>,
    pub skybox_bk: Option<String>,
    pub skybox_dn: Option<String>,
    pub skybox_ft: Option<String>,
    pub skybox_lf: Option<String>,
    pub skybox_rt: Option<String>,
    pub skybox_up: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalWorldPatch {
    pub time: Option<UniversalWorldValuePatch>,
    pub brightness: Option<UniversalWorldValuePatch>,
    pub ambient: Option<UniversalWorldColorPatch>,
    pub fog: Option<UniversalFogPatch>,
    pub exposure: Option<UniversalWorldValuePatch>,
    pub sky: Option<UniversalSkyPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalCrosshairPatch {
    pub enabled: Option<bool>,
    pub color: Option<String>,
    pub dot: Option<bool>,
    pub dot_color: Option<String>,
    pub dot_color_enabled: Option<bool>,
    pub dot_scale: Option<f32>,
    pub follow_target: Option<bool>,
    pub size: Option<f32>,
    pub gap: Option<f32>,
    pub lines: Option<bool>,
    pub opacity: Option<f32>,
    pub outline: Option<bool>,
    pub outline_color: Option<String>,
    pub outline_thickness: Option<f32>,
    pub rotation: Option<f32>,
    pub segments: Option<u8>,
    pub spin_enabled: Option<bool>,
    pub spin_speed: Option<f32>,
    pub target_color: Option<String>,
    pub target_color_enabled: Option<bool>,
    pub thickness: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalUtilitiesPatch {
    pub array_list_enabled: Option<bool>,
    pub crosshair: Option<UniversalCrosshairPatch>,
    pub damage_reticles_enabled: Option<bool>,
    pub lag_notifier_enabled: Option<bool>,
    pub music_player_enabled: Option<bool>,
    pub target_hud_enabled: Option<bool>,
    pub anti_afk: Option<UniversalAntiAfkPatch>,
    pub auto_clicker: Option<UniversalAutoClickerPatch>,
    pub freecam: Option<UniversalFreecamPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalFreecamPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub speed: Option<f32>,
    pub sensitivity: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalAntiAfkPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub idle_seconds: Option<u32>,
    pub key: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalAutoClickerPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub clicks_per_second: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalFastFlagPatch {
    pub continuously_set_fastflags: Option<bool>,
    pub custom_values: Option<serde_json::Map<String, serde_json::Value>>,
    pub fps_boost: Option<bool>,
    pub gray_sky: Option<bool>,
    pub lag_ball: Option<bool>,
    pub disable_shadows: Option<bool>,
    pub disable_shadows_value: Option<i32>,
    pub ping_boost: Option<bool>,
    pub low_quality: Option<bool>,
    pub low_quality_value: Option<i32>,
    pub display_roblox_fps: Option<bool>,
    pub excluded_flags: Option<Vec<String>>,
    pub fps_ping_boost_streamable: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UniversalPatch {
    pub combat_v2: Option<UniversalCombatV2Patch>,
    pub aimbot: Option<UniversalAimbotPatch>,
    pub silent_aim: Option<UniversalSilentAimPatch>,
    pub triggerbot: Option<UniversalTriggerbotPatch>,
    pub esp: Option<UniversalEspPatch>,
    pub radar: Option<ViolenceDistrictRadarPatch>,
    pub player_mods: Option<UniversalPlayerModsPatch>,
    pub world: Option<UniversalWorldPatch>,
    pub utilities: Option<UniversalUtilitiesPatch>,
    pub npcs: Option<Vec<UniversalNpcSettings>>,
    pub fastflags: Option<UniversalFastFlagPatch>,
}
