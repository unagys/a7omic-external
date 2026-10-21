use super::*;

mod command;

impl AutoParryEngine {
    fn advance_ball(&mut self) {

        self.next_ball_generation = self.next_ball_generation.max(self.ball_generation).wrapping_add(1).max(1);
        self.ball_generation = self.next_ball_generation;

    }

    pub(crate) fn sync_player(&mut self, model: usize) {

        if self.tracked_player_model.is_some_and(|current| current != model) {
            self.reset_tracking();
        }
        self.tracked_player_model = Some(model);

    }

    pub(crate) fn sync_ball(&mut self, ball: usize, now: Instant) {

        if self.tracked_ball != Some(ball) {
            self.switch_ball(ball);
        }
        let missing_gap = self.ball_missing_since.take().and_then(|missing| now.checked_duration_since(missing));
        if self.tracked_ball != Some(ball) {
            self.start_ball(ball, now);
        } else if missing_gap.is_some_and(|elapsed| elapsed > ball_gap_reset) {

            self.advance_ball();
            self.dribble.reset();
            self.origin_outbound = None;
            self.cooldown_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
            self.opponent_reached = false;
            self.opponent_sample = None;
            self.motion.reset();
            self.command.reset();
            self.source_curve.reset(ball, now);
            self.last_command_velocity = None;
            self.contact_armed = false;
            self.geometry_latch = GeometryLatch::default();

        }

    }

    pub(crate) fn start_ball(&mut self, ball: usize, now: Instant) {

        self.motion.reset();
        self.command.reset();
        self.source_curve.reset(ball, now);
        self.tracked_ball = Some(ball);
        self.advance_ball();
        self.dribble.reset();
        self.ball_missing_since = None;
        self.contact_armed = false;
        self.clash_until = None;
        self.pass_generation = self.pass_generation.wrapping_add(1).max(1);
        self.pass_phase = PassPhase::Tracking;
        self.last_local_target = false;
        self.last_command_velocity = None;
        self.reset_generation();

    }

    pub(crate) fn sync_target_pass(&mut self, local_target: bool, distance: f32, _now: Instant) {

        let returned = local_target && !self.last_local_target;
        self.last_local_target = local_target;
        if !local_target
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            )
        {
            self.target_departed = true;
        }
        if self.pass_phase != PassPhase::OutboundProof {
            return;
        }
        self.observe_outbound_distance(distance);
        if returned && self.target_departed && self.departure_proven && self.reentry_separated(distance, 0.0) {
            self.arm_next_pass(distance);
        }

    }

    pub(crate) fn sync_contact_return(
        &mut self,
        local_target: bool,
        contact: bool,
        distance: f32,
        motion: Option<MotionEstimate>,
    ) {

        let close_rebound = self.input_ack_state == InputAckState::Acknowledged
            && self.fired_generation == Some(self.pass_generation)
            && motion.is_some_and(|motion| {

                let speed = motion.latest.speed.max(motion.relative_speed);
                let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
                let observed_closing = closing(motion.relative, motion.observed_ball_velocity);
                motion.distinct_segments > 0
                    && speed.is_finite()
                    && speed >= 5.0
                    && motion.latest.closing.is_finite()
                    && motion.latest.closing >= threshold
                    && observed_closing.is_finite()
                    && observed_closing >= threshold

            });
        let separated_return = self.outbound_motion_seen
            && self
                .pass_min_distance
                .is_some_and(|minimum| distance - minimum >= self.tuning.target_reentry_distance);
        if local_target
            && contact
            && self.pass_phase == PassPhase::OutboundProof
            && self.target_departed
            && self.departure_proven
            && (separated_return || close_rebound)
        {
            // the handoff can arrive before close separation is observable.
            self.arm_next_pass(distance);
        }

    }

    pub(crate) fn sync_retarget(
        &mut self,
        local_target: bool,
        command_changed: bool,
        relative: Vec3,
        command_velocity: Option<Vec3>,
    ) {

        let command_velocity = command_velocity.filter(|velocity| valid_vec(*velocity) && length(*velocity) >= 5.0);
        if !local_target {

            self.retarget_velocity = command_velocity.filter(|_| self.fired_generation == Some(self.pass_generation));
            return;

        }
        let turned = self
            .retarget_velocity
            .zip(command_velocity)
            .is_some_and(|(departed, current)| {
                    dot(normalized(departed), normalized(current)) < 0.985
                });
        let incoming = command_velocity.is_some_and(|velocity| {
            closing(relative, velocity) >= (length(velocity) * 0.12).max(self.tuning.pass_radial_minimum)
        });
        if local_target
            && command_changed
            && turned
            && incoming
            && self.target_departed
            && self.fired_generation == Some(self.pass_generation)
        {
            // speed changes and target flicker cannot prove a new turn.
            self.arm_next_pass(length(relative));
        }

    }

    pub(crate) fn sync_curved_return(
        &mut self,
        returned: bool,
        relative: Vec3,
        command: Option<Vec3>,
        motion: Option<MotionEstimate>,
    ) {

        let (Some(command), Some(motion)) = (command, motion) else {
            return;
        };
        let threshold = (motion.latest.speed * 0.12).max(self.tuning.pass_radial_minimum);
        let reversed = self
            .outbound_velocity
            .is_some_and(|outbound| {
            length(command) >= 5.0 && dot(normalized(outbound), normalized(command)) < 0.0
        });
        if returned
            && self.target_departed
            && self.departure_proven
            && self.fired_generation == Some(self.pass_generation)
            && reversed
            && motion.distinct_segments > 0
            && motion.latest.closing >= threshold
            && closing(relative, motion.observed_ball_velocity) >= threshold
        {
            // a curved handoff can reverse its command before it points at the player.
            self.arm_next_pass(length(relative));
        }

    }

    pub(crate) fn observe_pass(&mut self, estimate: MotionEstimate, local_target: bool) {

        let speed = estimate.latest.speed.max(estimate.relative_speed);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let hysteresis = (speed * estimate.latest.dt * 0.25).max(0.35);
        let distance = length(estimate.relative);
        if self.pass_phase == PassPhase::OutboundProof
            && !self.outbound_motion_seen
            && self.pass_min_distance.is_some_and(|minimum| distance < minimum)
        {

            // a command can reverse before the physical ball reaches its turning point.
            self.pass_min_distance = Some(distance);
            self.outbound_peak_distance = Some(distance);

        }
        if self.pass_phase == PassPhase::Tracking {

            if local_target && estimate.incoming() {

                self.pass_phase = PassPhase::Armed;
                self.armed_inbound_seen = true;
                self.pass_min_distance = Some(distance);

            }
            return;

        }
        if self.pass_phase != PassPhase::OutboundProof {

            let minimum = self.pass_min_distance.map_or(distance, |current| current.min(distance));
            self.pass_min_distance = Some(minimum);

        }
        if !local_target
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            )
        {
            self.target_departed = true;
        }
        if self.pass_phase == PassPhase::OutboundProof {
            self.observe_outbound_distance(distance);
        }
        let outbound_separation = distance - self.pass_min_distance.unwrap_or(distance);
        let outbound_movement = outbound_separation.max(estimate.latest.distance_delta);
        let outbound = estimate.latest.closing <= -threshold && outbound_movement >= hysteresis;
        let inbound = estimate.latest.closing >= threshold;
        if inbound {
            self.departure_ready = true;
        }
        if self.pass_phase == PassPhase::OutboundProof && outbound {
            self.outbound_motion_seen = true;
        }
        if self.pass_phase == PassPhase::Armed && local_target && inbound {
            self.armed_inbound_seen = true;
        }

        let can_depart = matches!(self.pass_phase, PassPhase::Committed | PassPhase::Failed)
            || (self.pass_phase == PassPhase::Armed && self.armed_inbound_seen);
        // the command can lead the ball; only fresh physical travel can replace it.
        let command_departed = self.last_command_velocity.is_none_or(|velocity| {
            closing(estimate.relative, velocity) <= -(length(velocity) * 0.12).max(self.tuning.pass_radial_minimum)
        });
        let physical_departed = self.return_confirmed
            && self.fired_generation == Some(self.pass_generation)
            && self.last_action_sequence.zip(self.last_input_receipt).is_some_and(|(sequence, receipt)| {
                receipt.sequence == sequence
                    && receipt.sent > 0
                    && receipt.sent == receipt.requested
                    && !receipt.partial
            })
            && estimate.distinct_segments >= 2
            && (0.0..=50.0).contains(&estimate.observation_age_ms)
            && estimate.latest.distance_delta >= hysteresis
            && valid_vec(estimate.observed_ball_velocity)
            && length(estimate.observed_ball_velocity) >= 5.0
            && closing(estimate.relative, estimate.observed_ball_velocity) <= -threshold
            && closing(estimate.relative, sub(estimate.observed_ball_velocity, estimate.player_velocity)) <= -threshold;
        if can_depart
            && outbound
            && (self.departure_ready || !local_target || physical_departed)
            && (command_departed || self.target_departed || physical_departed)
        {

            self.pass_phase = PassPhase::OutboundProof;
            self.departure_proven = true;
            self.outbound_motion_seen = true;
            self.outbound_velocity = Some(estimate.latest.velocity);
            self.outbound_peak_distance = Some(distance);
            return;

        }

    }

    pub(crate) fn sync_pass(&mut self, estimate: MotionEstimate, local_target: bool) {

        self.observe_pass(estimate, local_target);
        let speed = estimate.latest.speed.max(estimate.relative_speed);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let hysteresis = (speed * estimate.latest.dt * 0.25).max(0.35);
        let distance = length(estimate.relative);
        let inbound = estimate.latest.closing >= threshold;
        if self.pass_phase == PassPhase::OutboundProof
            && self.departure_proven
            && self.outbound_motion_seen
            && local_target
            && inbound
            && self.reentry_separated(distance, hysteresis)
        {
            self.arm_next_pass(distance);
        }

    }

    pub(crate) fn sync_dribble_return(
        &mut self,
        assessment: &DribbleAssessment,
        local_target: bool,
        distance: f32,
    ) -> bool {

        let fury_rescue = self.cooldown_rescue_generation == Some(self.pass_generation)
            && matches!(
                self.input_ack_state,
                InputAckState::PendingRescue | InputAckState::Cancelled
            )
            && assessment.ability_name.as_deref().is_some_and(slashes_fury_ability);
        if assessment.support_mode != DribbleSupportMode::HeuristicOnly
            || !assessment.return_ready
            || !matches!(
                assessment.motion_phase,
                DribbleMotionPhase::ReturningCandidate | DribbleMotionPhase::LocalThreatCandidate
            )
            || assessment.recommendation != DribbleRecommendation::ReevaluateNow
            || assessment.reason_code != "ability_return_observed"
            || !local_target
        {
            return false;
        }
        if self.fired_generation != Some(self.pass_generation) {

            self.dribble.consume_return();
            return false;

        }
        if !fury_rescue && !self.reentry_separated(distance, 0.0) {
            return false;
        }

        // keep the return until separation is proven, then consume it with the pass.
        self.advance_pass(distance);
        true

    }
}
