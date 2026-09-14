pub struct AutoParryEngine {
    pub(crate) cache: ReadCache,
    pub(crate) cooldown: CooldownCache,
    pub(crate) motion: MotionTracker,
    pub(crate) latency: LatencyTracker,
    pub(crate) geometry_latch: GeometryLatch,
    pub(crate) command: CommandTracker,
    pub(crate) tracked_player_model: Option<usize>,
    pub(crate) tracked_ball: Option<usize>,
    pub(crate) ball_missing_since: Option<Instant>,
    pub(crate) pass_generation: u64,
    pub(crate) pass_phase: PassPhase,
    pub(crate) fired_generation: Option<u64>,
    pub(crate) suppressed_generation: Option<u64>,
    pub(crate) accuracy_roll: Option<u8>,
    pub(crate) accuracy_chance: Option<u8>,
    pub(crate) humanizer_distance: f32,
    pub(crate) generation_curve_multiplier: Option<f32>,
    pub(crate) outbound_velocity: Option<Vec3>,
    pub(crate) pass_min_distance: Option<f32>,
    pub(crate) outbound_peak_distance: Option<f32>,
    pub(crate) departure_proven: bool,
    pub(crate) armed_inbound_seen: bool,
    pub(crate) target_departed: bool,
    pub(crate) last_local_target: bool,
    pub(crate) last_command_velocity: Option<Vec3>,
    pub(crate) clash_until: Option<Instant>,
    pub(crate) last_action_at: Option<Instant>,
    pub(crate) committed_distance: Option<f32>,
    pub(crate) unaccepted_retries: u8,
    pub(crate) recovery_retry_limit: u8,
    pub(crate) input_ack_state: InputAckState,
    pub(crate) ack_cooldown_seen_inactive: bool,
    pub(crate) block_cooldown_known: bool,
    pub(crate) block_cooldown_active: bool,
    pub(crate) cooldown_rescue_allowed: bool,
    pub(crate) cooldown_rescue_generation: Option<u64>,
    pub(crate) last_action_sequence: Option<u64>,
    pub(crate) last_input_result: Option<String>,
    pub(crate) pending_restore: Option<PendingRestore>,
    pub(crate) intent_ready: bool,
    pub(crate) contact_armed: bool,
    pub(crate) source_curve: CurveTracker,
    pub(crate) rng_state: u64,
    pub(crate) tuning: AutoParryTuningSettings,
}

impl Default for AutoParryEngine {
    fn default() -> Self {
        let seed = random_seed().unwrap_or_else(|| {
            unix_ms() ^ (std::process::id() as u64).rotate_left(17) ^ 0xa5a5_1f1f_c3c3_7878
        });
        Self {
            cache: ReadCache::default(),
            cooldown: CooldownCache::default(),
            motion: MotionTracker::default(),
            latency: LatencyTracker::default(),
            geometry_latch: GeometryLatch::default(),
            command: CommandTracker::default(),
            tracked_player_model: None,
            tracked_ball: None,
            ball_missing_since: None,
            pass_generation: 0,
            pass_phase: PassPhase::Searching,
            fired_generation: None,
            suppressed_generation: None,
            accuracy_roll: None,
            accuracy_chance: None,
            humanizer_distance: 0.0,
            generation_curve_multiplier: None,
            outbound_velocity: None,
            pass_min_distance: None,
            outbound_peak_distance: None,
            departure_proven: false,
            armed_inbound_seen: false,
            target_departed: false,
            last_local_target: false,
            last_command_velocity: None,
            clash_until: None,
            last_action_at: None,
            committed_distance: None,
            unaccepted_retries: 0,
            recovery_retry_limit: 1,
            input_ack_state: InputAckState::Idle,
            ack_cooldown_seen_inactive: false,
            block_cooldown_known: false,
            block_cooldown_active: false,
            cooldown_rescue_allowed: false,
            cooldown_rescue_generation: None,
            last_action_sequence: None,
            last_input_result: None,
            pending_restore: None,
            intent_ready: false,
            contact_armed: false,
            source_curve: CurveTracker::default(),
            rng_state: seed.max(1),
            tuning: AutoParryTuningSettings::default(),
        }
    }
}

fn random_seed() -> Option<u64> {
    let mut bytes = [0_u8; size_of::<u64>()];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .is_ok()
        .then(|| u64::from_ne_bytes(bytes))
        .filter(|seed| *seed != 0)
}

mod dispatch;
mod evaluate;
mod intent;
mod pass;
mod random;
mod recovery;
mod tick;
mod tick_estimate;
mod tick_sparse;
use super::*;
use tick_estimate::EstimateTickContext;
use tick_sparse::SparseTickContext;
