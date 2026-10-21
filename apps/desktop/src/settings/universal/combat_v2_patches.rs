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
