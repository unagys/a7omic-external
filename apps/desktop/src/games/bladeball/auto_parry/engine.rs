pub struct AutoParryEngine {
    pub(crate) cache: ReadCache,
    pub(crate) cooldown: CooldownCache,
    pub(crate) motion: MotionTracker,
    pub(crate) latency: LatencyTracker,
    pub(crate) geometry_latch: GeometryLatch,
    pub(crate) command: CommandTracker,
    pub(crate) dribble: DribbleReducer,
    pub(crate) ability_press: AbilityPressLatch,
    #[cfg(not(test))]
    fracture: fracture::FractureGuard,
    #[cfg(test)]
    pub(crate) fracture: fracture::FractureGuard,

    pub(crate) tracked_player_model: Option<usize>,
    pub(crate) tracked_ball: Option<usize>,
    #[cfg(not(test))]
    tracked_primitive: Option<usize>,
    #[cfg(test)]
    pub(crate) tracked_primitive: Option<usize>,
    pub(crate) ball_generation: u64,
    #[cfg(not(test))]
    next_ball_generation: u64,
    #[cfg(test)]
    pub(crate) next_ball_generation: u64,
    pub(crate) ball_missing_since: Option<Instant>,

    pub(crate) pass_generation: u64,
    pub(crate) pass_phase: PassPhase,
    pub(crate) fired_generation: Option<u64>,
    pub(crate) deadline_generation: Option<u64>,
    pub(crate) deadline_action_at: Option<Instant>,
    pub(crate) suppressed_generation: Option<u64>,

    pub(crate) accuracy_roll: Option<u8>,
    pub(crate) accuracy_chance: Option<u8>,
    pub(crate) humanizer_distance: f32,
    pub(crate) humanizer_multiplier: Option<f32>,
    pub(crate) humanizer_rng_state: u64,
    pub(crate) generation_curve_multiplier: Option<f32>,

    pub(crate) outbound_velocity: Option<Vec3>,
    pub(crate) origin_outbound: Option<Vec3>,
    pub(crate) cooldown_outbound: Option<Vec3>,

    pub(crate) origin_departed: bool,
    pub(crate) origin_turn_seen: bool,
    pub(crate) return_confirmed: bool,
    pub(crate) cooldown_return_rearmed: bool,
    pub(crate) predictive_return: bool,
    pub(crate) predictive_generation: Option<u64>,
    pub(crate) pending_return_generation: Option<u64>,
    pub(crate) outbound_overlap_generation: Option<u64>,
    pub(crate) outbound_overlap_until: Option<Instant>,
    pub(crate) outbound_overlap_departed: bool,

    pub(crate) pass_min_distance: Option<f32>,
    pub(crate) outbound_peak_distance: Option<f32>,
    pub(crate) departure_proven: bool,
    pub(crate) outbound_motion_seen: bool,

    pub(crate) return_target: Option<crate::games::bladeball::target::CursorTarget>,
    pub(crate) opponent_reached: bool,
    pub(crate) opponent_sample: Option<(Vec3, Instant)>,

    pub(crate) departure_ready: bool,
    pub(crate) armed_inbound_seen: bool,
    pub(crate) target_departed: bool,
    pub(crate) last_local_target: bool,

    pub(crate) last_command_velocity: Option<Vec3>,
    pub(crate) retarget_velocity: Option<Vec3>,
    pub(crate) clash_until: Option<Instant>,

    pub(crate) last_action_at: Option<Instant>,
    pub(crate) committed_distance: Option<f32>,
    pub(crate) unaccepted_retries: u8,
    pub(crate) recovery_retry_limit: u8,

    pub(crate) input_ack_state: InputAckState,
    pub(crate) input_ack_reason: &'static str,
    pub(crate) input_ack_latency_ms: Option<f32>,

    pub(crate) block_cooldown_known: bool,
    pub(crate) block_cooldown_active: bool,
    pub(crate) cooldown_rescue_allowed: bool,
    pub(crate) cooldown_rescue_key: Option<u16>,
    pub(crate) cooldown_rescue_generation: Option<u64>,
    pub(crate) cooldown_wait_generation: Option<u64>,

    pub(crate) last_action_sequence: Option<u64>,
    pub(crate) parry_sample: Option<super::reader::ParrySample>,
    pub(crate) parry_baseline: Option<super::reader::ParrySample>,
    pub(crate) parry_accepted_sequence: Option<u64>,

    pub(crate) last_input_result: Option<String>,
    pub(crate) last_input_receipt: Option<InputReceipt>,
    pub(crate) last_input_key: Option<u16>,

    pub(crate) pending_curve: Option<PendingCurve>,
    pub(crate) pending_restore: Option<PendingRestore>,
    pub(crate) intent_ready: bool,
    pub(crate) contact_armed: bool,

    pub(crate) source_curve: CurveTracker,
    pub(crate) rng_state: u64,
    pub(crate) tuning: AutoParryTuningSettings,
    #[cfg(not(test))]
    ball_tracks: std::collections::HashMap<usize, tracking::BallTrack>,
    #[cfg(test)]
    pub(crate) ball_tracks: std::collections::HashMap<usize, tracking::BallTrack>,
    pub(crate) primary_pinned: bool,
    pub(crate) diagnostic_capture: bool,
    pub(crate) diagnostic_balls: Vec<BallTelemetryDto>,
    #[cfg(not(test))]
    last_dispatch_at: Option<Instant>,
    #[cfg(test)]
    pub(crate) last_dispatch_at: Option<Instant>,
    #[cfg(not(test))]
    last_primary_ball: Option<usize>,
    #[cfg(test)]
    pub(crate) last_primary_ball: Option<usize>,
}

impl Default for AutoParryEngine {
    fn default() -> Self {

        let seed = random_seed()
            .unwrap_or_else(|| {
                unix_ms() ^ (std::process::id() as u64).rotate_left(17) ^ 0xa5a5_1f1f_c3c3_7878
            });

        Self {
            cache: ReadCache::default(),
            cooldown: CooldownCache::default(),
            motion: MotionTracker::default(),
            latency: LatencyTracker::default(),
            geometry_latch: GeometryLatch::default(),
            command: CommandTracker::default(),
            dribble: DribbleReducer::default(),
            ability_press: AbilityPressLatch::default(),
            fracture: fracture::FractureGuard::default(),

            tracked_player_model: None,
            tracked_ball: None,
            tracked_primitive: None,
            ball_generation: 0,
            next_ball_generation: 0,
            ball_missing_since: None,

            pass_generation: 0,
            pass_phase: PassPhase::Searching,
            fired_generation: None,
            deadline_generation: None,
            deadline_action_at: None,
            suppressed_generation: None,

            accuracy_roll: None,
            accuracy_chance: None,
            humanizer_distance: 0.0,
            humanizer_multiplier: None,
            humanizer_rng_state: seed ^ 0x94d0_49bb_1331_11eb,
            generation_curve_multiplier: None,

            outbound_velocity: None,
            origin_outbound: None,
            cooldown_outbound: None,

            origin_departed: false,
            origin_turn_seen: false,
            return_confirmed: false,
            cooldown_return_rearmed: false,
            predictive_return: false,
            predictive_generation: None,
            pending_return_generation: None,
            outbound_overlap_generation: None,
            outbound_overlap_until: None,
            outbound_overlap_departed: false,

            pass_min_distance: None,
            outbound_peak_distance: None,
            departure_proven: false,
            outbound_motion_seen: false,

            return_target: None,
            opponent_reached: false,
            opponent_sample: None,

            departure_ready: true,
            armed_inbound_seen: false,
            target_departed: false,
            last_local_target: false,

            last_command_velocity: None,
            retarget_velocity: None,
            clash_until: None,

            last_action_at: None,
            committed_distance: None,
            unaccepted_retries: 0,
            recovery_retry_limit: 1,

            input_ack_state: InputAckState::Idle,
            input_ack_reason: "none",
            input_ack_latency_ms: None,

            block_cooldown_known: false,
            block_cooldown_active: false,
            cooldown_rescue_allowed: false,
            cooldown_rescue_key: None,
            cooldown_rescue_generation: None,
            cooldown_wait_generation: None,

            last_action_sequence: None,
            parry_sample: None,
            parry_baseline: None,
            parry_accepted_sequence: None,

            last_input_result: None,
            last_input_receipt: None,
            last_input_key: None,

            pending_curve: None,
            pending_restore: None,
            intent_ready: false,
            contact_armed: false,

            source_curve: CurveTracker::default(),
            rng_state: seed.max(1),
            tuning: AutoParryTuningSettings::default(),
            ball_tracks: std::collections::HashMap::new(),
            primary_pinned: false,
            diagnostic_capture: false,
            diagnostic_balls: Vec::new(),
            last_dispatch_at: None,
            last_primary_ball: None,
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

mod origin;
mod camera;
pub(crate) use camera::CameraStep;
mod dispatch;
mod deadline;
mod fracture;
pub(crate) use dispatch::ParryDispatch;
mod evaluate;
mod intent;
mod pass;
mod random;
mod recovery;
mod tick;
mod tracking;
mod tick_estimate;
mod tick_sparse;
use super::*;
use tick_estimate::EstimateTickContext;
use tick_sparse::SparseTickContext;
