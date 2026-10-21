use super::*;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimeLaneDto {
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,

    pub deadline_misses: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimePerfDto {
    pub refresh_hz: f32,
    pub roblox_fps: Option<f32>,
    pub ping_ms: Option<f32>,

    pub control: RuntimeLaneDto,
    pub render: RuntimeLaneDto,
    pub maintenance: RuntimeLaneDto,

    pub present_interval: RuntimeLaneDto,
    pub present_fps: f32,
    #[serde(default)]
    pub presented_frames: u64,
    #[serde(default)]
    pub present_render: RuntimeLaneDto,
    #[serde(default)]
    pub overlay_stages: OverlayStagesDto,

    pub dropped_frames: u64,
    pub coalesced_events: u64,

    pub viewport_anchor_mode: String,
    pub viewport_generation: u64,
    pub viewport_age_ms: Option<u64>,
    pub world_generation: u64,
    pub world_age_ms: Option<u64>,
    pub output_intent_age_ms: Option<u64>,

    pub trace_enabled: bool,
    pub trace_events_buffered: usize,
    #[serde(default)]
    pub auto_parry_trace: crate::runtime::AutoParryTraceStatus,

    pub updated_at_ms: u64,
    #[serde(flatten)]
    pub system: SystemTelemetryDto,
    pub alerts: Vec<PerformanceAlertDto>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct OverlayStagesDto {
    pub prepare: RuntimeLaneDto,
    pub acquire: RuntimeLaneDto,
    pub encode: RuntimeLaneDto,
    pub submit: RuntimeLaneDto,
    pub present: RuntimeLaneDto,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimeTraceEventDto {
    pub sequence: u64,
    pub lane: String,
    pub generation: u64,
    pub elapsed_us: u64,
    pub deadline_us: u64,

    pub viewport_generation: u64,
    pub viewport_age_ms: Option<u64>,
    pub world_generation: u64,
    pub world_age_ms: Option<u64>,

    pub anchor_mode: Option<String>,
    pub target_locked: Option<bool>,
    pub target_bone: Option<String>,
    pub aim_error_px: Option<f32>,
    pub intent_age_ms: Option<u64>,

    pub dropped: u64,
    pub coalesced: u64,

    pub combat_v2_mode: Option<UniversalCombatRuntimeMode>,
    pub combat_v2_drop_reason: Option<CombatDropReason>,
    pub shadow_aimbot: Option<CombatShadowReason>,
    pub shadow_trigger: Option<CombatShadowReason>,
    pub shadow_silent: Option<CombatShadowReason>,
}
