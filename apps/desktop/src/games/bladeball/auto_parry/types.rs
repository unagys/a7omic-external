#![allow(non_upper_case_globals)]

use super::*;
use crate::shared::timing::__fast_heartbeat_interval;

pub(crate) const cache_validation: Duration = Duration::from_millis(250);
pub(crate) const target_attribute_refresh: Duration = __fast_heartbeat_interval;
pub(crate) const other_target_scan: Duration = Duration::from_millis(16);
pub(crate) const player_recovery_scan: Duration = Duration::from_millis(8);
pub(crate) const ball_gap_reset: Duration = Duration::from_millis(80);
pub(crate) const primary_hold: Duration = Duration::from_millis(24);
pub(crate) const duplicate_guard: Duration = Duration::from_millis(6);
pub(crate) const cooldown_guard: Duration = Duration::from_millis(12);
pub(crate) const cooldown_cache_validation: Duration = Duration::from_millis(250);
pub(crate) const external2_cooldown_threshold: f32 = 0.5;
pub(crate) const external2_bounty_image: &str = "rbxassetid://17676181458";
pub(crate) const external2_ack_delay_ms: u16 = 60;
pub(crate) const external2_recovery_deadline_ms: f32 = 45.0;
pub(crate) const clash_window: Duration = Duration::from_millis(650);
pub(crate) const outbound_overlap_window: Duration = Duration::from_millis(240);
pub(crate) const signal_scan: Duration = Duration::from_millis(50);
pub(crate) const aerodynamic_scan: Duration = Duration::from_millis(100);
pub(crate) const aerodynamic_active_limit: Duration = Duration::from_nanos(1_000_999_999);
pub(crate) const aerodynamic_recovery: Duration = Duration::from_millis(2_500);
pub(crate) const aerodynamic_extra_seconds: f64 = 0.314_159;
pub(crate) const velocity_scan: Duration = Duration::from_millis(16);
pub(crate) const restore_delay: Duration = Duration::from_millis(35);
pub(crate) const restore_duration: Duration = Duration::from_millis(85);
pub(crate) const restore_max_wait: Duration = Duration::from_millis(140);
pub(crate) const slashes_fury_return_extra_lead: f32 = 0.035;
pub(crate) const max_stale_observation_ms: f32 = 120.0;
pub(crate) const max_lag_stale_observation_ms: f32 = 180.0;
pub(crate) const lag_replication_min_ms: f32 = 35.0;
pub(crate) const lag_replication_max_ms: f32 = 200.0;
pub(crate) const command_projection_limit: Duration = Duration::from_millis(120);
pub(crate) const fallback_player_radius: f32 = 6.0;
pub(crate) const fallback_ball_radius: f32 = 1.5;
pub(crate) const max_ball_collision_radius: f32 = 3.0;
pub(crate) const server_acceptance_ms: f32 = 16.67;
pub(crate) const input_hook_reserve_ms: f32 = 8.0;
pub(crate) const max_command_speed: f32 = 10_000.0;

#[path = "telemetry.rs"]
mod telemetry;
pub use telemetry::{BallTelemetryDto, DecisionTimings};

#[derive(Clone, Copy, Debug, Default)]
pub struct FeatureActivity {
    pub assist: bool,
    pub cue_advance_ms: u16,
    pub auto_parry: bool,
    pub humanizer: bool,
    pub auto_curve: bool,
    pub slashes_fury: bool,
    pub external2_mode: bool,
    pub randomized_curve_multiplier: bool,
    pub cooldown_protection: bool,
    pub aerodynamic_slash_detection: bool,
    pub freeze_detection: bool,
    pub telekinesis_detection: bool,
    pub bounty_detection: bool,
    pub martyrdom_detection: bool,
    pub anti_phantom: bool,
    pub singularity_detection: bool,
    pub pulse_detection: bool,
    pub pulse_model: Option<usize>,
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
    PendingRescue,
    RetryReady,
    PendingRetry,
    Acknowledged,
    Exhausted,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CooldownState {
    #[default]
    Unknown,
    Inactive,
    Active,
}

impl CooldownState {
    pub(crate) fn known(self) -> bool {

        self != Self::Unknown

    }

    pub(crate) fn active(self) -> bool {

        self == Self::Active

    }
}

impl InputAckState {
    pub(crate) fn as_str(self) -> &'static str {

        match self {

            Self::Idle => "idle",
            Self::PendingPrimary => "input_unconfirmed",
            Self::PendingRescue => "cooldown_q_pending",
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
                | Self::PendingRescue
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
    pub(crate) from: Option<String>,
    pub(crate) position: Vec3,
    pub(crate) reported_velocity: Vec3,
    pub(crate) reported_velocity_valid: bool,
    pub(crate) command_velocity: Option<Vec3>,
    pub(crate) radius: f32,
    pub(crate) snapshot_consistent: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PreclickContext<'a> {
    pub(crate) target: &'a str,
    pub(crate) opponent_position: Option<Vec3>,
    pub(crate) minimum_speed: f32,
    pub(crate) max_distance: f32,
    pub(crate) max_opponent_distance: f32,
    pub(crate) opponent_distance: f32,
    pub(crate) window_ms: f32,
    pub(crate) pair_preclick: bool,
    pub(crate) turn_age_ms: f32,
    pub(crate) repeat: bool,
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
    pub(crate) workspace: usize,
    pub(crate) model: usize,
    pub(crate) ball: usize,
    pub(crate) aerodynamic_enabled: bool,
    pub(crate) singularity_enabled: bool,
    pub(crate) phantom_enabled: bool,
    pub(crate) pulse_enabled: bool,
    pub(crate) pulse_model: Option<usize>,
    pub(crate) scanned_at: Instant,
    pub(crate) signals: SpecialSignals,
}

#[derive(Debug, Default)]
pub(crate) struct CachedChild {
    pub(crate) parent: usize,
    pub(crate) address: Option<usize>,
    pub(crate) checked_at: Option<Instant>,
}

#[derive(Debug, Default)]
pub(crate) struct PhantomCache {
    pub(crate) runtime: usize,
    pub(crate) markers: Vec<(usize, usize)>,
    pub(crate) discovered_at: Option<Instant>,
}

#[derive(Debug, Default)]
pub(crate) struct AerodynamicState {
    pub(crate) ball: usize,
    pub(crate) checked_at: Option<Instant>,
    pub(crate) detected: bool,
    pub(crate) effect_seen_at: Option<Instant>,
    pub(crate) protected_ball: usize,
    pub(crate) protected_since: Option<Instant>,
    pub(crate) recovery_started_at: Option<Instant>,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedBall {
    pub(crate) folder: usize,
    pub(crate) address: usize,
    pub(crate) primitive: usize,
    pub(crate) real_attribute: Option<usize>,
    pub(crate) real_cache: Option<crate::sdk::AttributeCache>,
    pub(crate) target_attribute: Option<usize>,
    pub(crate) target_cache: Option<crate::sdk::AttributeCache>,
    pub(crate) from_attribute: Option<usize>,
    pub(crate) from_cache: Option<crate::sdk::AttributeCache>,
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
    pub(crate) humanoid: Option<usize>,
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
    pub(crate) balls_resolved_at: Option<Instant>,
    pub(crate) alive_folder: Option<usize>,
    pub(crate) runtime_folder: CachedChild,
    pub(crate) tornado: CachedChild,
    pub(crate) phantom: PhantomCache,
    pub(crate) ball: Option<CachedBall>,
    pub(crate) ball_candidates: std::collections::HashMap<usize, CachedBall>,
    pub(crate) ball_markers: std::collections::HashMap<usize, Option<crate::sdk::AttributeCache>>,
    pub(crate) ball_catalog_revision: u64,
    pub(crate) player: Option<CachedPlayer>,
    pub(crate) last_ball_scan: Option<Instant>,
    pub(crate) last_player_scan: Option<Instant>,
    pub(crate) slashes_fury_ball: usize,
    pub(crate) slashes_fury_scope: (usize, usize, usize),
    pub(crate) slashes_fury_reader: Option<super::reader::FuryReader>,
    pub(crate) parry_reader: Option<super::reader::ParryReader>,
    pub(crate) slashes_fury_label: Option<usize>,
    pub(crate) slashes_fury_label_root: Option<usize>,
    pub(crate) slashes_fury_label_parents: Vec<(usize, usize)>,
    pub(crate) slashes_fury_counter_value: Option<u8>,
    pub(crate) slashes_fury_counter_observed_at: Option<Instant>,
    pub(crate) slashes_fury_scanned_at: Option<Instant>,
    pub(crate) slashes_fury_terminal_seen: bool,
    pub(crate) slashes_fury_terminal_at: Option<Instant>,
    pub(crate) signals: Option<SignalCache>,
    pub(crate) aerodynamic: AerodynamicState,
}

#[derive(Default)]
pub(crate) struct CooldownCache {
    pub(crate) local_player: usize,
    pub(crate) player_gui: CachedChild,
    pub(crate) hotbar: CachedChild,
    pub(crate) gradient: Option<usize>,
    pub(crate) ability_gradient: Option<usize>,
    pub(crate) ability_key_label: Option<usize>,
    pub(crate) rescue_supported: bool,
    pub(crate) rescue_allowed: bool,
    pub(crate) rescue_key: Option<u16>,
    pub(crate) resolved_at: Option<Instant>,
    pub(crate) component: Option<f32>,
    pub(crate) ability_component: Option<f32>,
    pub(crate) ability_name: Option<String>,
    pub(crate) block_sample: Option<(usize, f32, Instant)>,
    pub(crate) block_progress_at: Option<Instant>,
    pub(crate) block_ramp: Option<(f32, Instant)>,
    pub(crate) block_ready_at: Option<Instant>,
}

#[path = "types_helpers.rs"]
mod type_helpers;
pub(crate) use type_helpers::*;
