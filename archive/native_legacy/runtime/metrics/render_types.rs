use serde::{Deserialize, Serialize};

use crate::games::universal::engine::{CombatDropReason, CombatShadowReason};
use crate::settings::UniversalCombatRuntimeMode;

use super::super::alerts::PerformanceAlertDto;
use super::super::system_telemetry::SystemTelemetryDto;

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
    pub frame_commands: usize,
    pub frame_exact_scene: bool,
    pub frame_world_scene: bool,
    pub frame_world_drawn: bool,
    pub frame_world_depth_meshes: usize,
    pub frame_world_depth_triangles: usize,
    pub frame_world_batches: usize,
    pub frame_world_instances: usize,
    pub world_renderer_ready: bool,
    pub world_renderer_error: Option<String>,
    pub frame_width: u32,
    pub frame_height: u32,
    pub frame_updated_at_ms: u64,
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
    pub updated_at_ms: u64,
    #[serde(flatten)]
    pub system: SystemTelemetryDto,
    pub alerts: Vec<PerformanceAlertDto>,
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
