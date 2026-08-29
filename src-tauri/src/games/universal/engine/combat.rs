use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::*;
use crate::settings::{
    UniversalCombatOutputMode, UniversalCombatSettingsV2, UniversalFovAnchor, UniversalFovSettings,
    UniversalFovUnit, UniversalHitPartMode, UniversalLeadMode, UniversalMotionModel,
    UniversalMotionSettings, UniversalMotionSource, UniversalNetworkModel,
    UniversalPredictionSettings, UniversalSmoothingMethod, UniversalTargetPriority,
    UniversalTargetingSettings, UniversalTriggerDelayMode, UniversalTriggerHitTest,
    UniversalTriggerPrecision,
};

mod combat_input;
mod combat_types;
mod control;
mod dispatch;

#[cfg(test)]
pub(in crate::games::universal::engine) use combat_input::hook_ignores;
use combat_input::*;
pub use combat_types::*;
pub(crate) use control::CameraAccess;
#[cfg(test)]
pub use control::CombatShadowDiffDto;
pub use control::{CombatShadowReason, UniversalActivity, UniversalEngine, UniversalStateDto};
#[cfg(test)]
pub(in crate::games::universal::engine) use control::{
    redirect_point, restore_retry_allowed, silent_identity_matches, smooth_axis_factor,
    smooth_axis_factor_dt,
};
pub use dispatch::DispatchReceipt;
pub(crate) use dispatch::{CombatDispatcher, RuntimeDispatchBackend};

#[derive(Clone, Copy, Debug)]
struct MotionSample {
    sequence: u64,
    timestamp: Duration,
    position: Vec3,
}

#[derive(Clone, Debug, Default)]
struct MotionHistory {
    samples: VecDeque<MotionSample>,
}

#[derive(Clone, Copy, Debug, Default)]
struct AirFallbackState {
    airborne: bool,
    stable_since: Option<Duration>,
    stable_y: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct MotionEstimate {
    raw_velocity: Option<Vec3>,
    history_velocity: Option<Vec3>,
    acceleration: Option<Vec3>,
    resolved_velocity: Option<Vec3>,
    confidence: f32,
    raw_velocity_rejected: bool,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    player_index: usize,
    key: PlayerKey,
    part: UniversalAimPart,
    current_world: Vec3,
    current_screen: Vec2,
    anchor: Vec2,
    fov_metric: f32,
    visible: Option<bool>,
    score: TargetScoreDto,
}

#[derive(Clone, Copy, Debug)]
struct TargetLock {
    key: PlayerKey,
    part: UniversalAimPart,
    acquired_at: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Challenge {
    key: PlayerKey,
    part: UniversalAimPart,
    started_at: Duration,
}

#[derive(Clone, Copy, Debug, Default)]
struct Debounce {
    started_at: Option<Duration>,
    samples: u8,
    last_sequence: u64,
}

#[derive(Clone, Debug, Default)]
struct TargetState {
    target_lock: Option<TargetLock>,
    challenge: Option<Challenge>,
    outside_fov: Debounce,
    occluded: Debounce,
    reacquire_blocked: bool,
    challenger_margin: Option<f32>,
    lock_event: Option<CombatLockEvent>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerPhase {
    #[default]
    Idle,
    Armed,
    Dwelling,
    Ready,
    Fired,
    Cooldown,
}

#[derive(Clone, Copy, Debug, Default)]
struct TriggerRuntime {
    phase: UniversalTriggerPhase,
    key: Option<PlayerKey>,
    part: Option<UniversalAimPart>,
    settings_revision: u64,
    started_at: Duration,
    pressed_at: Duration,
    cooldown_until: Duration,
    delay_ms: u16,
    roll: u8,
    visibility: Option<bool>,
    shape_signature: u64,
}

#[derive(Default)]
pub(crate) struct TargetingEngine {
    histories: HashMap<PlayerKey, MotionHistory>,
    air_states: HashMap<PlayerKey, AirFallbackState>,
    aim_state: TargetState,
    silent_state: TargetState,
    trigger_state: TargetState,
    trigger_runtime: TriggerRuntime,
    trigger_acquisition: u64,
    last_process: Option<CombatProcessIdentity>,
    last_settings_revision: Option<u64>,
    last_activation_epoch: Option<u64>,
    dispatch_latency_ms: f32,
    motion_target: Option<(PlayerKey, UniversalAimPart)>,
}

mod channel;
mod combat_math;
mod evaluate;
mod fov;
mod motion_fit;
mod prediction;
mod shape;
mod state_update;
mod targeting;
pub(crate) use combat_math::has_precise_parts;
use combat_math::{
    add_vec3, dot_vec3, duration_abs_diff, duration_ms, finite_vec2, finite_vec3, normalize_vec3,
    recent_vertical_displacement, root_position, rotate_offset, scale_vec3, sub_vec3,
    valid_rotation, vec3_length,
};
pub(super) use combat_math::{critical_spring_step, smooth_scalar};
use fov::{FeatureEvaluation, PredictionTiming, TargetChannel, aim_part_rank, debounce_ready};
pub(crate) use fov::{combat_fov_radius_pixels, resolve_fov_anchor};
use motion_fit::*;
use prediction::*;
use shape::*;
use targeting::*;

#[cfg(test)]
#[path = "combat/combat_tests.rs"]
mod cases;
