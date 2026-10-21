use super::*;

macro_rules! ball_fields {
    ($($field:ident: $kind:ty = $initial:expr),+ $(,)?) => {
        #[cfg(not(test))]
        pub(super) struct BallTrack {
            $($field: $kind,)+
            signals: Option<SignalCache>,
            aerodynamic: AerodynamicState,
        }
        #[cfg(test)]
        pub(crate) struct BallTrack {
            $($field: $kind,)+
            signals: Option<SignalCache>,
            aerodynamic: AerodynamicState,
        }

        impl Default for BallTrack {
            fn default() -> Self {

                Self { $($field: $initial,)+ signals: None, aerodynamic: AerodynamicState::default() }

            }
        }

        impl BallTrack {
            fn swap(&mut self, engine: &mut AutoParryEngine) {

                $(std::mem::swap(&mut self.$field, &mut engine.$field);)+
                std::mem::swap(&mut self.signals, &mut engine.cache.signals);
                std::mem::swap(&mut self.aerodynamic, &mut engine.cache.aerodynamic);

            }
        }
    };
}

// character, cooldown, discovery, input and camera ownership stay with the engine.
ball_fields! {
    motion: MotionTracker = MotionTracker::default(),
    geometry_latch: GeometryLatch = GeometryLatch::default(),
    command: CommandTracker = CommandTracker::default(),
    dribble: DribbleReducer = DribbleReducer::default(),
    tracked_ball: Option<usize> = None,
    tracked_primitive: Option<usize> = None,
    ball_generation: u64 = 0,
    ball_missing_since: Option<Instant> = None,
    pass_generation: u64 = 0,
    pass_phase: PassPhase = PassPhase::Searching,
    fired_generation: Option<u64> = None,
    deadline_generation: Option<u64> = None,
    deadline_action_at: Option<Instant> = None,
    suppressed_generation: Option<u64> = None,
    accuracy_roll: Option<u8> = None,
    accuracy_chance: Option<u8> = None,
    humanizer_distance: f32 = 0.0,
    humanizer_multiplier: Option<f32> = None,
    generation_curve_multiplier: Option<f32> = None,
    outbound_velocity: Option<Vec3> = None,
    origin_outbound: Option<Vec3> = None,
    cooldown_outbound: Option<Vec3> = None,
    origin_departed: bool = false,
    origin_turn_seen: bool = false,
    return_confirmed: bool = false,
    cooldown_return_rearmed: bool = false,
    predictive_return: bool = false,
    predictive_generation: Option<u64> = None,
    pending_return_generation: Option<u64> = None,
    outbound_overlap_generation: Option<u64> = None,
    outbound_overlap_until: Option<Instant> = None,
    outbound_overlap_departed: bool = false,
    pass_min_distance: Option<f32> = None,
    outbound_peak_distance: Option<f32> = None,
    departure_proven: bool = false,
    outbound_motion_seen: bool = false,
    opponent_reached: bool = false,
    opponent_sample: Option<(Vec3, Instant)> = None,
    departure_ready: bool = true,
    armed_inbound_seen: bool = false,
    target_departed: bool = false,
    last_local_target: bool = false,
    last_command_velocity: Option<Vec3> = None,
    retarget_velocity: Option<Vec3> = None,
    clash_until: Option<Instant> = None,
    last_action_at: Option<Instant> = None,
    committed_distance: Option<f32> = None,
    unaccepted_retries: u8 = 0,
    input_ack_state: InputAckState = InputAckState::Idle,
    input_ack_reason: &'static str = "none",
    input_ack_latency_ms: Option<f32> = None,
    cooldown_rescue_generation: Option<u64> = None,
    cooldown_wait_generation: Option<u64> = None,
    last_action_sequence: Option<u64> = None,
    parry_baseline: Option<ParrySample> = None,
    parry_accepted_sequence: Option<u64> = None,
    last_input_result: Option<String> = None,
    last_input_receipt: Option<InputReceipt> = None,
    last_input_key: Option<u16> = None,
    intent_ready: bool = false,
    contact_armed: bool = false,
    source_curve: CurveTracker = CurveTracker::default(),
}

impl AutoParryEngine {
    pub(crate) fn ball_generation_at(&self, address: usize) -> Option<u64> {

        let cached = self.cache.ball_candidates.get(&address)?;
        let generation = if self.tracked_ball == Some(address) {
            (self.tracked_primitive == Some(cached.primitive)).then_some(self.ball_generation)
        } else {

            let track = self.ball_tracks.get(&address)?;
            (track.tracked_ball == Some(address) && track.tracked_primitive == Some(cached.primitive))
                .then_some(track.ball_generation)

        };
        generation.filter(|generation| *generation != 0)

    }

    pub(super) fn clear_opponents(&mut self) {

        for track in self.ball_tracks.values_mut() {

            track.opponent_reached = false;
            track.opponent_sample = None;

        }

    }

    pub(super) fn switch_ball(&mut self, ball: usize) {

        let previous = self.tracked_ball;
        let mut incoming = self.ball_tracks.remove(&ball).unwrap_or_default();
        incoming.swap(self);
        if let Some(previous) = previous {
            self.ball_tracks.insert(previous, incoming);
        }

    }

    pub(super) fn retain_balls(&mut self, balls: &[BallState], now: Instant) {

        self.ball_tracks.retain(|address, track| {

            if balls.iter().any(|ball| ball.address == *address) {
                return true;
            }
            let missing = *track.ball_missing_since.get_or_insert(now);
            now.saturating_duration_since(missing) <= ball_gap_reset && self.cache.ball_candidates.contains_key(address)

        });

    }
}

pub(super) fn prefer_ball(
    candidate: &BallTelemetryDto,
    ready: bool,
    current: &BallTelemetryDto,
    current_ready: bool,
) -> bool {

    let rank = |ball: &BallTelemetryDto, intent: bool| {
        if !ball.snapshot_consistent || !ball.real_ball || ball.target.as_deref().is_none_or(str::is_empty) {
            0
        } else if intent {
            if ball.deadline_forced { 4 } else { 3 }
        } else if ball.local_target || ball.predictive_return {
            2
        } else {
            1
        }
    };
    let retry_due = |ball: &BallTelemetryDto| {

        if !ball.observation_age_ms.is_some_and(|age| (0.0..=80.0).contains(&age)) {
            return false;
        }
        if ball.current_contact {
            return true;
        }
        let Some(((relative, velocity), lead)) = ball.relative_position.zip(ball.velocity).zip(ball.hard_deadline_ms)
        else {
            return false;
        };
        if !ball.reported_velocity_valid
            || !valid_vec(relative)
            || !valid_vec(velocity)
            || !lead.is_finite()
            || lead <= 0.0
        {
            return false;
        }
        let radius = target_contact_radius(
            ball.player_collision_radius.unwrap_or_default(),
            ball.ball_radius.unwrap_or_default(),
            ball.ping_ms,
            ball.observation_age_ms.unwrap_or_default(),
        );
        let relative_velocity = sub(velocity, ball.player_velocity.unwrap_or_default());
        let radial = closing(relative, velocity);
        let age = ball
            .source_age_compensation_ms
            .filter(|age| (0.0..=max_lag_stale_observation_ms).contains(age))
            .unwrap_or_default()
            / 1_000.0;
        let lead = lead / 1_000.0;
        let window = CollisionGeometry::sphere(radius);
        radial > 5.0
            && closing(relative, relative_velocity) > 5.0
            && (window.ray_toi(relative, relative_velocity, lead + age).is_some()
                || (radial >= length(velocity) * 0.75
                    && (window.distance_outside(relative) / radial - age).max(0.0) <= lead))

    };
    // an unsent eligible ball gets the free slot before another ball's speculative retry.
    if ready
        && current_ready
        && candidate.local_target
        && current.local_target
        && rank(candidate, ready) >= 3
        && rank(current, current_ready) >= 3
    {

        if !candidate.deadline_retry && current.deadline_retry && !retry_due(current) {
            return true;
        }
        if candidate.deadline_retry && !current.deadline_retry && !retry_due(candidate) {
            return false;
        }

    }
    let impact = |ball: &BallTelemetryDto| {
        [ball.conservative_tti_ms, ball.physical_tti_ms, ball.time_to_impact_ms].into_iter().flatten()
            .find(|tti| tti.is_finite() && *tti >= 0.0)
            .or_else(|| ball.distance.zip(ball.closing_speed).and_then(|(distance, speed)| {
                (distance.is_finite() && speed.is_finite() && distance >= 0.0 && speed > 0.0)
                    .then_some(distance / speed * 1_000.0)
            }))
            .unwrap_or(f32::INFINITY)
            - ball.send_deadline_ms.filter(|lead| lead.is_finite() && *lead >= 0.0).unwrap_or_default()
    };
    rank(candidate, ready) > rank(current, current_ready)
        || (rank(candidate, ready) == rank(current, current_ready) && impact(candidate) < impact(current))

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/engine/tracking/inline_tests.rs"]
mod tests;
