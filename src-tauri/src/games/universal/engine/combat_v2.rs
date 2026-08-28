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

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatDropReason {
    #[default]
    Inactive,
    FocusLost,
    AuthenticationLost,
    InputBlocked,
    MenuOpen,
    InvalidProcess,
    InvalidViewport,
    ViewportStale,
    WorldStale,
    FrameSkew,
    VisibilityStale,
    MissingCapability,
    NoTarget,
    InvalidPrediction,
    ProjectileUnavailable,
    ProjectileNoSolution,
    TrajectoryUnverified,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResetReason {
    FocusChanged,
    ProcessChanged,
    SettingsChanged,
    ActivationReleased,
    CameraChanged,
    InputLost,
    Explicit,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct CombatProcessIdentity {
    pub(crate) pid: u32,
    pub(crate) generation: u64,
    pub(crate) image_identity: u64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CombatCapabilitiesDto {
    pub relative_mouse: bool,
    pub camera_read: bool,
    pub camera_write: bool,
    pub primitive_read: bool,
    pub primitive_write: bool,
    pub precise_parts: bool,
    pub visibility: bool,
    pub trajectory: bool,
}

pub(crate) type CombatCapabilities = CombatCapabilitiesDto;

impl CombatCapabilitiesDto {
    #[cfg(test)]
    pub(crate) fn all() -> Self {
        Self {
            relative_mouse: true,
            camera_read: true,
            camera_write: true,
            primitive_read: true,
            primitive_write: true,
            precise_parts: true,
            visibility: true,
            trajectory: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ActivationState {
    pub(crate) focused: bool,
    pub(crate) authenticated: bool,
    pub(crate) input_allowed: bool,
    pub(crate) menu_open: bool,
    pub(crate) aimbot_active: bool,
    pub(crate) trigger_active: bool,
    pub(crate) silent_active: bool,
    pub(crate) activation_epoch: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PhysicalButtonEvent {
    Down,
    Up,
}

#[derive(Clone, Debug)]
pub struct CombatFrame {
    pub(crate) frame_id: u64,
    pub(crate) timestamp_qpc: Duration,
    pub(crate) process: CombatProcessIdentity,
    pub(crate) settings_revision: u64,
    pub(crate) world_sequence: u64,
    pub(crate) world_timestamp_qpc: Duration,
    pub(crate) viewport_generation: u64,
    pub(crate) viewport_anchor_mode: ViewportAnchorMode,
    pub(crate) viewport_timestamp_qpc: Duration,
    pub(crate) visibility_generation: u64,
    pub(crate) visibility_timestamp_qpc: Duration,
    pub(crate) render_interval: Duration,
    pub(crate) control_interval: Duration,
    pub(crate) matrix: Mat4,
    pub(crate) bounds: WindowBounds,
    pub(crate) anchor: Vec2,
    pub(crate) crosshair_anchor: Vec2,
    pub(crate) cursor_anchor: Option<Vec2>,
    pub(crate) camera_position: Vec3,
    pub(crate) camera_forward: Vec3,
    pub(crate) camera_address: usize,
    pub(crate) camera_rotation: Mat3,
    pub(crate) local_position: Vec3,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) ping_timestamp_qpc: Option<Duration>,
    pub(crate) physical_mouse_down: bool,
    pub(crate) physical_events: Arc<[PhysicalButtonEvent]>,
    pub(crate) capabilities: CombatCapabilities,
    pub(crate) players: Arc<[PlayerData]>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TargetScoreDto {
    pub total: f32,
    pub fov: f32,
    pub distance: f32,
    pub health: f32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TargetingTelemetryDto {
    pub frame_id: u64,
    pub target_player_address: Option<usize>,
    pub target_generation: Option<u64>,
    pub target_part: Option<UniversalAimPart>,
    pub current_world_point: Option<Vec3>,
    pub predicted_world_point: Option<Vec3>,
    pub current_screen_point: Option<Vec2>,
    pub predicted_screen_point: Option<Vec2>,
    pub trajectory_screen_points: Vec<Vec2>,
    pub selected_shape_min: Option<Vec2>,
    pub selected_shape_max: Option<Vec2>,
    pub selected_shape_points: Vec<Vec2>,
    pub score: Option<TargetScoreDto>,
    pub fov_metric: Option<f32>,
    pub fov_unit: Option<UniversalFovUnit>,
    pub fov_anchor: Option<UniversalFovAnchor>,
    pub anchor_point: Option<Vec2>,
    pub channel: Option<CombatTargetChannel>,
    pub capture_age_ms: Option<f32>,
    pub dispatch_ms: Option<f32>,
    pub network_ms: Option<f32>,
    pub effective_lead_ms: Option<f32>,
    pub raw_velocity: Option<Vec3>,
    pub history_velocity: Option<Vec3>,
    pub acceleration: Option<Vec3>,
    pub motion_confidence: Option<f32>,
    pub raw_velocity_rejected: bool,
    pub lock_age_ms: Option<f32>,
    pub challenger_margin: Option<f32>,
    pub challenger_dwell_ms: Option<f32>,
    pub lock_event: Option<CombatLockEvent>,
    pub visibility: Option<bool>,
    pub requested_output: Option<UniversalCombatOutputMode>,
    pub dispatched_output: Option<UniversalCombatOutputMode>,
    pub dispatch_owner: Option<CombatInputOwner>,
    pub dispatch_applied: bool,
    pub dispatch_error: Option<String>,
    pub approximate_shape: bool,
    pub trigger_phase: Option<UniversalTriggerPhase>,
    pub drop_reason: Option<CombatDropReason>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AimDecision {
    pub(crate) key: PlayerKey,
    pub(crate) part: UniversalAimPart,
    pub(crate) current_world_point: Vec3,
    pub(crate) world_point: Vec3,
    pub(crate) screen_point: Vec2,
    pub(crate) output: UniversalCombatOutputMode,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatInputOwner {
    EmergencyRestore,
    PhysicalReplay,
    Silent,
    Trigger,
    Camera,
    RelativeMouse,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatLockEvent {
    Acquired,
    Switched,
    BreakInvalid,
    BreakFov,
    BreakOcclusion,
    ReacquireBlocked,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatTargetChannel {
    Aimbot,
    Trigger,
    Silent,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TriggerAction {
    Press,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TriggerDecision {
    pub(crate) action: TriggerAction,
    pub(crate) key: PlayerKey,
    pub(crate) part: UniversalAimPart,
    pub(crate) character_generation: u64,
    pub(crate) settings_revision: u64,
    pub(crate) world_point: Vec3,
    pub(crate) roll: u8,
    pub(crate) approximate_shape: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SilentDecision {
    pub(crate) key: PlayerKey,
    pub(crate) part: UniversalAimPart,
    pub(crate) character_address: usize,
    pub(crate) part_address: usize,
    pub(crate) settings_revision: u64,
    pub(crate) world_point: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatDecision {
    pub(crate) aim: Option<AimDecision>,
    pub(crate) trigger: Option<TriggerDecision>,
    pub(crate) silent: Option<SilentDecision>,
    pub(crate) owner: Option<CombatInputOwner>,
    pub(crate) drop_reason: Option<CombatDropReason>,
    pub(crate) telemetry: TargetingTelemetryDto,
}

impl CombatDecision {
    #[cfg(test)]
    pub(crate) fn target_key(&self) -> Option<PlayerKey> {
        self.aim.map(|aim| aim.key)
    }

    fn dropped(frame_id: u64, reason: CombatDropReason) -> Self {
        Self {
            aim: None,
            trigger: None,
            silent: None,
            owner: None,
            drop_reason: Some(reason),
            telemetry: TargetingTelemetryDto {
                frame_id,
                drop_reason: Some(reason),
                ..Default::default()
            },
        }
    }
}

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

impl TargetingEngine {
    pub(crate) fn evaluate(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        activation: ActivationState,
    ) -> CombatDecision {
        if let Some(reason) = validate_frame(frame, settings, activation) {
            match reason {
                CombatDropReason::Inactive => self.reset(ResetReason::ActivationReleased),
                CombatDropReason::FocusLost
                | CombatDropReason::AuthenticationLost
                | CombatDropReason::InputBlocked
                | CombatDropReason::MenuOpen
                | CombatDropReason::InvalidProcess
                | CombatDropReason::InvalidViewport
                | CombatDropReason::ViewportStale
                | CombatDropReason::WorldStale
                | CombatDropReason::FrameSkew
                | CombatDropReason::VisibilityStale
                | CombatDropReason::MissingCapability => self.reset(ResetReason::InputLost),
                _ => {}
            }
            return CombatDecision::dropped(frame.frame_id, reason);
        }
        self.sync_generation(frame, activation);
        self.update_histories(frame, &settings.aimbot.targeting.motion);
        self.update_air_states(frame);
        let mut first_error = None;
        let aim_evaluation =
            if activation.aimbot_active && output_capability(frame, settings.aimbot.output.mode) {
                match self.evaluate_channel(
                    TargetChannel::Aim,
                    frame,
                    &settings.aimbot.targeting,
                    activation.activation_epoch,
                ) {
                    Ok(value) => value,
                    Err(reason) => {
                        first_error = Some(reason);
                        None
                    }
                }
            } else {
                self.aim_state = TargetState::default();
                None
            };
        let silent_evaluation = if activation.silent_active
            && frame.capabilities.primitive_read
            && frame.capabilities.primitive_write
            && frame.capabilities.camera_read
        {
            match self.evaluate_channel(
                TargetChannel::Silent,
                frame,
                &settings.silent.targeting,
                activation.activation_epoch,
            ) {
                Ok(value) => value,
                Err(reason) => {
                    first_error.get_or_insert(reason);
                    None
                }
            }
        } else {
            self.silent_state = TargetState::default();
            None
        };
        let mut trigger_targeting = settings.trigger.targeting.clone();
        if settings.trigger.hit_test == UniversalTriggerHitTest::ClosestPart {
            trigger_targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
        }
        let trigger_precision_ready = settings.trigger.precision
            == UniversalTriggerPrecision::AllowApproximate
            || frame.capabilities.precise_parts;
        let trigger_evaluation = if activation.trigger_active
            && frame.capabilities.relative_mouse
            && trigger_precision_ready
        {
            match self.evaluate_channel(
                TargetChannel::Trigger,
                frame,
                &trigger_targeting,
                activation.activation_epoch,
            ) {
                Ok(value) => value,
                Err(reason) => {
                    first_error.get_or_insert(reason);
                    None
                }
            }
        } else {
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
            None
        };
        if activation.trigger_active
            && trigger_evaluation.is_none()
            && !matches!(
                self.trigger_runtime.phase,
                UniversalTriggerPhase::Fired | UniversalTriggerPhase::Cooldown
            )
        {
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Armed,
                ..Default::default()
            };
        }

        let aim = aim_evaluation.map(|evaluation| AimDecision {
            key: evaluation.candidate.key,
            part: evaluation.candidate.part,
            current_world_point: evaluation.candidate.current_world,
            world_point: evaluation.predicted_world,
            screen_point: evaluation.predicted_screen,
            output: settings.aimbot.output.mode,
        });
        let silent = silent_evaluation.and_then(|evaluation| {
            build_silent_decision(frame, evaluation, frame.settings_revision)
        });
        let trigger = self
            .pending_trigger_release(frame, &settings.trigger)
            .or_else(|| {
                trigger_evaluation.and_then(|evaluation| {
                    self.update_trigger(
                        frame,
                        settings,
                        evaluation,
                        activation.silent_active && !frame.physical_events.is_empty(),
                    )
                })
            });
        let owner = if silent.is_some() && !frame.physical_events.is_empty() {
            Some(CombatInputOwner::Silent)
        } else if trigger.is_some() {
            Some(CombatInputOwner::Trigger)
        } else {
            aim.map(|intent| match intent.output {
                UniversalCombatOutputMode::MouseRelative => CombatInputOwner::RelativeMouse,
                UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
                    CombatInputOwner::Camera
                }
            })
        };
        let (selected_telemetry, selected_channel) = match owner {
            Some(CombatInputOwner::Silent) => {
                (silent_evaluation, Some(CombatTargetChannel::Silent))
            }
            Some(CombatInputOwner::Trigger) => {
                (trigger_evaluation, Some(CombatTargetChannel::Trigger))
            }
            _ if aim_evaluation.is_some() => (aim_evaluation, Some(CombatTargetChannel::Aimbot)),
            _ if silent_evaluation.is_some() => {
                (silent_evaluation, Some(CombatTargetChannel::Silent))
            }
            _ => (trigger_evaluation, Some(CombatTargetChannel::Trigger)),
        };
        if owner.is_none() && selected_telemetry.is_none() {
            return CombatDecision::dropped(
                frame.frame_id,
                first_error.unwrap_or(CombatDropReason::NoTarget),
            );
        }
        self.motion_target = selected_telemetry
            .map(|evaluation| (evaluation.candidate.key, evaluation.candidate.part));
        let mut telemetry = selected_telemetry
            .map(|evaluation| {
                evaluation.telemetry(
                    frame,
                    owner.and_then(|owner| {
                        matches!(
                            owner,
                            CombatInputOwner::Camera | CombatInputOwner::RelativeMouse
                        )
                        .then_some(settings.aimbot.output.mode)
                    }),
                )
            })
            .unwrap_or_else(|| TargetingTelemetryDto {
                frame_id: frame.frame_id,
                ..Default::default()
            });
        telemetry.approximate_shape |= trigger.is_some_and(|value| value.approximate_shape);
        telemetry.channel = selected_channel;
        telemetry.trigger_phase = activation
            .trigger_active
            .then_some(self.trigger_runtime.phase);
        CombatDecision {
            aim,
            trigger,
            silent,
            owner,
            drop_reason: None,
            telemetry,
        }
    }

    fn evaluate_channel(
        &mut self,
        channel: TargetChannel,
        frame: &CombatFrame,
        targeting: &UniversalTargetingSettings,
        activation_epoch: u64,
    ) -> Result<Option<FeatureEvaluation>, CombatDropReason> {
        let closest_shape_point = matches!(channel, TargetChannel::Trigger);
        let selected = {
            let state = match channel {
                TargetChannel::Aim => &mut self.aim_state,
                TargetChannel::Silent => &mut self.silent_state,
                TargetChannel::Trigger => &mut self.trigger_state,
            };
            state.lock_event = None;
            if targeting.sticky {
                Self::select_sticky(
                    state,
                    frame,
                    targeting,
                    activation_epoch,
                    &self.air_states,
                    closest_shape_point,
                )
            } else {
                *state = TargetState::default();
                best_candidate(
                    frame,
                    targeting,
                    activation_epoch,
                    true,
                    true,
                    &self.air_states,
                    closest_shape_point,
                )
            }
        };
        let Some(candidate) = selected else {
            return Ok(None);
        };
        let player = &frame.players[candidate.player_index];
        let estimate = self.motion_estimate(player, frame, &targeting.motion);
        let (predicted_world, timing, trajectory_screen) = predict_target(
            candidate.current_world,
            estimate,
            frame,
            targeting,
            self.dispatch_latency_ms,
        )?;
        let predicted_screen = world_to_screen(
            predicted_world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        )
        .ok_or(CombatDropReason::InvalidPrediction)?;
        let state = match channel {
            TargetChannel::Aim => &self.aim_state,
            TargetChannel::Silent => &self.silent_state,
            TargetChannel::Trigger => &self.trigger_state,
        };
        let lock_age_ms = state
            .target_lock
            .filter(|locked| locked.key == candidate.key)
            .map(|locked| duration_ms(frame.timestamp_qpc.saturating_sub(locked.acquired_at)));
        Ok(Some(FeatureEvaluation {
            candidate,
            predicted_world,
            predicted_screen,
            estimate,
            timing,
            trajectory_screen,
            lock_age_ms,
            challenger_margin: state.challenger_margin,
            challenger_dwell_ms: state.challenge.map(|challenge| {
                duration_ms(frame.timestamp_qpc.saturating_sub(challenge.started_at))
            }),
            lock_event: state.lock_event,
            fov_unit: targeting.fov.unit,
            fov_anchor: targeting.fov.anchor,
        }))
    }

    fn update_trigger(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        evaluation: FeatureEvaluation,
        silent_active: bool,
    ) -> Option<TriggerDecision> {
        let trigger = &settings.trigger;
        let player = &frame.players[evaluation.candidate.player_index];
        let Some(shape) = predicted_shape_test(
            player,
            evaluation.candidate.part,
            evaluation.predicted_world,
            frame,
            trigger.hit_test,
            trigger.precision,
            evaluation.candidate.anchor,
            trigger.world_scale,
            trigger.screen_padding_px,
        ) else {
            if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            return self.pending_trigger_release(frame, trigger);
        };
        if !shape.contains {
            if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            return self.pending_trigger_release(frame, trigger);
        }
        if self.trigger_runtime.phase == UniversalTriggerPhase::Cooldown {
            if frame.timestamp_qpc < self.trigger_runtime.cooldown_until {
                return None;
            }
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Armed,
                ..Default::default()
            };
        }
        if self.trigger_runtime.phase == UniversalTriggerPhase::Fired {
            return self.pending_trigger_release(frame, trigger);
        }
        let same_target = self.trigger_runtime.key == Some(evaluation.candidate.key)
            && self.trigger_runtime.part == Some(evaluation.candidate.part)
            && self.trigger_runtime.settings_revision == frame.settings_revision
            && self.trigger_runtime.visibility == evaluation.candidate.visible
            && self.trigger_runtime.shape_signature == shape.signature;
        if !same_target
            || matches!(
                self.trigger_runtime.phase,
                UniversalTriggerPhase::Idle | UniversalTriggerPhase::Armed
            )
        {
            self.trigger_acquisition = self.trigger_acquisition.wrapping_add(1).max(1);
            let delay_ms = trigger_delay_ms(
                trigger,
                evaluation.candidate.key,
                frame.settings_revision,
                self.trigger_acquisition,
            );
            self.trigger_runtime = TriggerRuntime {
                phase: UniversalTriggerPhase::Dwelling,
                key: Some(evaluation.candidate.key),
                part: Some(evaluation.candidate.part),
                settings_revision: frame.settings_revision,
                started_at: frame.timestamp_qpc,
                delay_ms,
                visibility: evaluation.candidate.visible,
                shape_signature: shape.signature,
                roll: deterministic_roll(
                    evaluation.candidate.key,
                    frame.settings_revision ^ self.trigger_acquisition.rotate_left(23),
                    0xA7_0C,
                ),
                ..Default::default()
            };
        }
        if frame
            .timestamp_qpc
            .saturating_sub(self.trigger_runtime.started_at)
            < Duration::from_millis(self.trigger_runtime.delay_ms.into())
            || frame.physical_mouse_down
            || silent_active
        {
            return None;
        }
        if self.trigger_runtime.roll > trigger.fire_chance {
            self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
            self.trigger_runtime.cooldown_until =
                frame.timestamp_qpc + Duration::from_millis(trigger.cooldown_ms.into());
            return None;
        }
        self.trigger_runtime.phase = UniversalTriggerPhase::Ready;
        self.trigger_runtime.pressed_at = frame.timestamp_qpc;
        Some(TriggerDecision {
            action: TriggerAction::Press,
            key: evaluation.candidate.key,
            part: evaluation.candidate.part,
            character_generation: evaluation.candidate.key.generation,
            settings_revision: frame.settings_revision,
            world_point: evaluation.predicted_world,
            roll: self.trigger_runtime.roll,
            approximate_shape: shape.approximate,
        })
    }

    fn pending_trigger_release(
        &mut self,
        frame: &CombatFrame,
        settings: &crate::settings::UniversalTriggerSettings,
    ) -> Option<TriggerDecision> {
        if self.trigger_runtime.phase != UniversalTriggerPhase::Fired
            || frame
                .timestamp_qpc
                .saturating_sub(self.trigger_runtime.pressed_at)
                < Duration::from_millis(settings.release_ms.into())
        {
            return None;
        }
        let key = self.trigger_runtime.key?;
        let part = self.trigger_runtime.part?;
        self.trigger_runtime.cooldown_until =
            frame.timestamp_qpc + Duration::from_millis(settings.cooldown_ms.into());
        Some(TriggerDecision {
            action: TriggerAction::Release,
            key,
            part,
            character_generation: key.generation,
            settings_revision: self.trigger_runtime.settings_revision,
            world_point: Vec3::default(),
            roll: self.trigger_runtime.roll,
            approximate_shape: false,
        })
    }

    pub(crate) fn reset(&mut self, _reason: ResetReason) {
        self.histories.clear();
        self.air_states.clear();
        self.aim_state = TargetState::default();
        self.silent_state = TargetState::default();
        self.trigger_state = TargetState::default();
        self.trigger_runtime = TriggerRuntime::default();
        self.trigger_acquisition = 0;
        self.last_process = None;
        self.last_settings_revision = None;
        self.last_activation_epoch = None;
        self.dispatch_latency_ms = 0.0;
        self.motion_target = None;
    }

    pub(crate) fn locked_target(&self) -> Option<(PlayerKey, UniversalAimPart)> {
        self.motion_target
    }

    pub(crate) fn trigger_phase(&self) -> UniversalTriggerPhase {
        self.trigger_runtime.phase
    }

    pub(crate) fn record_dispatch(
        &mut self,
        decision: &CombatDecision,
        dispatched_owner: Option<CombatInputOwner>,
        applied: bool,
        dispatch_ms: f32,
    ) {
        if dispatch_ms.is_finite() && dispatch_ms >= 0.0 {
            let sample = dispatch_ms.min(50.0);
            self.dispatch_latency_ms = if self.dispatch_latency_ms <= f32::EPSILON {
                sample
            } else {
                self.dispatch_latency_ms * 0.8 + sample * 0.2
            };
        }
        let Some(trigger) = decision.trigger.filter(|_| {
            decision.owner == Some(CombatInputOwner::Trigger)
                && dispatched_owner == Some(CombatInputOwner::Trigger)
        }) else {
            return;
        };
        match (trigger.action, applied) {
            (TriggerAction::Press, true) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
            }
            (TriggerAction::Press, false) => {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            (TriggerAction::Release, true) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
            }
            (TriggerAction::Release, false) => {
                self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
            }
        }
    }

    fn sync_generation(&mut self, frame: &CombatFrame, activation: ActivationState) {
        if self
            .last_process
            .is_some_and(|value| value != frame.process)
        {
            self.reset(ResetReason::ProcessChanged);
        } else if self
            .last_settings_revision
            .is_some_and(|value| value != frame.settings_revision)
        {
            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
        }
        if self
            .last_activation_epoch
            .is_some_and(|value| value != activation.activation_epoch)
        {
            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
        }
        self.last_process = Some(frame.process);
        self.last_settings_revision = Some(frame.settings_revision);
        self.last_activation_epoch = Some(activation.activation_epoch);
    }

    fn select_sticky(
        state: &mut TargetState,
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        air_states: &HashMap<PlayerKey, AirFallbackState>,
        closest_shape_point: bool,
    ) -> Option<Candidate> {
        let current = state.target_lock.and_then(|locked| {
            candidate_for_key(
                frame,
                settings,
                activation_epoch,
                locked.key,
                Some(locked.part),
                false,
                false,
                air_states,
                closest_shape_point,
            )
        });
        let Some(current) = current else {
            let invalidated = state.target_lock.take().is_some();
            if invalidated {
                state.lock_event = Some(CombatLockEvent::BreakInvalid);
                state.challenge = None;
                state.outside_fov = Debounce::default();
                state.occluded = Debounce::default();
                if settings.dont_reacquire {
                    state.reacquire_blocked = true;
                }
            }
            if state.reacquire_blocked {
                state.lock_event = Some(CombatLockEvent::ReacquireBlocked);
                return None;
            }
            let selected = best_candidate(
                frame,
                settings,
                activation_epoch,
                true,
                true,
                air_states,
                closest_shape_point,
            )?;
            Self::set_lock(
                state,
                selected,
                frame.timestamp_qpc,
                if invalidated {
                    CombatLockEvent::Switched
                } else {
                    CombatLockEvent::Acquired
                },
            );
            return Some(selected);
        };

        if settings.wallcheck && current.visible != Some(true) {
            if debounce_ready(
                &mut state.occluded,
                frame.timestamp_qpc,
                frame.visibility_generation,
                Duration::from_millis(settings.occlusion_break_ms.into()),
                2,
            ) {
                Self::break_lock(state, settings, CombatLockEvent::BreakOcclusion);
                return None;
            }
            return None;
        }
        state.occluded = Debounce::default();

        let break_radius = settings.fov.radius * settings.fov.break_scale;
        if settings.fov.gate_enabled && current.fov_metric > break_radius {
            if debounce_ready(
                &mut state.outside_fov,
                frame.timestamp_qpc,
                frame.world_sequence,
                Duration::from_millis(settings.break_dwell_ms.into()),
                u8::MAX,
            ) {
                Self::break_lock(state, settings, CombatLockEvent::BreakFov);
                return None;
            }
        } else {
            state.outside_fov = Debounce::default();
        }

        let Some(best) = best_candidate(
            frame,
            settings,
            activation_epoch,
            true,
            true,
            air_states,
            closest_shape_point,
        ) else {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        };
        if best.key == current.key && best.part == current.part {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        }
        let required = current.score.total * (1.0 - settings.switch_margin);
        if best.score.total > required {
            state.challenge = None;
            state.challenger_margin = None;
            return Some(current);
        }
        state.challenger_margin = Some(
            ((current.score.total - best.score.total) / current.score.total.abs().max(0.0001))
                .max(0.0),
        );

        let challenge = state.challenge.get_or_insert(Challenge {
            key: best.key,
            part: best.part,
            started_at: frame.timestamp_qpc,
        });
        if challenge.key != best.key || challenge.part != best.part {
            *challenge = Challenge {
                key: best.key,
                part: best.part,
                started_at: frame.timestamp_qpc,
            };
            return Some(current);
        }
        let dwell = frame.timestamp_qpc.saturating_sub(challenge.started_at);
        if dwell < Duration::from_millis(settings.switch_dwell_ms.into()) {
            return Some(current);
        }
        Self::set_lock(state, best, frame.timestamp_qpc, CombatLockEvent::Switched);
        Some(best)
    }

    fn set_lock(
        state: &mut TargetState,
        selected: Candidate,
        now: Duration,
        event: CombatLockEvent,
    ) {
        state.target_lock = Some(TargetLock {
            key: selected.key,
            part: selected.part,
            acquired_at: now,
        });
        state.challenge = None;
        state.challenger_margin = None;
        state.lock_event = Some(event);
        state.outside_fov = Debounce::default();
        state.occluded = Debounce::default();
    }

    fn break_lock(
        state: &mut TargetState,
        settings: &UniversalTargetingSettings,
        event: CombatLockEvent,
    ) {
        state.target_lock = None;
        state.challenge = None;
        state.challenger_margin = None;
        state.lock_event = Some(event);
        state.outside_fov = Debounce::default();
        state.occluded = Debounce::default();
        if settings.dont_reacquire {
            state.reacquire_blocked = true;
        }
    }

    fn update_histories(&mut self, frame: &CombatFrame, settings: &UniversalMotionSettings) {
        let active = frame
            .players
            .iter()
            .map(|player| player.key)
            .collect::<Vec<_>>();
        self.histories.retain(|key, _| active.contains(key));
        for player in frame.players.iter() {
            let Some(position) = root_position(player).filter(|value| finite_vec3(*value)) else {
                continue;
            };
            let history = self.histories.entry(player.key).or_default();
            if history
                .samples
                .back()
                .is_some_and(|sample| sample.sequence == player.sequence)
            {
                continue;
            }
            if let Some(previous) = history.samples.back().copied() {
                let elapsed = frame
                    .world_timestamp_qpc
                    .saturating_sub(previous.timestamp)
                    .as_secs_f32();
                let distance = position.distance(previous.position);
                let speed = if elapsed > f32::EPSILON {
                    distance / elapsed
                } else {
                    f32::INFINITY
                };
                if distance > settings.teleport_distance_studs
                    || speed > settings.teleport_speed_studs_per_second
                {
                    history.samples.clear();
                }
            }
            history.samples.push_back(MotionSample {
                sequence: player.sequence,
                timestamp: frame.world_timestamp_qpc,
                position,
            });
            while history.samples.len() > settings.history_samples as usize {
                history.samples.pop_front();
            }
            let cutoff = frame
                .world_timestamp_qpc
                .saturating_sub(Duration::from_millis(settings.history_window_ms.into()));
            while history
                .samples
                .front()
                .is_some_and(|sample| sample.timestamp < cutoff)
            {
                history.samples.pop_front();
            }
        }
    }

    fn update_air_states(&mut self, frame: &CombatFrame) {
        self.air_states
            .retain(|key, _| frame.players.iter().any(|player| player.key == *key));
        for player in frame.players.iter() {
            let state = self.air_states.entry(player.key).or_default();
            if let Some(grounded) = player.grounded {
                state.airborne = !grounded;
                state.stable_since = None;
                continue;
            }
            let Some(position) = root_position(player).filter(|value| finite_vec3(*value)) else {
                *state = AirFallbackState::default();
                continue;
            };
            let velocity_y = player
                .root_velocity
                .filter(|value| finite_vec3(*value))
                .map(|value| value.y);
            let displacement = self
                .histories
                .get(&player.key)
                .map(recent_vertical_displacement)
                .unwrap_or_default();
            if !state.airborne {
                state.airborne =
                    velocity_y.is_some_and(|value| value.abs() > 6.0) || displacement > 0.15;
                if state.airborne {
                    state.stable_since = None;
                }
                continue;
            }
            let exit_velocity = velocity_y.is_none_or(|value| value.abs() < 2.0);
            if !exit_velocity {
                state.stable_since = None;
                continue;
            }
            let Some(stable_since) = state.stable_since else {
                state.stable_since = Some(frame.world_timestamp_qpc);
                state.stable_y = position.y;
                continue;
            };
            if (position.y - state.stable_y).abs() >= 0.15 {
                state.stable_since = Some(frame.world_timestamp_qpc);
                state.stable_y = position.y;
                continue;
            }
            if frame.world_timestamp_qpc.saturating_sub(stable_since) >= Duration::from_millis(100)
            {
                state.airborne = false;
                state.stable_since = None;
            }
        }
    }

    fn motion_estimate(
        &self,
        player: &PlayerData,
        frame: &CombatFrame,
        settings: &UniversalMotionSettings,
    ) -> MotionEstimate {
        let raw = player.root_velocity.filter(|value| finite_vec3(*value));
        if settings.source == UniversalMotionSource::ReportedVelocity {
            return MotionEstimate {
                raw_velocity: raw,
                resolved_velocity: raw,
                confidence: raw.map(|_| 1.0).unwrap_or_default(),
                ..Default::default()
            };
        }
        let fitted = self
            .histories
            .get(&player.key)
            .map(|history| fit_motion(history, frame, settings))
            .unwrap_or_default();
        if settings.source == UniversalMotionSource::History {
            return MotionEstimate {
                raw_velocity: raw,
                resolved_velocity: (fitted.valid
                    && fitted.confidence >= settings.history_confidence)
                    .then_some(fitted.velocity)
                    .filter(|value| finite_vec3(*value)),
                history_velocity: (fitted.valid && finite_vec3(fitted.velocity))
                    .then_some(fitted.velocity),
                acceleration: (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
                    .then_some(fitted.acceleration),
                confidence: fitted.confidence,
                ..Default::default()
            };
        }

        let history_velocity =
            (fitted.valid && finite_vec3(fitted.velocity)).then_some(fitted.velocity);
        let acceleration = (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
            .then_some(fitted.acceleration);
        let discrepancy = raw.zip(history_velocity).map(|(reported, history)| {
            let difference = reported.distance(history);
            let maximum_speed = vec3_length(reported).max(vec3_length(history));
            difference > 6.0_f32.max(0.35 * maximum_speed)
        });
        let history_ready = fitted.confidence >= settings.history_confidence;
        let mut raw_velocity_rejected = false;
        let resolved = if history_ready {
            if discrepancy == Some(true) {
                raw_velocity_rejected = true;
            }
            history_velocity
        } else if fitted.confidence >= settings.raw_fallback_confidence {
            raw
        } else {
            None
        };
        MotionEstimate {
            raw_velocity: raw,
            history_velocity,
            acceleration,
            resolved_velocity: resolved,
            confidence: fitted.confidence,
            raw_velocity_rejected,
        }
    }
}

fn validate_frame(
    frame: &CombatFrame,
    settings: &UniversalCombatSettingsV2,
    activation: ActivationState,
) -> Option<CombatDropReason> {
    if !activation.focused {
        return Some(CombatDropReason::FocusLost);
    }
    if !activation.authenticated {
        return Some(CombatDropReason::AuthenticationLost);
    }
    if !activation.input_allowed {
        return Some(CombatDropReason::InputBlocked);
    }
    if activation.menu_open {
        return Some(CombatDropReason::MenuOpen);
    }
    if !activation.aimbot_active && !activation.trigger_active && !activation.silent_active {
        return Some(CombatDropReason::Inactive);
    }
    if frame.process.pid == 0 || frame.process.generation == 0 || frame.process.image_identity == 0
    {
        return Some(CombatDropReason::InvalidProcess);
    }
    if frame.viewport_generation == 0
        || frame.bounds.width == 0
        || frame.bounds.height == 0
        || !frame.matrix.data.iter().all(|value| value.is_finite())
        || !finite_vec2(frame.anchor)
        || !finite_vec2(frame.crosshair_anchor)
        || frame.cursor_anchor.is_some_and(|value| !finite_vec2(value))
        || !finite_vec3(frame.camera_position)
        || !finite_vec3(frame.camera_forward)
        || !frame
            .camera_rotation
            .data
            .iter()
            .all(|value| value.is_finite())
    {
        return Some(CombatDropReason::InvalidViewport);
    }
    let viewport_limit = frame
        .render_interval
        .saturating_mul(2)
        .max(Duration::from_millis(8))
        .min(Duration::from_millis(50));
    if frame
        .timestamp_qpc
        .saturating_sub(frame.viewport_timestamp_qpc)
        > viewport_limit
    {
        return Some(CombatDropReason::ViewportStale);
    }
    let world_limit = frame
        .control_interval
        .saturating_mul(2)
        .max(Duration::from_millis(20))
        .min(Duration::from_millis(50));
    if frame
        .timestamp_qpc
        .saturating_sub(frame.world_timestamp_qpc)
        > world_limit
    {
        return Some(CombatDropReason::WorldStale);
    }
    if duration_abs_diff(frame.world_timestamp_qpc, frame.viewport_timestamp_qpc)
        > Duration::from_millis(16)
    {
        return Some(CombatDropReason::FrameSkew);
    }
    let visibility_required = (activation.aimbot_active && settings.aimbot.targeting.wallcheck)
        || (activation.trigger_active && settings.trigger.targeting.wallcheck)
        || (activation.silent_active && settings.silent.targeting.wallcheck);
    if visibility_required
        && (!frame.capabilities.visibility
            || frame.visibility_generation == 0
            || frame
                .timestamp_qpc
                .saturating_sub(frame.visibility_timestamp_qpc)
                > Duration::from_millis(50))
    {
        return Some(CombatDropReason::VisibilityStale);
    }
    let aim_available =
        activation.aimbot_active && output_capability(frame, settings.aimbot.output.mode);
    let trigger_available = activation.trigger_active
        && frame.capabilities.relative_mouse
        && (settings.trigger.precision == UniversalTriggerPrecision::AllowApproximate
            || frame.capabilities.precise_parts);
    let silent_available = activation.silent_active
        && frame.capabilities.camera_read
        && frame.capabilities.primitive_read
        && frame.capabilities.primitive_write;
    (!(aim_available || trigger_available || silent_available))
        .then_some(CombatDropReason::MissingCapability)
}

fn best_candidate(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    frame
        .players
        .iter()
        .enumerate()
        .filter_map(|(index, player)| {
            build_candidate(
                frame,
                settings,
                activation_epoch,
                index,
                player,
                None,
                enforce_fov,
                enforce_visibility,
                air_states,
                closest_shape_point,
            )
        })
        .min_by(compare_candidates)
}

#[allow(clippy::too_many_arguments)]
fn candidate_for_key(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    key: PlayerKey,
    locked_part: Option<UniversalAimPart>,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    frame
        .players
        .iter()
        .enumerate()
        .find(|(_, player)| player.key == key)
        .and_then(|(index, player)| {
            build_candidate(
                frame,
                settings,
                activation_epoch,
                index,
                player,
                locked_part,
                enforce_fov,
                enforce_visibility,
                air_states,
                closest_shape_point,
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn build_candidate(
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    player_index: usize,
    player: &PlayerData,
    locked_part: Option<UniversalAimPart>,
    enforce_fov: bool,
    enforce_visibility: bool,
    air_states: &HashMap<PlayerKey, AirFallbackState>,
    closest_shape_point: bool,
) -> Option<Candidate> {
    if player.address == 0
        || player.character_address == 0
        || player.key.player_address == 0
        || player.key.generation == 0
        || !player.health.is_finite()
        || !player.max_health.is_finite()
        || player.health <= 0.0
        || (settings.team_check && player.teammate)
        || (!settings.render_bots && player.bot)
        || (settings.forcefield_check && player.forcefield)
    {
        return None;
    }
    let root = root_position(player).filter(|value| finite_vec3(*value))?;
    let world_distance = root.distance(frame.local_position);
    if !world_distance.is_finite() || world_distance > settings.range {
        return None;
    }
    let airborne = air_states
        .get(&player.key)
        .is_some_and(|state| state.airborne);
    let anchor = resolve_fov_anchor(frame, settings.fov.anchor);
    let mut selected = select_current_part(
        player,
        frame,
        settings,
        activation_epoch,
        locked_part,
        airborne,
        anchor,
    )?;
    if closest_shape_point && settings.fov.unit == UniversalFovUnit::Pixels {
        let (name, _) = logical_part_entry(player, selected.part)?;
        selected.screen = projected_shape_point(player, &name, selected.world, frame, anchor)
            .unwrap_or(selected.screen);
    }
    let direction = sub_vec3(selected.world, frame.camera_position);
    if dot_vec3(frame.camera_forward, direction) <= 0.0 {
        return None;
    }
    if enforce_visibility && settings.wallcheck && selected.visible != Some(true) {
        return None;
    }
    let fov_metric = fov_metric(
        frame,
        selected.world,
        selected.screen,
        settings.fov.unit,
        anchor,
    )?;
    if enforce_fov && settings.fov.gate_enabled && fov_metric > settings.fov.radius {
        return None;
    }
    let health_ratio = if player.max_health > f32::EPSILON {
        (player.health / player.max_health).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let fov_normalized = if settings.fov.radius > f32::EPSILON {
        (fov_metric / settings.fov.radius).max(0.0)
    } else {
        f32::MAX
    };
    let distance_normalized = if settings.range > f32::EPSILON {
        (world_distance / settings.range).max(0.0)
    } else {
        f32::MAX
    };
    let score = match settings.priority {
        UniversalTargetPriority::ClosestToCrosshair => TargetScoreDto {
            total: fov_metric,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::ClosestDistance => TargetScoreDto {
            total: world_distance,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::LowestHealth => TargetScoreDto {
            total: health_ratio,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
        UniversalTargetPriority::Composite => TargetScoreDto {
            total: settings.weights.fov * fov_normalized
                + settings.weights.distance * distance_normalized
                + settings.weights.health * health_ratio,
            fov: fov_normalized,
            distance: distance_normalized,
            health: health_ratio,
        },
    };
    score.total.is_finite().then_some(Candidate {
        player_index,
        key: player.key,
        part: selected.part,
        current_world: selected.world,
        current_screen: selected.screen,
        anchor,
        fov_metric,
        visible: selected.visible,
        score,
    })
}

fn compare_candidates(left: &Candidate, right: &Candidate) -> std::cmp::Ordering {
    left.score
        .total
        .total_cmp(&right.score.total)
        .then_with(|| left.key.player_address.cmp(&right.key.player_address))
        .then_with(|| left.key.generation.cmp(&right.key.generation))
        .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
}

fn output_capability(frame: &CombatFrame, mode: UniversalCombatOutputMode) -> bool {
    match mode {
        UniversalCombatOutputMode::MouseRelative => frame.capabilities.relative_mouse,
        UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
            frame.capabilities.camera_read && frame.capabilities.camera_write
        }
    }
}

fn build_silent_decision(
    frame: &CombatFrame,
    evaluation: FeatureEvaluation,
    settings_revision: u64,
) -> Option<SilentDecision> {
    let player = &frame.players[evaluation.candidate.player_index];
    let (_, _, part_address) = fixed_part_entry(player, evaluation.candidate.part)?;
    (player.character_address != 0 && part_address != 0).then_some(SilentDecision {
        key: evaluation.candidate.key,
        part: evaluation.candidate.part,
        character_address: player.character_address,
        part_address,
        settings_revision,
        world_point: evaluation.predicted_world,
    })
}

fn trigger_delay_ms(
    settings: &crate::settings::UniversalTriggerSettings,
    key: PlayerKey,
    settings_revision: u64,
    acquisition: u64,
) -> u16 {
    if settings.delay_mode == UniversalTriggerDelayMode::Fixed
        || settings.delay_min_ms >= settings.delay_max_ms
    {
        return settings.delay_min_ms;
    }
    let span = u64::from(settings.delay_max_ms - settings.delay_min_ms) + 1;
    settings.delay_min_ms
        + (deterministic_hash(
            key,
            settings_revision ^ acquisition.rotate_left(23),
            0xD3_1A,
        ) % span) as u16
}

fn deterministic_roll(key: PlayerKey, revision: u64, salt: u64) -> u8 {
    (deterministic_hash(key, revision, salt) % 100 + 1) as u8
}

fn deterministic_hash(key: PlayerKey, revision: u64, salt: u64) -> u64 {
    let mut value = key.player_address as u64
        ^ key.generation.rotate_left(17)
        ^ revision.rotate_left(31)
        ^ salt;
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[derive(Clone, Copy, Debug)]
struct TriggerShapeTest {
    contains: bool,
    approximate: bool,
    signature: u64,
}

#[derive(Clone, Copy, Debug)]
struct ProjectedPartBounds {
    minimum: Vec2,
    maximum: Vec2,
    hull: [Vec2; 8],
    hull_len: u8,
    approximate: bool,
}

#[allow(clippy::too_many_arguments)]
fn predicted_shape_test(
    player: &PlayerData,
    selected_part: UniversalAimPart,
    predicted_world: Vec3,
    frame: &CombatFrame,
    hit_test: UniversalTriggerHitTest,
    precision: UniversalTriggerPrecision,
    anchor: Vec2,
    world_scale: f32,
    screen_padding_px: f32,
) -> Option<TriggerShapeTest> {
    let translation = logical_part_entry(player, selected_part)
        .map(|(_, current)| sub_vec3(predicted_world, current))
        .unwrap_or_default();
    let mut parts = match hit_test {
        UniversalTriggerHitTest::SelectedPart | UniversalTriggerHitTest::ClosestPart => {
            logical_part_entry(player, selected_part)
                .into_iter()
                .collect::<Vec<_>>()
        }
        UniversalTriggerHitTest::WholeAvatar => player
            .parts
            .iter()
            .filter(|(name, position)| {
                finite_vec3(**position) && player.part_sizes.contains_key(*name)
            })
            .map(|(name, position)| (name.clone(), *position))
            .collect::<Vec<_>>(),
    };
    parts.sort_by(|left, right| left.0.cmp(&right.0));
    let mut tested = false;
    let mut contains = false;
    let mut approximate = false;
    let mut signature = 0xCBF2_9CE4_8422_2325;
    for (name, current) in parts {
        let center = add_vec3(current, translation);
        let bounds = projected_part_bounds(player, &name, center, frame, world_scale, precision)?;
        tested = true;
        approximate |= bounds.approximate;
        for byte in name.bytes() {
            signature = shape_hash(signature, u64::from(byte));
        }
        signature = shape_hash(signature, u64::from(bounds.hull_len));
        for point in bounds.hull.iter().take(bounds.hull_len as usize) {
            signature = shape_hash(signature, u64::from(point.x.to_bits()));
            signature = shape_hash(signature, u64::from(point.y.to_bits()));
        }
        signature = shape_hash(signature, u64::from(bounds.approximate));
        let closest = closest_point_on_projected_shape(anchor, &bounds)?;
        contains |= screen_distance(anchor, closest) <= screen_padding_px.max(0.0);
    }
    tested.then_some(TriggerShapeTest {
        contains,
        approximate,
        signature,
    })
}

fn shape_hash(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(0x0000_0100_0000_01B3)
}

fn projected_part_bounds(
    player: &PlayerData,
    name: &str,
    center: Vec3,
    frame: &CombatFrame,
    world_scale: f32,
    precision: UniversalTriggerPrecision,
) -> Option<ProjectedPartBounds> {
    let size = player.part_sizes.get(name).copied()?;
    if !finite_vec3(size) || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
        return None;
    }
    let rotation = player
        .part_rotations
        .get(name)
        .copied()
        .filter(|value| valid_rotation(*value));
    let approximate = rotation.is_none();
    if approximate && precision == UniversalTriggerPrecision::PreciseOnly {
        return None;
    }
    let half = Vec3 {
        x: size.x * world_scale * 0.5,
        y: size.y * world_scale * 0.5,
        z: size.z * world_scale * 0.5,
    };
    let mut minimum = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut maximum = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    let mut projected = [Vec2::default(); 8];
    let mut projected_len = 0usize;
    for x in [-half.x, half.x] {
        for y in [-half.y, half.y] {
            for z in [-half.z, half.z] {
                let offset = rotate_offset(rotation, Vec3 { x, y, z });
                let point = world_to_screen(
                    Vec3 {
                        x: center.x + offset.x,
                        y: center.y + offset.y,
                        z: center.z + offset.z,
                    },
                    frame.matrix,
                    frame.bounds.width as f32,
                    frame.bounds.height as f32,
                )?;
                minimum.x = minimum.x.min(point.x);
                minimum.y = minimum.y.min(point.y);
                maximum.x = maximum.x.max(point.x);
                maximum.y = maximum.y.max(point.y);
                projected[projected_len] = point;
                projected_len += 1;
            }
        }
    }
    let (hull, hull_len) = convex_hull(projected);
    if hull_len < 3 {
        return None;
    }
    Some(ProjectedPartBounds {
        minimum,
        maximum,
        hull,
        hull_len: hull_len as u8,
        approximate,
    })
}

fn convex_hull(mut points: [Vec2; 8]) -> ([Vec2; 8], usize) {
    points.sort_by(|left, right| {
        left.x
            .total_cmp(&right.x)
            .then_with(|| left.y.total_cmp(&right.y))
    });
    let mut unique = [Vec2::default(); 8];
    let mut unique_len = 0usize;
    for point in points {
        if unique_len == 0 || screen_distance(unique[unique_len - 1], point) > 0.0001 {
            unique[unique_len] = point;
            unique_len += 1;
        }
    }
    if unique_len < 3 {
        return ([Vec2::default(); 8], 0);
    }
    let mut work = [Vec2::default(); 16];
    let mut len = 0usize;
    for point in unique.iter().take(unique_len).copied() {
        while len >= 2 && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
            len -= 1;
        }
        work[len] = point;
        len += 1;
    }
    let lower_len = len;
    for point in unique.iter().take(unique_len - 1).skip(1).rev().copied() {
        while len > lower_len && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
            len -= 1;
        }
        work[len] = point;
        len += 1;
    }
    let mut hull = [Vec2::default(); 8];
    let hull_len = len.min(8);
    hull[..hull_len].copy_from_slice(&work[..hull_len]);
    (hull, hull_len)
}

fn cross_2d(origin: Vec2, left: Vec2, right: Vec2) -> f32 {
    (left.x - origin.x) * (right.y - origin.y) - (left.y - origin.y) * (right.x - origin.x)
}

fn closest_point_on_projected_shape(point: Vec2, shape: &ProjectedPartBounds) -> Option<Vec2> {
    let hull = &shape.hull[..shape.hull_len as usize];
    if hull.len() < 3 {
        return None;
    }
    if hull
        .iter()
        .copied()
        .zip(hull.iter().copied().cycle().skip(1))
        .take(hull.len())
        .all(|(left, right)| cross_2d(left, right, point) >= -0.0001)
    {
        return Some(point);
    }
    hull.iter()
        .copied()
        .zip(hull.iter().copied().cycle().skip(1))
        .take(hull.len())
        .map(|(left, right)| closest_point_on_segment(point, left, right))
        .min_by(|left, right| {
            screen_distance(point, *left).total_cmp(&screen_distance(point, *right))
        })
}

fn closest_point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> Vec2 {
    let x = end.x - start.x;
    let y = end.y - start.y;
    let length_squared = x * x + y * y;
    if length_squared <= f32::EPSILON {
        return start;
    }
    let amount =
        (((point.x - start.x) * x + (point.y - start.y) * y) / length_squared).clamp(0.0, 1.0);
    Vec2 {
        x: start.x + x * amount,
        y: start.y + y * amount,
    }
}

#[derive(Clone, Copy, Debug)]
struct PartSelection {
    part: UniversalAimPart,
    world: Vec3,
    screen: Vec2,
    visible: Option<bool>,
}

fn select_current_part(
    player: &PlayerData,
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    mut locked_part: Option<UniversalAimPart>,
    airborne: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    if settings.air_part_enabled && airborne {
        return select_fixed_part(player, frame, settings.air_part, false, anchor);
    }
    if settings.air_part_enabled && locked_part == Some(settings.air_part) {
        locked_part = None;
    }
    if let Some(part) = locked_part {
        return select_fixed_part(player, frame, part, false, anchor);
    }
    match settings.hit_part_mode {
        UniversalHitPartMode::Fixed => {
            select_fixed_part(player, frame, settings.fixed_part, false, anchor)
        }
        UniversalHitPartMode::ClosestPart => closest_part(player, frame, false, anchor),
        UniversalHitPartMode::ClosestVisiblePart => closest_part(player, frame, true, anchor),
        UniversalHitPartMode::RandomLocked => {
            let available = __AIM_PARTS
                .iter()
                .copied()
                .filter(|part| logical_part_entry(player, *part).is_some())
                .collect::<Vec<_>>();
            let seed = activation_epoch
                ^ player.key.generation.rotate_left(17)
                ^ player.key.player_address as u64;
            let index = random_part_index(seed, player.character_address, available.len())?;
            select_fixed_part(player, frame, available[index], false, anchor)
        }
    }
}

fn closest_part(
    player: &PlayerData,
    frame: &CombatFrame,
    visible_only: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    __AIM_PARTS
        .iter()
        .copied()
        .filter_map(|part| select_fixed_part(player, frame, part, true, anchor))
        .filter(|selected| !visible_only || selected.visible == Some(true))
        .min_by(|left, right| {
            screen_distance(anchor, left.screen)
                .total_cmp(&screen_distance(anchor, right.screen))
                .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
        })
}

fn select_fixed_part(
    player: &PlayerData,
    frame: &CombatFrame,
    part: UniversalAimPart,
    closest_shape_point: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    let (name, world) = logical_part_entry(player, part)?;
    let center = world_to_screen(
        world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    let screen = if closest_shape_point {
        projected_shape_point(player, &name, world, frame, anchor).unwrap_or(center)
    } else {
        center
    };
    let visible = player
        .part_visibility
        .get(&name)
        .copied()
        .or(player.visible);
    Some(PartSelection {
        part,
        world,
        screen,
        visible,
    })
}

fn logical_part_entry(player: &PlayerData, part: UniversalAimPart) -> Option<(String, Vec3)> {
    part_names(part)?.iter().find_map(|name| {
        player
            .parts
            .get(*name)
            .copied()
            .filter(|value| finite_vec3(*value))
            .map(|position| ((*name).to_string(), position))
    })
}

fn projected_shape_point(
    player: &PlayerData,
    name: &str,
    center: Vec3,
    frame: &CombatFrame,
    anchor: Vec2,
) -> Option<Vec2> {
    let bounds = projected_part_bounds(
        player,
        name,
        center,
        frame,
        1.0,
        UniversalTriggerPrecision::AllowApproximate,
    )?;
    closest_point_on_projected_shape(anchor, &bounds)
}

fn fov_metric(
    frame: &CombatFrame,
    world: Vec3,
    screen: Vec2,
    unit: UniversalFovUnit,
    anchor: Vec2,
) -> Option<f32> {
    match unit {
        UniversalFovUnit::Pixels => Some(screen_distance(anchor, screen)),
        UniversalFovUnit::Degrees => {
            let forward = normalize_vec3(frame.camera_forward)?;
            let direction = normalize_vec3(sub_vec3(world, frame.camera_position))?;
            Some(
                dot_vec3(forward, direction)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees(),
            )
        }
    }
    .filter(|value| value.is_finite())
}

pub(crate) fn resolve_fov_anchor(frame: &CombatFrame, anchor: UniversalFovAnchor) -> Vec2 {
    match anchor {
        UniversalFovAnchor::Auto => frame.anchor,
        UniversalFovAnchor::Crosshair => frame.crosshair_anchor,
        UniversalFovAnchor::Cursor => frame
            .cursor_anchor
            .filter(|value| finite_vec2(*value))
            .unwrap_or(frame.crosshair_anchor),
    }
}

pub(crate) fn combat_fov_radius_pixels(
    frame: &CombatFrame,
    settings: &UniversalFovSettings,
) -> Option<f32> {
    if !settings.radius.is_finite() || settings.radius <= 0.0 {
        return None;
    }
    if settings.unit == UniversalFovUnit::Pixels {
        return Some(settings.radius);
    }
    let forward = normalize_vec3(frame.camera_forward)?;
    let right = normalize_vec3(Vec3 {
        x: frame.camera_rotation.data[0],
        y: frame.camera_rotation.data[3],
        z: frame.camera_rotation.data[6],
    })?;
    let radians = settings.radius.clamp(0.01, 89.0).to_radians();
    let distance = 100.0;
    let center_world = add_vec3(frame.camera_position, scale_vec3(forward, distance));
    let edge_direction = normalize_vec3(add_vec3(
        scale_vec3(forward, radians.cos()),
        scale_vec3(right, radians.sin()),
    ))?;
    let edge_world = add_vec3(frame.camera_position, scale_vec3(edge_direction, distance));
    let center = world_to_screen(
        center_world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    let edge = world_to_screen(
        edge_world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    screen_distance(center, edge)
        .is_finite()
        .then(|| screen_distance(center, edge))
}

fn aim_part_rank(part: UniversalAimPart) -> usize {
    __AIM_PARTS
        .iter()
        .position(|candidate| *candidate == part)
        .unwrap_or(usize::MAX)
}

fn debounce_ready(
    debounce: &mut Debounce,
    now: Duration,
    sequence: u64,
    dwell: Duration,
    samples: u8,
) -> bool {
    let started_at = debounce.started_at.get_or_insert(now);
    if debounce.last_sequence != sequence {
        debounce.samples = debounce.samples.saturating_add(1);
        debounce.last_sequence = sequence;
    }
    now.saturating_sub(*started_at) >= dwell || debounce.samples >= samples
}

#[derive(Clone, Copy, Debug, Default)]
struct PredictionTiming {
    capture_age_ms: f32,
    dispatch_ms: f32,
    network_ms: f32,
    effective_lead_ms: f32,
}

#[derive(Clone, Copy, Debug)]
enum TargetChannel {
    Aim,
    Silent,
    Trigger,
}

#[derive(Clone, Copy, Debug)]
struct FeatureEvaluation {
    candidate: Candidate,
    predicted_world: Vec3,
    predicted_screen: Vec2,
    estimate: MotionEstimate,
    timing: PredictionTiming,
    trajectory_screen: [Option<Vec2>; 17],
    lock_age_ms: Option<f32>,
    challenger_margin: Option<f32>,
    challenger_dwell_ms: Option<f32>,
    lock_event: Option<CombatLockEvent>,
    fov_unit: UniversalFovUnit,
    fov_anchor: UniversalFovAnchor,
}

impl FeatureEvaluation {
    fn telemetry(
        self,
        frame: &CombatFrame,
        output: Option<UniversalCombatOutputMode>,
    ) -> TargetingTelemetryDto {
        let selected_shape = frame
            .players
            .get(self.candidate.player_index)
            .and_then(|player| {
                let (name, _) = logical_part_entry(player, self.candidate.part)?;
                projected_part_bounds(
                    player,
                    &name,
                    self.predicted_world,
                    frame,
                    1.0,
                    UniversalTriggerPrecision::AllowApproximate,
                )
            });
        TargetingTelemetryDto {
            frame_id: frame.frame_id,
            target_player_address: Some(self.candidate.key.player_address),
            target_generation: Some(self.candidate.key.generation),
            target_part: Some(self.candidate.part),
            current_world_point: Some(self.candidate.current_world),
            predicted_world_point: Some(self.predicted_world),
            current_screen_point: Some(self.candidate.current_screen),
            predicted_screen_point: Some(self.predicted_screen),
            trajectory_screen_points: self.trajectory_screen.into_iter().flatten().collect(),
            selected_shape_min: selected_shape.map(|bounds| bounds.minimum),
            selected_shape_max: selected_shape.map(|bounds| bounds.maximum),
            selected_shape_points: selected_shape
                .map(|bounds| bounds.hull[..bounds.hull_len as usize].to_vec())
                .unwrap_or_default(),
            score: Some(self.candidate.score),
            fov_metric: Some(self.candidate.fov_metric),
            fov_unit: Some(self.fov_unit),
            fov_anchor: Some(self.fov_anchor),
            anchor_point: Some(self.candidate.anchor),
            capture_age_ms: Some(self.timing.capture_age_ms),
            dispatch_ms: Some(self.timing.dispatch_ms),
            network_ms: Some(self.timing.network_ms),
            effective_lead_ms: Some(self.timing.effective_lead_ms),
            raw_velocity: self.estimate.raw_velocity,
            history_velocity: self.estimate.history_velocity,
            acceleration: self.estimate.acceleration,
            motion_confidence: Some(self.estimate.confidence),
            raw_velocity_rejected: self.estimate.raw_velocity_rejected,
            lock_age_ms: self.lock_age_ms,
            challenger_margin: self.challenger_margin,
            challenger_dwell_ms: self.challenger_dwell_ms,
            lock_event: self.lock_event,
            visibility: self.candidate.visible,
            requested_output: output,
            approximate_shape: selected_shape.is_some_and(|bounds| bounds.approximate),
            ..Default::default()
        }
    }
}

fn predict_target(
    base: Vec3,
    estimate: MotionEstimate,
    frame: &CombatFrame,
    targeting: &UniversalTargetingSettings,
    dispatch_latency_ms: f32,
) -> Result<(Vec3, PredictionTiming, [Option<Vec2>; 17]), CombatDropReason> {
    let settings = &targeting.prediction;
    let capture_age_ms = duration_ms(
        frame
            .timestamp_qpc
            .saturating_sub(frame.world_timestamp_qpc),
    );
    let dispatch_ms = dispatch_latency_ms.max(0.0);
    if !settings.enabled || settings.motion_model == UniversalMotionModel::Current {
        return Ok((
            base,
            PredictionTiming {
                capture_age_ms,
                dispatch_ms,
                ..Default::default()
            },
            [None; 17],
        ));
    }
    if estimate.resolved_velocity.is_none() {
        return Ok((
            base,
            PredictionTiming {
                capture_age_ms,
                dispatch_ms,
                ..Default::default()
            },
            [None; 17],
        ));
    }
    let ping_available = frame
        .ping_timestamp_qpc
        .filter(|timestamp| {
            frame.timestamp_qpc.saturating_sub(*timestamp) <= Duration::from_secs(1)
        })
        .and(frame.ping_ms)
        .filter(|value| value.is_finite() && *value >= 0.0);
    let network_ratio = match settings.network_model {
        UniversalNetworkModel::Unknown | UniversalNetworkModel::ServerRewind => 0.0,
        UniversalNetworkModel::ClientEvaluated => 0.5,
        UniversalNetworkModel::Manual => settings.network_ratio.clamp(0.0, 0.5),
    };
    let network_ms = ping_available.unwrap_or_default() * network_ratio;
    let (horizontal_ms, vertical_ms, effective_lead_ms) = match settings.lead_mode {
        UniversalLeadMode::SnapshotOnly => (0.0, 0.0, 0.0),
        UniversalLeadMode::ManualTime => {
            let horizontal = (capture_age_ms + dispatch_ms + settings.manual_horizontal_ms)
                .clamp(0.0, settings.max_effective_ms);
            let vertical = (capture_age_ms + dispatch_ms + settings.manual_vertical_ms)
                .clamp(0.0, settings.max_effective_ms);
            (horizontal, vertical, horizontal.max(vertical))
        }
        UniversalLeadMode::AutoLatency => {
            let effective = (capture_age_ms + dispatch_ms + network_ms + settings.user_bias_ms)
                .clamp(0.0, settings.max_effective_ms);
            let capped = if estimate.confidence < targeting.motion.history_confidence
                && targeting.motion.source == UniversalMotionSource::AutoResolver
            {
                effective.min(50.0)
            } else {
                effective
            };
            (capped, capped, capped)
        }
    };
    let velocity = estimate.resolved_velocity.unwrap_or_default();
    let horizontal_seconds = horizontal_ms / 1_000.0;
    let vertical_seconds = vertical_ms / 1_000.0;
    let mut predicted = Vec3 {
        x: base.x + velocity.x * horizontal_seconds,
        y: base.y + velocity.y * vertical_seconds,
        z: base.z + velocity.z * horizontal_seconds,
    };
    let mut trajectory_screen = [None; 17];
    match settings.motion_model {
        UniversalMotionModel::Current | UniversalMotionModel::ConstantVelocity => {}
        UniversalMotionModel::ConstantAcceleration => {
            if estimate.confidence >= targeting.motion.acceleration_confidence
                && let Some(acceleration) = estimate.acceleration
            {
                predicted.x += 0.5 * acceleration.x * horizontal_seconds.powi(2);
                predicted.y += 0.5 * acceleration.y * vertical_seconds.powi(2);
                predicted.z += 0.5 * acceleration.z * horizontal_seconds.powi(2);
            }
        }
        UniversalMotionModel::Projectile => {
            if !settings.projectile.available || settings.projectile.launch_speed <= 0.0 {
                return Err(CombatDropReason::ProjectileUnavailable);
            }
            if targeting.wallcheck && !frame.capabilities.trajectory {
                return Err(CombatDropReason::TrajectoryUnverified);
            }
            let dispatch_target = Vec3 {
                x: base.x + velocity.x * horizontal_seconds,
                y: base.y + velocity.y * vertical_seconds,
                z: base.z + velocity.z * horizontal_seconds,
            };
            let (aim_point, flight_time) =
                solve_projectile(frame.camera_position, dispatch_target, velocity, settings)
                    .ok_or(CombatDropReason::ProjectileNoSolution)?;
            predicted = aim_point;
            trajectory_screen = projectile_path_screen(
                frame.camera_position,
                aim_point,
                flight_time,
                settings,
                frame,
            );
        }
    }
    if !finite_vec3(predicted) {
        return Err(CombatDropReason::InvalidPrediction);
    }
    Ok((
        predicted,
        PredictionTiming {
            capture_age_ms,
            dispatch_ms,
            network_ms,
            effective_lead_ms,
        },
        trajectory_screen,
    ))
}

fn solve_projectile(
    origin: Vec3,
    target: Vec3,
    velocity: Vec3,
    settings: &UniversalPredictionSettings,
) -> Option<(Vec3, f32)> {
    let projectile = settings.projectile;
    let minimum = 0.010_f32.max(projectile.launch_delay_ms / 1_000.0);
    let maximum = (projectile.max_flight_ms / 1_000.0).clamp(minimum, 2.0);
    let gravity = Vec3 {
        x: 0.0,
        y: -projectile.gravity,
        z: 0.0,
    };
    let error = |time: f32| {
        let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
        let future = add_vec3(target, scale_vec3(velocity, time));
        let displacement = sub_vec3(
            sub_vec3(future, origin),
            scale_vec3(gravity, 0.5 * flight * flight),
        );
        vec3_length(displacement) - projectile.launch_speed * flight - projectile.radius.max(0.0)
    };
    let aim_point = |time: f32| {
        let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
        let future = add_vec3(target, scale_vec3(velocity, time));
        sub_vec3(future, scale_vec3(gravity, 0.5 * flight * flight))
    };
    let mut left = minimum;
    let mut left_error = error(left);
    if left_error.is_finite() && left_error <= 0.0 {
        return Some((aim_point(left), left));
    }
    let mut time = minimum + 0.005;
    while time <= maximum + f32::EPSILON {
        let right_error = error(time);
        if left_error.is_finite()
            && right_error.is_finite()
            && left_error.signum() != right_error.signum()
        {
            let mut right = time;
            for _ in 0..24 {
                let middle = (left + right) * 0.5;
                let middle_error = error(middle);
                if middle_error.signum() == left_error.signum() {
                    left = middle;
                    left_error = middle_error;
                } else {
                    right = middle;
                }
            }
            let intercept = (left + right) * 0.5;
            return Some((aim_point(intercept), intercept));
        }
        left = time;
        left_error = right_error;
        time += 0.005;
    }
    None
}

fn projectile_path_screen(
    origin: Vec3,
    aim_point: Vec3,
    total_time: f32,
    settings: &UniversalPredictionSettings,
    frame: &CombatFrame,
) -> [Option<Vec2>; 17] {
    let mut points = [None; 17];
    let flight_time = (total_time - settings.projectile.launch_delay_ms / 1_000.0).max(0.0);
    let Some(direction) = normalize(sub_vec3(aim_point, origin)) else {
        return points;
    };
    let launch_velocity = scale_vec3(direction, settings.projectile.launch_speed);
    let gravity = Vec3 {
        x: 0.0,
        y: -settings.projectile.gravity,
        z: 0.0,
    };
    for (index, point) in points.iter_mut().enumerate() {
        let elapsed = flight_time * index as f32 / 16.0;
        let world = add_vec3(
            add_vec3(origin, scale_vec3(launch_velocity, elapsed)),
            scale_vec3(gravity, 0.5 * elapsed * elapsed),
        );
        *point = world_to_screen(
            world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        );
    }
    points
}

#[derive(Clone, Copy, Debug, Default)]
struct FittedMotion {
    velocity: Vec3,
    acceleration: Vec3,
    acceleration_ready: bool,
    confidence: f32,
    valid: bool,
}

fn fit_motion(
    history: &MotionHistory,
    frame: &CombatFrame,
    settings: &UniversalMotionSettings,
) -> FittedMotion {
    if history.samples.len() < 4 {
        return FittedMotion::default();
    }
    let first = history.samples.front().copied().unwrap();
    let last = history.samples.back().copied().unwrap();
    let span = last.timestamp.saturating_sub(first.timestamp);
    if span < Duration::from_millis(24) {
        return FittedMotion::default();
    }
    let times = history
        .samples
        .iter()
        .map(|sample| {
            -(last
                .timestamp
                .saturating_sub(sample.timestamp)
                .as_secs_f32())
        })
        .collect::<Vec<_>>();
    let points = history
        .samples
        .iter()
        .map(|sample| sample.position)
        .collect::<Vec<_>>();
    let mut weights = times
        .iter()
        .map(|time| 0.5_f32.powf((-*time * 1_000.0) / settings.recent_half_life_ms.max(1.0)))
        .collect::<Vec<_>>();
    let mut linear = LinearFit::default();
    for _ in 0..2 {
        let Some(next) = weighted_linear_fit(&times, &points, &weights) else {
            return FittedMotion::default();
        };
        linear = next;
        for (index, point) in points.iter().enumerate() {
            let expected = add_vec3(linear.position, scale_vec3(linear.velocity, times[index]));
            let residual = point.distance(expected);
            let huber = if residual <= settings.residual_threshold_studs {
                1.0
            } else {
                settings.residual_threshold_studs / residual.max(f32::EPSILON)
            };
            let recency =
                0.5_f32.powf((-times[index] * 1_000.0) / settings.recent_half_life_ms.max(1.0));
            weights[index] = recency * huber;
        }
    }
    let residual_rms = weighted_residual_rms(&times, &points, &weights, linear);
    let sample_factor = (history.samples.len() as f32 / 8.0).min(1.0);
    let span_factor = (duration_ms(span) / 80.0).min(1.0);
    let freshness_ms = duration_ms(frame.timestamp_qpc.saturating_sub(last.timestamp));
    let freshness_factor = (1.0 - freshness_ms / 50.0).clamp(0.0, 1.0);
    let residual_factor =
        (1.0 - residual_rms / settings.residual_threshold_studs.max(0.01)).clamp(0.0, 1.0);
    let confidence = sample_factor
        .min(span_factor)
        .min(freshness_factor)
        .min(residual_factor);
    let acceleration = (history.samples.len() >= 8 && span >= Duration::from_millis(80))
        .then(|| weighted_quadratic_acceleration(&times, &points, &weights))
        .flatten();
    FittedMotion {
        velocity: linear.velocity,
        acceleration: acceleration.unwrap_or_default(),
        acceleration_ready: acceleration.is_some(),
        confidence,
        valid: true,
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct LinearFit {
    position: Vec3,
    velocity: Vec3,
}

fn weighted_linear_fit(times: &[f32], points: &[Vec3], weights: &[f32]) -> Option<LinearFit> {
    if times.len() != points.len() || points.len() != weights.len() || times.len() < 2 {
        return None;
    }
    let sum_w = weights.iter().sum::<f32>();
    if !sum_w.is_finite() || sum_w <= f32::EPSILON {
        return None;
    }
    let mean_t = times
        .iter()
        .zip(weights)
        .map(|(time, weight)| time * weight)
        .sum::<f32>()
        / sum_w;
    let mean = points
        .iter()
        .zip(weights)
        .fold(Vec3::default(), |total, (point, weight)| {
            add_vec3(total, scale_vec3(*point, *weight))
        });
    let mean = scale_vec3(mean, sum_w.recip());
    let denominator = times
        .iter()
        .zip(weights)
        .map(|(time, weight)| weight * (*time - mean_t).powi(2))
        .sum::<f32>();
    if !denominator.is_finite() || denominator <= f32::EPSILON {
        return None;
    }
    let numerator = times.iter().zip(points).zip(weights).fold(
        Vec3::default(),
        |total, ((time, point), weight)| {
            add_vec3(
                total,
                scale_vec3(sub_vec3(*point, mean), weight * (*time - mean_t)),
            )
        },
    );
    let velocity = scale_vec3(numerator, denominator.recip());
    let position = sub_vec3(mean, scale_vec3(velocity, mean_t));
    (finite_vec3(position) && finite_vec3(velocity)).then_some(LinearFit { position, velocity })
}

fn weighted_residual_rms(times: &[f32], points: &[Vec3], weights: &[f32], fit: LinearFit) -> f32 {
    let sum_w = weights.iter().sum::<f32>();
    if sum_w <= f32::EPSILON {
        return f32::INFINITY;
    }
    let squared = times
        .iter()
        .zip(points)
        .zip(weights)
        .map(|((time, point), weight)| {
            let expected = add_vec3(fit.position, scale_vec3(fit.velocity, *time));
            let residual = point.distance(expected);
            weight * residual * residual
        })
        .sum::<f32>();
    (squared / sum_w).sqrt()
}

fn weighted_quadratic_acceleration(
    times: &[f32],
    points: &[Vec3],
    weights: &[f32],
) -> Option<Vec3> {
    let mut matrix = [[0.0_f32; 3]; 3];
    for (time, weight) in times.iter().zip(weights) {
        let basis = [1.0, *time, time * time];
        for row in 0..3 {
            for column in 0..3 {
                matrix[row][column] += weight * basis[row] * basis[column];
            }
        }
    }
    let solve_axis = |axis: fn(Vec3) -> f32| {
        let mut right = [0.0_f32; 3];
        for ((time, point), weight) in times.iter().zip(points).zip(weights) {
            let basis = [1.0, *time, time * time];
            for row in 0..3 {
                right[row] += weight * basis[row] * axis(*point);
            }
        }
        solve_three(matrix, right).map(|value| value[2] * 2.0)
    };
    let result = Vec3 {
        x: solve_axis(|value| value.x)?,
        y: solve_axis(|value| value.y)?,
        z: solve_axis(|value| value.z)?,
    };
    finite_vec3(result).then_some(result)
}

fn solve_three(mut matrix: [[f32; 3]; 3], mut right: [f32; 3]) -> Option<[f32; 3]> {
    for pivot in 0..3 {
        let best = (pivot..3).max_by(|left, right_row| {
            matrix[*left][pivot]
                .abs()
                .total_cmp(&matrix[*right_row][pivot].abs())
        })?;
        if matrix[best][pivot].abs() <= 1.0e-8 {
            return None;
        }
        if best != pivot {
            matrix.swap(best, pivot);
            right.swap(best, pivot);
        }
        let divisor = matrix[pivot][pivot];
        for value in matrix[pivot].iter_mut().skip(pivot) {
            *value /= divisor;
        }
        right[pivot] /= divisor;
        let pivot_row = matrix[pivot];
        for row in 0..3 {
            if row == pivot {
                continue;
            }
            let factor = matrix[row][pivot];
            for (column, pivot_value) in pivot_row.iter().enumerate().skip(pivot) {
                matrix[row][column] -= factor * pivot_value;
            }
            right[row] -= factor * right[pivot];
        }
    }
    right.iter().all(|value| value.is_finite()).then_some(right)
}

pub(super) fn smooth_scalar(
    error: f32,
    elapsed: Duration,
    method: UniversalSmoothingMethod,
    response_ms: f32,
    max_rate_degrees_per_second: f32,
) -> f32 {
    if !error.is_finite() || !response_ms.is_finite() || !max_rate_degrees_per_second.is_finite() {
        return 0.0;
    }
    let seconds = elapsed.as_secs_f32().clamp(0.0, 0.05);
    match method {
        UniversalSmoothingMethod::Snap => error,
        UniversalSmoothingMethod::Exponential => {
            let tau = (response_ms / 1_000.0).max(0.001);
            error * (1.0 - (-seconds / tau).exp())
        }
        UniversalSmoothingMethod::ConstantRate => {
            error.signum()
                * error
                    .abs()
                    .min(max_rate_degrees_per_second.max(0.0) * seconds)
        }
        UniversalSmoothingMethod::CriticalSpring => {
            let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
            error * (1.0 - (1.0 + omega * seconds) * (-omega * seconds).exp())
        }
    }
}

pub(super) fn critical_spring_step(
    error: f32,
    velocity: &mut f32,
    interval: Duration,
    response_ms: f32,
) -> f32 {
    if !error.is_finite() || !velocity.is_finite() || !response_ms.is_finite() {
        *velocity = 0.0;
        return 0.0;
    }
    let seconds = interval.as_secs_f32().clamp(0.0, 0.05);
    if seconds <= f32::EPSILON || error.abs() <= f32::EPSILON {
        return 0.0;
    }
    let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
    let decay = (-omega * seconds).exp();
    let coefficient = *velocity + omega * error;
    let mut next_error = (error + coefficient * seconds) * decay;
    let mut next_velocity = (*velocity - omega * coefficient * seconds) * decay;
    if !next_error.is_finite()
        || !next_velocity.is_finite()
        || next_error.signum() != error.signum()
    {
        next_error = 0.0;
        next_velocity = 0.0;
    }
    *velocity = next_velocity;
    error - next_error
}

fn root_position(player: &PlayerData) -> Option<Vec3> {
    player
        .parts
        .get("HumanoidRootPart")
        .copied()
        .or(player.position)
}

fn recent_vertical_displacement(history: &MotionHistory) -> f32 {
    let Some(last) = history.samples.back() else {
        return 0.0;
    };
    let cutoff = last.timestamp.saturating_sub(Duration::from_millis(100));
    let (minimum, maximum) = history
        .samples
        .iter()
        .filter(|sample| sample.timestamp >= cutoff)
        .map(|sample| sample.position.y)
        .filter(|value| value.is_finite())
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(minimum, maximum), value| (minimum.min(value), maximum.max(value)),
        );
    if minimum.is_finite() && maximum.is_finite() {
        maximum - minimum
    } else {
        0.0
    }
}

fn finite_vec2(value: Vec2) -> bool {
    value.x.is_finite() && value.y.is_finite()
}

fn finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

pub(crate) fn has_precise_parts(players: &[PlayerData]) -> bool {
    players.iter().any(|player| {
        player.parts.keys().any(|name| {
            player.part_sizes.get(name).is_some_and(|size| {
                finite_vec3(*size) && size.x > 0.0 && size.y > 0.0 && size.z > 0.0
            }) && player
                .part_rotations
                .get(name)
                .is_some_and(|rotation| valid_rotation(*rotation))
        })
    })
}

fn valid_rotation(rotation: Mat3) -> bool {
    if !rotation.data.iter().all(|value| value.is_finite()) {
        return false;
    }
    let axes = [
        Vec3 {
            x: rotation.data[0],
            y: rotation.data[3],
            z: rotation.data[6],
        },
        Vec3 {
            x: rotation.data[1],
            y: rotation.data[4],
            z: rotation.data[7],
        },
        Vec3 {
            x: rotation.data[2],
            y: rotation.data[5],
            z: rotation.data[8],
        },
    ];
    axes.iter()
        .all(|axis| (0.85..=1.15).contains(&vec3_length(*axis)))
        && dot_vec3(axes[0], axes[1]).abs() <= 0.15
        && dot_vec3(axes[0], axes[2]).abs() <= 0.15
        && dot_vec3(axes[1], axes[2]).abs() <= 0.15
}

fn rotate_offset(rotation: Option<Mat3>, offset: Vec3) -> Vec3 {
    let Some(rotation) = rotation else {
        return offset;
    };
    Vec3 {
        x: rotation.data[0] * offset.x + rotation.data[1] * offset.y + rotation.data[2] * offset.z,
        y: rotation.data[3] * offset.x + rotation.data[4] * offset.y + rotation.data[5] * offset.z,
        z: rotation.data[6] * offset.x + rotation.data[7] * offset.y + rotation.data[8] * offset.z,
    }
}

fn add_vec3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

fn sub_vec3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn scale_vec3(value: Vec3, scale: f32) -> Vec3 {
    Vec3 {
        x: value.x * scale,
        y: value.y * scale,
        z: value.z * scale,
    }
}

fn dot_vec3(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn vec3_length(value: Vec3) -> f32 {
    dot_vec3(value, value).sqrt()
}

fn normalize_vec3(value: Vec3) -> Option<Vec3> {
    let length = vec3_length(value);
    (length.is_finite() && length > f32::EPSILON).then(|| scale_vec3(value, length.recip()))
}

fn duration_ms(value: Duration) -> f32 {
    value.as_secs_f32() * 1_000.0
}

fn duration_abs_diff(left: Duration, right: Duration) -> Duration {
    left.abs_diff(right)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn matrix() -> Mat4 {
        let mut matrix = Mat4::default();
        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[14] = 1.0;
        matrix
    }

    fn identity_rotation() -> Mat3 {
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    fn player(address: usize, generation: u64, position: Vec3, velocity: Vec3) -> PlayerData {
        let mut player = PlayerData {
            key: PlayerKey {
                player_address: address,
                generation,
            },
            address,
            character_address: address + 1_000,
            health: 100.0,
            max_health: 100.0,
            visible: Some(true),
            distance: position.distance(Vec3::default()),
            position: Some(position),
            root_velocity: Some(velocity),
            updated_at_ms: 1_000,
            sequence: generation,
            ..Default::default()
        };
        player
            .parts
            .insert("HumanoidRootPart".to_string(), position);
        player.parts.insert("Head".to_string(), position);
        player
            .part_addresses
            .insert("Head".to_string(), address + 100);
        player.part_sizes.insert(
            "Head".to_string(),
            Vec3 {
                x: 2.0,
                y: 1.0,
                z: 1.0,
            },
        );
        player
            .part_rotations
            .insert("Head".to_string(), identity_rotation());
        player.part_visibility.insert("Head".to_string(), true);
        player
    }

    fn frame(at_ms: u64, players: Vec<PlayerData>) -> CombatFrame {
        let now = Duration::from_millis(at_ms);
        CombatFrame {
            frame_id: at_ms,
            timestamp_qpc: now,
            process: CombatProcessIdentity {
                pid: 77,
                generation: 4,
                image_identity: 9,
            },
            settings_revision: 3,
            world_sequence: at_ms,
            world_timestamp_qpc: now,
            viewport_generation: 2,
            viewport_anchor_mode: ViewportAnchorMode::Free,
            viewport_timestamp_qpc: now,
            visibility_generation: 4,
            visibility_timestamp_qpc: now,
            render_interval: Duration::from_micros(2_088),
            control_interval: Duration::from_micros(2_088),
            matrix: matrix(),
            bounds: WindowBounds {
                width: 1_000,
                height: 1_000,
                ..Default::default()
            },
            anchor: Vec2 { x: 500.0, y: 500.0 },
            crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
            cursor_anchor: Some(Vec2 { x: 500.0, y: 500.0 }),
            camera_position: Vec3::default(),
            camera_forward: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            camera_address: 500,
            camera_rotation: look_at_rotation(
                Vec3::default(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
            )
            .unwrap(),
            local_position: Vec3::default(),
            ping_ms: Some(40.0),
            ping_timestamp_qpc: Some(now),
            physical_mouse_down: false,
            capabilities: CombatCapabilities::all(),
            physical_events: Arc::from([]),
            players: Arc::from(players),
        }
    }

    fn active() -> ActivationState {
        ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            menu_open: false,
            aimbot_active: true,
            trigger_active: false,
            silent_active: false,
            activation_epoch: 1,
        }
    }

    #[test]
    fn prediction_never_changes_current_pose_acquisition() {
        let moving = player(
            10,
            1,
            Vec3 {
                x: 0.1,
                y: 0.0,
                z: 10.0,
            },
            Vec3 {
                x: 100.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let still = player(
            20,
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let frame = frame(1_000, vec![still, moving]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 300.0;
        settings.aimbot.targeting.prediction.enabled = false;
        let mut engine = TargetingEngine::default();

        let base = engine.evaluate(&frame, &settings, active());
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        settings.aimbot.targeting.prediction.manual_vertical_ms = 200.0;
        let predicted = engine.evaluate(&frame, &settings, active());

        assert_eq!(base.target_key(), predicted.target_key());
        assert_eq!(base.target_key().unwrap().player_address, 10);
        assert_ne!(
            base.aim.unwrap().world_point,
            predicted.aim.unwrap().world_point
        );
    }

    #[test]
    fn manual_prediction_uses_milliseconds_exactly() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3 {
                x: 16.0,
                y: 4.0,
                z: 0.0,
            },
        );
        let base_frame = frame(1_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        settings.aimbot.targeting.prediction.manual_vertical_ms = 100.0;

        let decision = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        let aim = decision.aim.unwrap();

        assert!((aim.world_point.x - 3.2).abs() < 0.0001);
        assert!((aim.world_point.y - 0.4).abs() < 0.0001);
        assert_eq!(decision.telemetry.effective_lead_ms, Some(200.0));

        settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Current;
        let current = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert_eq!(
            current.aim.unwrap().world_point,
            base_frame.players[0].parts["Head"]
        );
    }

    #[test]
    fn resolver_requires_history_span_ignores_duplicates_and_resets_teleports() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut last = None;

        for index in 0..8u64 {
            let at_ms = 1_000 + index * 12;
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 16.0 * index as f32 * 0.012,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 16.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            target.sequence = index + 1;
            last = Some(engine.evaluate(&frame(at_ms, vec![target]), &settings, active()));
            if index == 0 {
                assert!(last.as_ref().unwrap().telemetry.history_velocity.is_none());
                assert!(last.as_ref().unwrap().telemetry.acceleration.is_none());
            }
            if index == 3 {
                assert!(last.as_ref().unwrap().telemetry.motion_confidence.unwrap() < 0.5);
            }
        }
        let resolved = last.unwrap();
        assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
        assert!(
            (resolved.telemetry.history_velocity.unwrap().x - 16.0).abs() < 0.01,
            "history fit must recover the timestamped velocity"
        );
        assert!(resolved.telemetry.acceleration.is_some());

        let key = resolved.target_key().unwrap();
        let before_duplicate = engine.histories[&key].samples.len();
        let mut duplicate = player(
            10,
            1,
            Vec3 {
                x: 500.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        duplicate.sequence = 8;
        engine.evaluate(&frame(1_090, vec![duplicate]), &settings, active());
        assert_eq!(engine.histories[&key].samples.len(), before_duplicate);

        let mut teleported = player(
            10,
            1,
            Vec3 {
                x: 100.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        teleported.sequence = 9;
        engine.evaluate(&frame(1_100, vec![teleported]), &settings, active());
        assert_eq!(engine.histories[&key].samples.len(), 1);
    }

    #[test]
    fn resolver_recovers_acceleration_rejects_bad_raw_velocity_and_resets_on_respawn() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.motion_model =
            UniversalMotionModel::ConstantAcceleration;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut resolved = CombatDecision::default();

        for index in 0..9u64 {
            let seconds = index as f32 * 0.012;
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.5 * 200.0 * seconds * seconds,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: -20.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            target.sequence = index + 1;
            resolved = engine.evaluate(
                &frame(1_000 + index * 12, vec![target]),
                &settings,
                active(),
            );
        }

        assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
        assert!(resolved.telemetry.raw_velocity_rejected);
        assert!(resolved.telemetry.history_velocity.unwrap().x > 0.0);
        assert!(
            (resolved.telemetry.acceleration.unwrap().x - 200.0).abs() < 1.0,
            "quadratic history fit must recover acceleration"
        );

        let old_key = resolved.target_key().unwrap();
        let mut respawned = player(
            10,
            2,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        respawned.sequence = 1;
        let fresh = engine.evaluate(&frame(1_120, vec![respawned]), &settings, active());

        assert!(!engine.histories.contains_key(&old_key));
        assert!(fresh.telemetry.history_velocity.is_none());
        assert_eq!(fresh.target_key().unwrap().generation, 2);
    }

    #[test]
    fn projectile_prediction_returns_gravity_compensated_aim_point_or_no_solution() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            Vec3::default(),
        );
        let base_frame = frame(1_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Projectile;
        settings.aimbot.targeting.prediction.projectile.available = true;
        settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
        settings.aimbot.targeting.prediction.projectile.gravity = 50.0;
        settings
            .aimbot
            .targeting
            .prediction
            .projectile
            .max_flight_ms = 2_000.0;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

        let solved = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert!(solved.aim.unwrap().world_point.y > 0.0);
        assert!(solved.telemetry.trajectory_screen_points.len() >= 2);

        settings.aimbot.targeting.prediction.projectile.launch_speed = 1.0;
        let impossible = TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert_eq!(
            impossible.drop_reason,
            Some(CombatDropReason::ProjectileNoSolution)
        );
        assert!(impossible.aim.is_none());

        settings.aimbot.targeting.prediction.projectile.radius = 101.0;
        let radius_intercept =
            TargetingEngine::default().evaluate(&base_frame, &settings, active());
        assert!(radius_intercept.aim.is_some());

        let moving = player(
            20,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 100.0,
            },
            Vec3 {
                x: 16.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let moving_frame = frame(1_000, vec![moving]);
        settings.aimbot.targeting.prediction.projectile.launch_speed = 200.0;
        settings.aimbot.targeting.prediction.projectile.radius = 0.0;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::SnapshotOnly;
        let snapshot = TargetingEngine::default()
            .evaluate(&moving_frame, &settings, active())
            .aim
            .unwrap()
            .world_point;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
        settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
        let preled = TargetingEngine::default()
            .evaluate(&moving_frame, &settings, active())
            .aim
            .unwrap()
            .world_point;
        assert!(preled.x - snapshot.x > 3.0);

        settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
        settings.aimbot.targeting.prediction.projectile.radius = 0.0;
        settings.aimbot.targeting.wallcheck = true;
        let mut unverified_frame = base_frame.clone();
        unverified_frame.capabilities.trajectory = false;
        let unverified =
            TargetingEngine::default().evaluate(&unverified_frame, &settings, active());
        assert_eq!(
            unverified.drop_reason,
            Some(CombatDropReason::TrajectoryUnverified)
        );
    }

    #[test]
    fn auto_latency_uses_only_verified_network_model_and_fresh_ping() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3 {
                x: 16.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let frame = frame(2_000, vec![target]);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ClientEvaluated;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

        let client = TargetingEngine::default().evaluate(&frame, &settings, active());
        assert!((client.aim.unwrap().world_point.x - 0.32).abs() < 0.0001);
        assert_eq!(client.telemetry.network_ms, Some(20.0));

        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ServerRewind;
        let rewind = TargetingEngine::default().evaluate(&frame, &settings, active());
        assert_eq!(rewind.aim.unwrap().world_point.x, 0.0);
        assert_eq!(rewind.telemetry.network_ms, Some(0.0));

        settings.aimbot.targeting.prediction.network_model = UniversalNetworkModel::ClientEvaluated;
        let mut stale = frame.clone();
        stale.ping_timestamp_qpc = Some(Duration::from_millis(999));
        let stale_ping = TargetingEngine::default().evaluate(&stale, &settings, active());
        assert_eq!(stale_ping.aim.unwrap().world_point.x, 0.0);
        assert_eq!(stale_ping.telemetry.network_ms, Some(0.0));
    }

    #[test]
    fn degree_fov_is_resolution_independent() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut low = frame(1_000, vec![target.clone()]);
        low.bounds.width = 800;
        low.bounds.height = 600;
        low.anchor = Vec2 { x: 400.0, y: 300.0 };
        let mut high = frame(1_000, vec![target]);
        high.bounds.width = 3_840;
        high.bounds.height = 2_160;
        high.anchor = Vec2 {
            x: 1_920.0,
            y: 1_080.0,
        };
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.unit = UniversalFovUnit::Degrees;
        settings.aimbot.targeting.fov.radius = 6.0;

        let low_decision = TargetingEngine::default().evaluate(&low, &settings, active());
        let high_decision = TargetingEngine::default().evaluate(&high, &settings, active());

        assert_eq!(low_decision.target_key(), high_decision.target_key());
        assert_eq!(
            low_decision.telemetry.fov_metric,
            high_decision.telemetry.fov_metric
        );
    }

    #[test]
    fn each_fov_anchor_selects_from_its_own_screen_origin() {
        let near_crosshair = player(
            10,
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let near_cursor = player(
            20,
            1,
            Vec3 {
                x: 3.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut frame = frame(1_000, vec![near_cursor, near_crosshair]);
        frame.crosshair_anchor = Vec2 { x: 500.0, y: 500.0 };
        frame.cursor_anchor = Some(Vec2 { x: 650.0, y: 500.0 });
        frame.anchor = frame.cursor_anchor.unwrap();
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.radius = 500.0;

        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Crosshair;
        let crosshair = TargetingEngine::default().evaluate(&frame, &settings, active());
        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Cursor;
        let cursor = TargetingEngine::default().evaluate(&frame, &settings, active());
        settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Auto;
        let automatic = TargetingEngine::default().evaluate(&frame, &settings, active());

        assert_eq!(crosshair.target_key().unwrap().player_address, 10);
        assert_eq!(cursor.target_key().unwrap().player_address, 20);
        assert_eq!(automatic.target_key(), cursor.target_key());
        assert_eq!(cursor.telemetry.anchor_point, frame.cursor_anchor);
    }

    #[test]
    fn sticky_challenger_uses_margin_and_time_not_frame_count() {
        let first = player(
            10,
            1,
            Vec3 {
                x: 0.5,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let challenger = player(
            20,
            1,
            Vec3 {
                x: 0.1,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 500.0;
        let mut engine = TargetingEngine::default();
        let acquired = engine.evaluate(&frame(1_000, vec![first.clone()]), &settings, active());
        assert_eq!(acquired.target_key().unwrap().player_address, 10);

        for at_ms in [1_001, 1_004, 1_008, 1_016, 1_032, 1_064, 1_074] {
            let decision = engine.evaluate(
                &frame(at_ms, vec![first.clone(), challenger.clone()]),
                &settings,
                active(),
            );
            assert_eq!(decision.target_key().unwrap().player_address, 10);
        }
        let switched = engine.evaluate(&frame(1_076, vec![first, challenger]), &settings, active());
        assert_eq!(switched.target_key().unwrap().player_address, 20);
    }

    #[test]
    fn sticky_occlusion_counts_unique_visibility_samples() {
        let visible = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut hidden = visible.clone();
        hidden.visible = Some(false);
        hidden.part_visibility.insert("Head".to_string(), false);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.wallcheck = true;
        settings.aimbot.targeting.occlusion_break_ms = 50;
        let mut engine = TargetingEngine::default();

        engine.evaluate(&frame(1_000, vec![visible]), &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut first_hidden = frame(1_004, vec![hidden.clone()]);
        first_hidden.visibility_generation = 5;
        engine.evaluate(&first_hidden, &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut repeated_sample = frame(1_008, vec![hidden.clone()]);
        repeated_sample.visibility_generation = 5;
        engine.evaluate(&repeated_sample, &settings, active());
        assert!(engine.aim_state.target_lock.is_some());

        let mut second_sample = frame(1_012, vec![hidden]);
        second_sample.visibility_generation = 6;
        engine.evaluate(&second_sample, &settings, active());
        assert!(engine.aim_state.target_lock.is_none());
    }

    #[test]
    fn sticky_fov_break_timing_is_stable_across_refresh_rates() {
        let inside = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let outside = player(
            10,
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fov.radius = 20.0;
        settings.aimbot.targeting.fov.break_scale = 1.25;
        settings.aimbot.targeting.break_dwell_ms = 100;
        let mut observed = Vec::new();

        for rate in [60_u64, 144, 240, 479, 1_000] {
            let mut engine = TargetingEngine::default();
            engine.evaluate(&frame(1_000, vec![inside.clone()]), &settings, active());
            let step_ms = (1_000.0 / rate as f64).ceil() as u64;
            let mut elapsed = 0;
            loop {
                let mut current = frame(1_000 + elapsed, vec![outside.clone()]);
                current.render_interval = Duration::from_secs_f64(1.0 / rate as f64);
                current.control_interval = current.render_interval;
                engine.evaluate(&current, &settings, active());
                if engine.aim_state.target_lock.is_none() {
                    observed.push(elapsed);
                    break;
                }
                elapsed += step_ms;
                assert!(elapsed < 200);
            }
        }
        let minimum = observed.iter().copied().min().unwrap();
        let maximum = observed.iter().copied().max().unwrap();
        assert!(maximum - minimum <= 8, "break timing drift: {observed:?}");
    }

    #[test]
    fn dont_reacquire_waits_for_a_new_activation_epoch() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.dont_reacquire = true;
        let mut engine = TargetingEngine::default();
        let activation = active();

        engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
        engine.evaluate(&frame(1_004, Vec::new()), &settings, activation);
        let blocked = engine.evaluate(&frame(1_008, vec![target.clone()]), &settings, activation);
        assert!(blocked.aim.is_none());
        assert_eq!(
            engine.aim_state.lock_event,
            Some(CombatLockEvent::ReacquireBlocked)
        );

        let reacquired = engine.evaluate(
            &frame(1_012, vec![target]),
            &settings,
            ActivationState {
                activation_epoch: 2,
                ..activation
            },
        );
        assert!(reacquired.aim.is_some());
    }

    #[test]
    fn stale_or_skewed_frame_fails_closed() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut stale = frame(1_000, vec![target]);
        stale.world_timestamp_qpc = Duration::from_millis(900);

        let decision = TargetingEngine::default().evaluate(
            &stale,
            &UniversalCombatSettingsV2::default(),
            active(),
        );

        assert!(decision.aim.is_none());
        assert_eq!(decision.drop_reason, Some(CombatDropReason::WorldStale));
    }

    #[test]
    fn deterministic_tie_break_uses_player_key() {
        let high = player(
            20,
            2,
            Vec3 {
                x: 0.5,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let low = player(
            10,
            1,
            Vec3 {
                x: -0.5,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let frame = frame(1_000, vec![high, low]);

        let decision = TargetingEngine::default().evaluate(
            &frame,
            &UniversalCombatSettingsV2::default(),
            active(),
        );

        assert_eq!(decision.target_key().unwrap().player_address, 10);
    }

    #[test]
    fn alive_is_a_hard_gate_even_for_a_legacy_disabled_health_setting() {
        let mut dead = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        dead.health = 0.0;
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.health_check = false;

        let decision =
            TargetingEngine::default().evaluate(&frame(1_000, vec![dead]), &settings, active());

        assert!(decision.aim.is_none());
        assert_eq!(decision.drop_reason, Some(CombatDropReason::NoTarget));
    }

    #[test]
    fn every_target_priority_uses_its_declared_score() {
        let crosshair = player(
            10,
            1,
            Vec3 {
                x: 0.1,
                y: 0.0,
                z: 20.0,
            },
            Vec3::default(),
        );
        let close = player(
            20,
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 5.0,
            },
            Vec3::default(),
        );
        let mut low_health = player(
            30,
            1,
            Vec3 {
                x: 2.0,
                y: 0.0,
                z: 15.0,
            },
            Vec3::default(),
        );
        low_health.health = 10.0;
        let players = vec![crosshair, close, low_health];
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.weights = crate::settings::UniversalScoreWeights {
            fov: 0.0,
            distance: 1.0,
            health: 0.0,
        };

        for (priority, expected) in [
            (UniversalTargetPriority::ClosestToCrosshair, 10),
            (UniversalTargetPriority::ClosestDistance, 20),
            (UniversalTargetPriority::LowestHealth, 30),
            (UniversalTargetPriority::Composite, 20),
        ] {
            settings.aimbot.targeting.priority = priority;
            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, players.clone()),
                &settings,
                active(),
            );
            assert_eq!(decision.target_key().unwrap().player_address, expected);
        }
    }

    #[test]
    fn hit_part_methods_are_exact_visible_and_activation_locked() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        let mut target = player(
            10,
            1,
            Vec3 {
                x: 0.5,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        target.parts.insert(
            "Head".to_string(),
            Vec3 {
                x: 2.0,
                y: 0.0,
                z: 10.0,
            },
        );

        let mut missing = target.clone();
        missing.parts.remove("Head");
        let rejected =
            TargetingEngine::default().evaluate(&frame(1_000, vec![missing]), &settings, active());
        assert!(rejected.aim.is_none());

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
        let closest = TargetingEngine::default().evaluate(
            &frame(1_000, vec![target.clone()]),
            &settings,
            active(),
        );
        assert_eq!(
            closest.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestVisiblePart;
        target
            .part_visibility
            .insert("HumanoidRootPart".to_string(), false);
        target.part_visibility.insert("Head".to_string(), true);
        let visible = TargetingEngine::default().evaluate(
            &frame(1_000, vec![target.clone()]),
            &settings,
            active(),
        );
        assert_eq!(visible.aim.unwrap().part, UniversalAimPart::Head);

        settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::RandomLocked;
        let mut engine = TargetingEngine::default();
        let first = engine
            .evaluate(&frame(1_000, vec![target.clone()]), &settings, active())
            .aim
            .unwrap()
            .part;
        let second = engine
            .evaluate(&frame(1_004, vec![target]), &settings, active())
            .aim
            .unwrap()
            .part;
        assert_eq!(first, second);
    }

    #[test]
    fn fixed_parts_accept_r6_aliases_without_changing_the_logical_part() {
        let mut target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        target.parts.insert(
            "Torso".to_string(),
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
        );
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::UpperTorso;

        let decision =
            TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());

        assert_eq!(decision.aim.unwrap().part, UniversalAimPart::UpperTorso);
    }

    #[test]
    fn exponential_smoothing_is_refresh_rate_invariant() {
        let error = 20.0;
        let once = smooth_scalar(
            error,
            Duration::from_millis(16),
            UniversalSmoothingMethod::Exponential,
            90.0,
            720.0,
        );
        let mut remaining = error;
        for _ in 0..4 {
            remaining -= smooth_scalar(
                remaining,
                Duration::from_millis(4),
                UniversalSmoothingMethod::Exponential,
                90.0,
                720.0,
            );
        }

        assert!((once - (error - remaining)).abs() < 0.0001);
    }

    #[test]
    fn every_smoothing_contract_is_stable_from_sixty_to_one_thousand_hertz() {
        let rates = [60u32, 144, 240, 479, 1_000];
        let mut exponential_results = Vec::new();
        let mut spring_results = Vec::new();
        let mut constant_results = Vec::new();
        for rate in rates {
            let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
            assert_eq!(
                smooth_scalar(20.0, interval, UniversalSmoothingMethod::Snap, 90.0, 720.0,),
                20.0
            );

            let mut exponential_error = 20.0;
            let mut spring_error = 20.0;
            let mut spring_velocity = 0.0;
            let mut constant_error = 1_000.0;
            for _ in 0..rate {
                exponential_error -= smooth_scalar(
                    exponential_error,
                    interval,
                    UniversalSmoothingMethod::Exponential,
                    90.0,
                    720.0,
                );
                let spring_step =
                    critical_spring_step(spring_error, &mut spring_velocity, interval, 90.0);
                assert!(spring_step.signum() == spring_error.signum() || spring_step == 0.0);
                assert!(spring_step.abs() <= spring_error.abs());
                spring_error -= spring_step;
                constant_error -= smooth_scalar(
                    constant_error,
                    interval,
                    UniversalSmoothingMethod::ConstantRate,
                    90.0,
                    720.0,
                );
            }
            exponential_results.push(20.0 - exponential_error);
            spring_results.push(20.0 - spring_error);
            constant_results.push(1_000.0 - constant_error);
        }
        for results in [exponential_results, spring_results, constant_results] {
            let minimum = results.iter().copied().fold(f32::INFINITY, f32::min);
            let maximum = results.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            assert!(maximum - minimum < 0.05, "refresh-rate drift: {results:?}");
        }
    }

    #[test]
    fn precise_trigger_shape_uses_part_rotation() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut straight = frame(1_000, vec![target.clone()]);
        straight.anchor = Vec2 { x: 540.0, y: 500.0 };
        let straight_hit = predicted_shape_test(
            &straight.players[0],
            UniversalAimPart::Head,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            &straight,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            straight.anchor,
            1.0,
            0.0,
        )
        .unwrap();
        assert!(straight_hit.contains);
        assert!(!straight_hit.approximate);

        let mut rotated_target = target;
        rotated_target.part_rotations.insert(
            "Head".to_string(),
            Mat3 {
                data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            },
        );
        let mut rotated = frame(1_000, vec![rotated_target]);
        rotated.anchor = straight.anchor;
        let rotated_hit = predicted_shape_test(
            &rotated.players[0],
            UniversalAimPart::Head,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            &rotated,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            rotated.anchor,
            1.0,
            0.0,
        )
        .unwrap();
        assert!(!rotated_hit.contains);
        assert!(!rotated_hit.approximate);
    }

    #[test]
    fn projected_obb_rejects_empty_corners_of_its_screen_aabb() {
        let mut target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        target.part_rotations.insert(
            "Head".to_string(),
            Mat3 {
                data: [
                    diagonal, -diagonal, 0.0, diagonal, diagonal, 0.0, 0.0, 0.0, 1.0,
                ],
            },
        );
        let mut frame = frame(1_000, vec![target]);
        let shape = projected_part_bounds(
            &frame.players[0],
            "Head",
            frame.players[0].parts["Head"],
            &frame,
            1.0,
            UniversalTriggerPrecision::PreciseOnly,
        )
        .unwrap();
        frame.anchor = shape.minimum;

        let tested = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            frame.anchor,
            1.0,
            0.0,
        )
        .unwrap();

        assert!(shape.hull_len >= 4);
        assert!(!tested.contains);
        assert!(
            screen_distance(
                frame.anchor,
                closest_point_on_projected_shape(frame.anchor, &shape).unwrap()
            ) > 1.0
        );
    }

    #[test]
    fn trigger_precision_fails_closed_or_marks_fallback() {
        let mut target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        target.part_rotations.clear();
        let frame = frame(1_000, vec![target]);
        let strict = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::PreciseOnly,
            frame.anchor,
            1.0,
            0.0,
        );
        let fallback = predicted_shape_test(
            &frame.players[0],
            UniversalAimPart::Head,
            frame.players[0].parts["Head"],
            &frame,
            UniversalTriggerHitTest::SelectedPart,
            UniversalTriggerPrecision::AllowApproximate,
            frame.anchor,
            1.0,
            0.0,
        )
        .unwrap();

        assert!(strict.is_none());
        assert!(fallback.contains);
        assert!(fallback.approximate);
        assert!(!has_precise_parts(&frame.players));
    }

    #[test]
    fn telemetry_exposes_the_predicted_selected_shape() {
        let frame = frame(
            1_000,
            vec![player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            )],
        );

        let decision = TargetingEngine::default().evaluate(
            &frame,
            &UniversalCombatSettingsV2::default(),
            active(),
        );

        let minimum = decision.telemetry.selected_shape_min.unwrap();
        let maximum = decision.telemetry.selected_shape_max.unwrap();
        assert!(minimum.x < maximum.x);
        assert!(minimum.y < maximum.y);
        assert!(decision.telemetry.selected_shape_points.len() >= 4);
        assert!(!decision.telemetry.approximate_shape);
    }

    #[test]
    fn trigger_fov_uses_the_closest_point_on_the_current_shape() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 1.2,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let mut settings = UniversalCombatSettingsV2::default();
        settings.trigger.targeting.fov.radius = 20.0;
        let mut activation = active();
        activation.aimbot_active = false;
        activation.trigger_active = true;

        let decision =
            TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, activation);

        assert_eq!(decision.telemetry.target_player_address, Some(10));
        assert!(decision.telemetry.fov_metric.unwrap() <= 20.0);
    }

    #[test]
    fn air_override_survives_apex_and_exits_after_stable_landing() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
        settings.aimbot.targeting.air_part_enabled = true;
        settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
        let mut engine = TargetingEngine::default();

        let jumping = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3 {
                x: 0.0,
                y: 7.0,
                z: 0.0,
            },
        );
        let airborne = engine.evaluate(&frame(1_000, vec![jumping]), &settings, active());
        assert_eq!(
            airborne.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        let apex = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let apex_decision = engine.evaluate(&frame(1_050, vec![apex]), &settings, active());
        assert_eq!(
            apex_decision.aim.unwrap().part,
            UniversalAimPart::HumanoidRootPart
        );

        for at_ms in [1_100, 1_199] {
            let landing = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let decision = engine.evaluate(&frame(at_ms, vec![landing]), &settings, active());
            assert_eq!(
                decision.aim.unwrap().part,
                UniversalAimPart::HumanoidRootPart
            );
        }
        let landed = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let grounded = engine.evaluate(&frame(1_200, vec![landed]), &settings, active());
        assert_eq!(grounded.aim.unwrap().part, UniversalAimPart::Head);
    }

    #[test]
    fn adapter_grounded_state_overrides_velocity_fallback() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
        settings.aimbot.targeting.air_part_enabled = true;
        settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
        let mut target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3 {
                x: 0.0,
                y: 100.0,
                z: 0.0,
            },
        );
        target.grounded = Some(true);

        let decision =
            TargetingEngine::default().evaluate(&frame(1_000, vec![target]), &settings, active());

        assert_eq!(decision.aim.unwrap().part, UniversalAimPart::Head);
    }

    #[test]
    fn trigger_phase_advances_only_after_trigger_dispatch_receipt() {
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );
        let frame = frame(1_000, vec![target]);
        let settings = UniversalCombatSettingsV2::default();
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            trigger_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();

        let ready = engine.evaluate(&frame, &settings, activation);
        assert_eq!(
            ready.telemetry.trigger_phase,
            Some(UniversalTriggerPhase::Ready)
        );
        assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);
        engine.record_dispatch(&ready, Some(CombatInputOwner::PhysicalReplay), true, 0.1);
        assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Ready);
        engine.record_dispatch(&ready, Some(CombatInputOwner::Trigger), true, 0.1);
        assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Fired);

        let mut release_frame = frame.clone();
        release_frame.frame_id = 2;
        release_frame.world_sequence = 2;
        release_frame.timestamp_qpc = Duration::from_millis(1_004);
        release_frame.world_timestamp_qpc = release_frame.timestamp_qpc;
        release_frame.viewport_timestamp_qpc = release_frame.timestamp_qpc;
        release_frame.visibility_timestamp_qpc = release_frame.timestamp_qpc;
        let release = engine.evaluate(&release_frame, &settings, activation);
        assert_eq!(release.trigger.unwrap().action, TriggerAction::Release);
        engine.record_dispatch(&release, Some(CombatInputOwner::Trigger), true, 0.1);
        assert_eq!(
            engine.trigger_runtime.phase,
            UniversalTriggerPhase::Cooldown
        );
    }

    #[test]
    fn trigger_dwell_restarts_when_the_projected_shape_changes() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.trigger.delay_min_ms = 100;
        settings.trigger.delay_max_ms = 100;
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            trigger_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();
        let target = player(
            10,
            1,
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 10.0,
            },
            Vec3::default(),
        );

        let first = engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
        assert!(first.trigger.is_none());
        assert_eq!(engine.trigger_phase(), UniversalTriggerPhase::Dwelling);

        let mut changed = target;
        changed.part_sizes.insert(
            "Head".to_string(),
            Vec3 {
                x: 2.5,
                y: 1.0,
                z: 1.0,
            },
        );
        let changed_frame =
            engine.evaluate(&frame(1_050, vec![changed.clone()]), &settings, activation);
        assert!(changed_frame.trigger.is_none());

        let too_soon = engine.evaluate(&frame(1_101, vec![changed.clone()]), &settings, activation);
        assert!(too_soon.trigger.is_none());
        let ready = engine.evaluate(&frame(1_151, vec![changed]), &settings, activation);
        assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);
    }

    #[test]
    fn random_trigger_delay_is_bounded_and_seeded_per_acquisition() {
        let settings = crate::settings::UniversalTriggerSettings {
            delay_mode: UniversalTriggerDelayMode::RandomRange,
            delay_min_ms: 20,
            delay_max_ms: 80,
            ..Default::default()
        };
        let key = PlayerKey {
            player_address: 10,
            generation: 3,
        };
        let first = trigger_delay_ms(&settings, key, 9, 1);
        let repeated = trigger_delay_ms(&settings, key, 9, 1);
        let second = trigger_delay_ms(&settings, key, 9, 2);

        assert_eq!(first, repeated);
        assert!((20..=80).contains(&first));
        assert!((20..=80).contains(&second));
        assert_ne!(first, second);
    }

    #[test]
    fn hot_path_budget_for_thirty_two_players_and_eighteen_parts() {
        const PARTS: [&str; 18] = [
            "Head",
            "HumanoidRootPart",
            "UpperTorso",
            "LowerTorso",
            "LeftUpperArm",
            "LeftLowerArm",
            "LeftHand",
            "RightUpperArm",
            "RightLowerArm",
            "RightHand",
            "LeftUpperLeg",
            "LeftLowerLeg",
            "LeftFoot",
            "RightUpperLeg",
            "RightLowerLeg",
            "RightFoot",
            "Torso",
            "Left Arm",
        ];

        let players = (0..32usize)
            .map(|index| {
                let position = Vec3 {
                    x: (index as f32 - 15.5) * 0.12,
                    y: 0.0,
                    z: 30.0 + index as f32 * 0.05,
                };
                let mut target = player(10_000 + index * 1_000, 1, position, Vec3::default());
                for (part_index, name) in PARTS.iter().enumerate() {
                    let part_position = Vec3 {
                        x: position.x + (part_index % 3) as f32 * 0.04,
                        y: position.y + part_index as f32 * 0.07,
                        z: position.z,
                    };
                    target.parts.insert((*name).to_string(), part_position);
                    target
                        .part_addresses
                        .insert((*name).to_string(), target.address + 100 + part_index);
                    target.part_sizes.insert(
                        (*name).to_string(),
                        Vec3 {
                            x: 1.0,
                            y: 1.0,
                            z: 1.0,
                        },
                    );
                    target
                        .part_rotations
                        .insert((*name).to_string(), identity_rotation());
                    target.part_visibility.insert((*name).to_string(), true);
                }
                target
            })
            .collect::<Vec<_>>();
        let mut frame = frame(1_000, players);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.wallcheck = false;
        settings.silent.targeting.sticky = false;
        settings.silent.targeting.fov.gate_enabled = false;
        settings.silent.targeting.wallcheck = false;
        settings.trigger.targeting.sticky = false;
        settings.trigger.targeting.fov.gate_enabled = false;
        settings.trigger.targeting.wallcheck = false;
        settings.trigger.hit_test = UniversalTriggerHitTest::WholeAvatar;
        settings.trigger.precision = UniversalTriggerPrecision::PreciseOnly;
        settings.trigger.delay_min_ms = 1_000;
        settings.trigger.delay_max_ms = 1_000;
        let activation = ActivationState {
            focused: true,
            authenticated: true,
            input_allowed: true,
            aimbot_active: true,
            trigger_active: true,
            silent_active: true,
            activation_epoch: 1,
            ..Default::default()
        };
        let mut engine = TargetingEngine::default();

        let mut samples = Vec::with_capacity(2_000);
        for index in 0..2_128u64 {
            let now = Duration::from_micros(1_000_000 + index * 2_088);
            frame.frame_id = index + 1;
            frame.world_sequence = index + 1;
            frame.timestamp_qpc = now;
            frame.world_timestamp_qpc = now;
            frame.viewport_timestamp_qpc = now;
            frame.visibility_timestamp_qpc = now;
            frame.visibility_generation = index + 1;
            let started = std::time::Instant::now();
            let decision = engine.evaluate(&frame, &settings, activation);
            std::hint::black_box(decision);
            if index >= 128 {
                samples.push(started.elapsed().as_secs_f64() * 1_000.0);
            }
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[samples.len() * 95 / 100];
        let p99 = samples[samples.len() * 99 / 100];
        let maximum = *samples.last().unwrap();
        let p95_budget = 0.5;
        let p99_budget = 1.0;

        eprintln!("combat hot path: p95={p95:.3}ms p99={p99:.3}ms max={maximum:.3}ms");
        assert!(
            p95 <= p95_budget,
            "p95 {p95:.3} ms exceeded {p95_budget} ms"
        );
        assert!(
            p99 <= p99_budget,
            "p99 {p99:.3} ms exceeded {p99_budget} ms"
        );
        assert!(p99 < 16.0, "p99 {p99:.3} ms exposed a cadence plateau");
    }

    #[test]
    fn one_hundred_thousand_extreme_frames_never_emit_non_finite_output() {
        let mut settings = UniversalCombatSettingsV2::default();
        settings.aimbot.targeting.sticky = false;
        settings.aimbot.targeting.fov.gate_enabled = false;
        settings.aimbot.targeting.range = 2_000_000.0;
        settings.aimbot.targeting.prediction.enabled = true;
        settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
        settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
        let mut engine = TargetingEngine::default();
        let mut seed = 0xA70C_1C5E_D15C_A11Eu64;

        for index in 0..100_000u64 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let signed = |bits: u64, scale: f32| {
                let unit = ((bits >> 16) as u32) as f32 / u32::MAX as f32;
                (unit * 2.0 - 1.0) * scale
            };
            let position = Vec3 {
                x: signed(seed, 1_000_000.0),
                y: signed(seed.rotate_left(21), 1_000_000.0),
                z: 1.0 + signed(seed.rotate_left(42), 999_999.0).abs(),
            };
            let velocity = Vec3 {
                x: signed(seed.rotate_left(7), 300.0),
                y: signed(seed.rotate_left(29), 300.0),
                z: signed(seed.rotate_left(51), 300.0),
            };
            let at_ms = 1_000 + index.saturating_mul(2);
            let mut generated = frame(at_ms, vec![player(10, 1, position, velocity)]);
            generated.world_sequence = index + 1;
            generated.frame_id = index + 1;
            let decision = engine.evaluate(&generated, &settings, active());
            if let Some(aim) = decision.aim {
                assert!(finite_vec3(aim.world_point));
                assert!(finite_vec2(aim.screen_point));
            }
            for value in [
                decision.telemetry.fov_metric,
                decision.telemetry.capture_age_ms,
                decision.telemetry.dispatch_ms,
                decision.telemetry.network_ms,
                decision.telemetry.effective_lead_ms,
                decision.telemetry.motion_confidence,
            ]
            .into_iter()
            .flatten()
            {
                assert!(value.is_finite());
            }
        }
    }
}
