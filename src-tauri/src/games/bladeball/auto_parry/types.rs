use super::*;
use crate::shared::timing::__FAST_HEARTBEAT_INTERVAL;

pub(crate) const __CACHE_VALIDATION: Duration = Duration::from_millis(250);
pub(crate) const __TARGET_ATTRIBUTE_REFRESH: Duration = __FAST_HEARTBEAT_INTERVAL;
pub(crate) const __OTHER_TARGET_SCAN: Duration = Duration::from_millis(16);
pub(crate) const __PLAYER_RECOVERY_SCAN: Duration = Duration::from_millis(8);
pub(crate) const __BALL_GAP_REARM: Duration = Duration::from_millis(80);
pub(crate) const __INPUT_HOLD: Duration = Duration::from_millis(16);
pub(crate) const __DUPLICATE_GUARD: Duration = Duration::from_millis(6);
pub(crate) const __COOLDOWN_GUARD: Duration = Duration::from_millis(12);
pub(crate) const __COOLDOWN_CACHE_VALIDATION: Duration = Duration::from_millis(250);
pub(crate) const __EXTERNAL2_COOLDOWN_THRESHOLD: f32 = 0.4;
pub(crate) const __EXTERNAL2_ABILITY_KEY: u16 = 0x51;
pub(crate) const __EXTERNAL2_BOUNTY_IMAGE: &str = "rbxassetid://17676181458";
pub(crate) const __EXTERNAL2_PHYSICAL_REARM_DELAY: Duration = Duration::from_millis(40);
pub(crate) const __EXTERNAL2_REARM_DELAY: Duration = Duration::from_secs(1);
pub(crate) const __EXTERNAL2_ACK_DELAY_MS: u16 = 35;
pub(crate) const __EXTERNAL2_RECOVERY_DEADLINE_MS: f32 = 170.0;
pub(crate) const __CLASH_WINDOW: Duration = Duration::from_millis(650);
pub(crate) const __SIGNAL_SCAN: Duration = Duration::from_millis(16);
pub(crate) const __VELOCITY_SCAN: Duration = Duration::from_millis(16);
pub(crate) const __RESTORE_DELAY: Duration = Duration::from_millis(35);
pub(crate) const __MAX_STALE_OBSERVATION_MS: f32 = 120.0;
pub(crate) const __MAX_LAG_STALE_OBSERVATION_MS: f32 = 180.0;
pub(crate) const __LAG_REPLICATION_MIN_MS: f32 = 35.0;
pub(crate) const __LAG_REPLICATION_MAX_MS: f32 = 200.0;
pub(crate) const __COMMAND_PROJECTION_LIMIT: Duration = Duration::from_millis(120);
pub(crate) const __FALLBACK_PLAYER_RADIUS: f32 = 6.0;
pub(crate) const __FALLBACK_BALL_RADIUS: f32 = 1.5;
pub(crate) const __MAX_BALL_COLLISION_RADIUS: f32 = 3.0;
pub(crate) const __SERVER_ACCEPTANCE_MS: f32 = 16.67;
pub(crate) const __MAX_COMMAND_SPEED: f32 = 10_000.0;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BallTelemetryDto {
    pub ball_id: Option<String>,
    pub ball_name: Option<String>,
    pub target: Option<String>,
    pub target_state: String,
    pub local_player: Option<String>,
    pub real_ball: bool,
    pub local_target: bool,
    pub local_alive: bool,
    pub snapshot_consistent: bool,
    pub clash_ready: bool,
    pub block_cooldown_active: bool,
    pub cooldown_rescue_available: bool,
    pub cooldown_rescue_sent: bool,
    pub position: Option<Vec3>,
    pub velocity: Option<Vec3>,
    pub speed: Option<f32>,
    pub command_velocity: Option<Vec3>,
    pub command_speed: Option<f32>,
    pub command_velocity_valid: bool,
    pub derived_speed: Option<f32>,
    pub reported_velocity_trusted: bool,
    pub distance: Option<f32>,
    pub time_to_impact_ms: Option<f32>,
    pub conservative_tti_ms: Option<f32>,
    pub approach_dot: Option<f32>,
    pub curve_score: Option<f32>,
    pub predicted_miss: Option<f32>,
    pub stable_speed: Option<f32>,
    pub closing_speed: Option<f32>,
    pub trigger_distance: Option<f32>,
    pub hard_trigger_distance: Option<f32>,
    pub observation_age_ms: Option<f32>,
    pub replication_interval_ms: Option<f32>,
    pub lag_ball_compensated: bool,
    pub motion_confidence: Option<f32>,
    pub required_lead_ms: Option<f32>,
    pub preferred_lead_ms: Option<f32>,
    pub context_cushion_ms: Option<f32>,
    pub timing_pressure: Option<f32>,
    pub preferred_extra_distance: Option<f32>,
    pub stationary_fallback: bool,
    pub timing_reason: String,
    pub geometry_mode: String,
    pub pass_phase: String,
    pub humanizer_offset_studs: Option<f32>,
    pub action_sequence: Option<u64>,
    pub swept_contact: bool,
    pub pass_generation: u64,
    pub would_fire: bool,
    pub decision: String,
    pub ping_ms: Option<f32>,
    pub accuracy_roll: Option<u8>,
    pub accuracy_chance: Option<u8>,
    pub last_input_result: Option<String>,
    pub auto_curve_active: bool,
    pub curve_multiplier: Option<f32>,
    pub input_ack_state: String,
    pub input_retry_count: u8,
    pub singularity_active: bool,
    pub dribble_active: bool,
    pub bounty_active: bool,
    pub aerodynamic_slash_active: bool,
    pub telekinesis_active: bool,
    pub freeze_active: bool,
    pub martyrdom_active: bool,
    pub phantom_active: bool,
    pub pulse_active: bool,
    pub updated_at_ms: u64,
}

impl Default for BallTelemetryDto {
    fn default() -> Self {
        Self {
            ball_id: None,
            ball_name: None,
            target: None,
            target_state: "unknown".to_string(),
            local_player: None,
            real_ball: false,
            local_target: false,
            local_alive: false,
            snapshot_consistent: false,
            clash_ready: false,
            block_cooldown_active: false,
            cooldown_rescue_available: false,
            cooldown_rescue_sent: false,
            position: None,
            velocity: None,
            speed: None,
            command_velocity: None,
            command_speed: None,
            command_velocity_valid: false,
            derived_speed: None,
            reported_velocity_trusted: false,
            distance: None,
            time_to_impact_ms: None,
            conservative_tti_ms: None,
            approach_dot: None,
            curve_score: None,
            predicted_miss: None,
            stable_speed: None,
            closing_speed: None,
            trigger_distance: None,
            hard_trigger_distance: None,
            observation_age_ms: None,
            replication_interval_ms: None,
            lag_ball_compensated: false,
            motion_confidence: None,
            required_lead_ms: None,
            preferred_lead_ms: None,
            context_cushion_ms: None,
            timing_pressure: None,
            preferred_extra_distance: None,
            stationary_fallback: false,
            timing_reason: "none".to_string(),
            geometry_mode: "none".to_string(),
            pass_phase: PassPhase::Searching.as_str().to_string(),
            humanizer_offset_studs: None,
            action_sequence: None,
            swept_contact: false,
            pass_generation: 0,
            would_fire: false,
            decision: "no_ball".to_string(),
            ping_ms: None,
            accuracy_roll: None,
            accuracy_chance: None,
            last_input_result: None,
            auto_curve_active: false,
            curve_multiplier: None,
            input_ack_state: InputAckState::Idle.as_str().to_string(),
            input_retry_count: 0,
            singularity_active: false,
            dribble_active: false,
            bounty_active: false,
            aerodynamic_slash_active: false,
            telekinesis_active: false,
            freeze_active: false,
            martyrdom_active: false,
            phantom_active: false,
            pulse_active: false,
            updated_at_ms: unix_ms(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FeatureActivity {
    pub auto_parry: bool,
    pub humanizer: bool,
    pub auto_curve: bool,
    pub external2_mode: bool,
    pub randomized_curve_multiplier: bool,
    pub cooldown_protection: bool,
    pub scan_special_signals: bool,
    pub closest_player_distance: Option<f32>,
    pub input_allowed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassPhase {
    Searching,
    Tracking,
    Armed,
    Committed,
    OutboundProof,
    Failed,
}

impl PassPhase {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Searching => "searching",
            Self::Tracking => "tracking",
            Self::Armed => "armed",
            Self::Committed => "committed",
            Self::OutboundProof => "outbound_proof",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InputAckState {
    #[default]
    Idle,
    PendingPrimary,
    RetryReady,
    PendingRetry,
    Acknowledged,
    Exhausted,
    Cancelled,
}

impl InputAckState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::PendingPrimary => "input_unconfirmed",
            Self::RetryReady => "input_retry_ready",
            Self::PendingRetry => "input_retry_fired",
            Self::Acknowledged => "input_acknowledged",
            Self::Exhausted => "input_retry_exhausted",
            Self::Cancelled => "input_recovery_cancelled",
        }
    }

    pub(crate) fn blocks_spam(self) -> bool {
        matches!(
            self,
            Self::PendingPrimary
                | Self::RetryReady
                | Self::PendingRetry
                | Self::Exhausted
                | Self::Cancelled
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) struct BallState {
    pub(crate) address: usize,
    pub(crate) name: String,
    pub(crate) target: String,
    pub(crate) position: Vec3,
    pub(crate) reported_velocity: Vec3,
    pub(crate) command_velocity: Option<Vec3>,
    pub(crate) radius: f32,
    pub(crate) snapshot_consistent: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PlayerState {
    pub(crate) name: String,
    pub(crate) model: usize,
    pub(crate) alive: bool,
    pub(crate) position: Option<Vec3>,
    pub(crate) collider_size: Option<Vec3>,
    pub(crate) collider_rotation: Option<Mat3>,
    pub(crate) fallback_radius: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SpecialSignals {
    pub(crate) singularity: bool,
    pub(crate) dribble: bool,
    pub(crate) bounty: bool,
    pub(crate) aerodynamic_slash: bool,
    pub(crate) telekinesis: bool,
    pub(crate) freeze: bool,
    pub(crate) martyrdom: bool,
    pub(crate) phantom: bool,
    pub(crate) pulse: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SignalCache {
    pub(crate) model: usize,
    pub(crate) ball: usize,
    pub(crate) scanned_at: Instant,
    pub(crate) signals: SpecialSignals,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedBall {
    pub(crate) folder: usize,
    pub(crate) address: usize,
    pub(crate) primitive: usize,
    pub(crate) real_attribute: Option<usize>,
    pub(crate) highlighted_attribute: Option<usize>,
    pub(crate) target_attribute: Option<usize>,
    pub(crate) target_resolved_at: Instant,
    pub(crate) linear_velocity: Option<usize>,
    pub(crate) linear_velocity_scanned_at: Instant,
    pub(crate) name: String,
    pub(crate) radius: f32,
    pub(crate) validated_at: Instant,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedPlayer {
    pub(crate) local_player: usize,
    pub(crate) model: usize,
    pub(crate) alive_parent: Option<usize>,
    pub(crate) name: String,
    pub(crate) root_primitive: Option<usize>,
    pub(crate) parry_primitive: Option<usize>,
    pub(crate) collider_size: Option<Vec3>,
    pub(crate) validated_at: Instant,
}

#[derive(Default)]
pub(crate) struct ReadCache {
    pub(crate) workspace: usize,
    pub(crate) balls_folder: Option<usize>,
    pub(crate) alive_folder: Option<usize>,
    pub(crate) ball: Option<CachedBall>,
    pub(crate) player: Option<CachedPlayer>,
    pub(crate) last_ball_scan: Option<Instant>,
    pub(crate) last_player_scan: Option<Instant>,
    pub(crate) signals: Option<SignalCache>,
}

#[derive(Default)]
pub(crate) struct CooldownCache {
    pub(crate) local_player: usize,
    pub(crate) gradient: Option<usize>,
    pub(crate) rescue_allowed: bool,
    pub(crate) resolved_at: Option<Instant>,
}

impl CooldownCache {
    pub(crate) fn read(
        &mut self,
        process: &dyn ProcessIo,
        local_player: usize,
        now: Instant,
    ) -> (bool, bool) {
        let stale = self.resolved_at.is_none_or(|resolved| {
            now.checked_duration_since(resolved)
                .is_some_and(|elapsed| elapsed >= __COOLDOWN_CACHE_VALIDATION)
        });
        if self.local_player != local_player || self.gradient.is_none() || stale {
            self.local_player = local_player;
            self.gradient = find_block_gradient(process, local_player);
            self.rescue_allowed = external2_q_rescue_allowed(
                find_active_ability_image(process, local_player).as_deref(),
            );
            self.resolved_at = Some(now);
        }
        let Some(gradient) = self.gradient else {
            return (false, self.rescue_allowed);
        };
        let component = read_value::<f32>(
            process,
            gradient + offsets::ui_gradient::OFFSET + size_of::<f32>(),
        )
        .ok()
        .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value));
        let Some(component) = component else {
            self.gradient = None;
            return (false, self.rescue_allowed);
        };
        (external2_cooldown_active(component), self.rescue_allowed)
    }
}

#[path = "types_helpers.rs"]
mod type_helpers;
pub(crate) use type_helpers::*;
