use super::*;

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

    pub(super) fn dropped(frame_id: u64, reason: CombatDropReason) -> Self {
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
