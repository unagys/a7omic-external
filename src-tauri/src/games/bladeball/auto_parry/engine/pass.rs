use super::*;

impl AutoParryEngine {
    pub(crate) fn sync_player(&mut self, model: usize) {
        if self
            .tracked_player_model
            .is_some_and(|current| current != model)
        {
            self.reset_tracking();
        }
        self.tracked_player_model = Some(model);
    }

    pub(crate) fn sync_ball(&mut self, ball: usize, now: Instant) {
        let missing_gap = self
            .ball_missing_since
            .take()
            .and_then(|missing| now.checked_duration_since(missing));
        if self.tracked_ball != Some(ball) {
            self.start_ball(ball, now);
        } else if missing_gap.is_some_and(|elapsed| elapsed > __BALL_GAP_RESET) {
            self.ball_generation = self.ball_generation.wrapping_add(1).max(1);
            self.dribble.reset();
            self.origin_outbound = None;
            self.cooldown_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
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
        self.ball_generation = self.ball_generation.wrapping_add(1).max(1);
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
        if returned
            && self.target_departed
            && self.departure_proven
            && self.reentry_separated(distance, 0.0)
        {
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
        let incoming = command_velocity.is_some_and(|velocity| {
            closing(relative, velocity)
                >= (length(velocity) * 0.12).max(self.tuning.pass_radial_minimum)
        });
        if local_target
            && command_changed
            && incoming
            && self.target_departed
            && self.fired_generation == Some(self.pass_generation)
        {
            // close handoffs can stay inward throughout both target legs.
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
        let reversed = self.outbound_velocity.is_some_and(|outbound| {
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

    pub(crate) fn sync_pass(&mut self, estimate: MotionEstimate, local_target: bool) {
        let speed = estimate.latest.speed.max(estimate.relative_speed);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let hysteresis = (speed * estimate.latest.dt * 0.25).max(0.35);
        let distance = length(estimate.relative);
        if self.pass_phase == PassPhase::OutboundProof
            && !self.outbound_motion_seen
            && self
                .pass_min_distance
                .is_some_and(|minimum| distance < minimum)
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
            let minimum = self
                .pass_min_distance
                .map_or(distance, |current| current.min(distance));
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
        // an unchanged inbound command cannot corroborate a second physical bounce.
        let command_departed = self.last_command_velocity.is_none_or(|velocity| {
            closing(estimate.relative, velocity)
                <= -(length(velocity) * 0.12).max(self.tuning.pass_radial_minimum)
        });
        if can_depart
            && outbound
            && (self.departure_ready || !local_target)
            && (command_departed || self.target_departed)
        {
            self.pass_phase = PassPhase::OutboundProof;
            self.departure_proven = true;
            self.outbound_motion_seen = true;
            self.outbound_velocity = Some(estimate.latest.velocity);
            self.outbound_peak_distance = Some(distance);
            return;
        }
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
        if assessment.support_mode != DribbleSupportMode::HeuristicOnly
            || !assessment.return_ready
            || assessment.motion_phase != DribbleMotionPhase::ReturningCandidate
            || assessment.recommendation != DribbleRecommendation::ReevaluateNow
            || assessment.reason_code != "ability_return_observed"
            || !local_target
            || self.fired_generation != Some(self.pass_generation)
            || !self.reentry_separated(distance, 0.0)
        {
            return false;
        }
        // the local ability edge plus a measured round trip owns this rearm.
        self.advance_pass(distance);
        true
    }

    pub(crate) fn sync_command_pass(
        &mut self,
        relative: Vec3,
        command_velocity: Option<Vec3>,
        local_target: bool,
    ) {
        let Some(command_velocity) = command_velocity.filter(|value| length(*value) >= 5.0) else {
            return;
        };
        let speed = length(command_velocity);
        let command_closing = closing(relative, command_velocity);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let distance = length(relative);
        if self.pass_phase != PassPhase::OutboundProof {
            self.pass_min_distance = Some(
                self.pass_min_distance
                    .map_or(distance, |current| current.min(distance)),
            );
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

        if self.pass_phase == PassPhase::Tracking {
            if local_target && command_closing >= threshold {
                self.pass_phase = PassPhase::Armed;
                self.armed_inbound_seen = true;
                self.pass_min_distance = Some(length(relative));
            }
            return;
        }

        if self.pass_phase == PassPhase::Armed && local_target && command_closing >= threshold {
            self.armed_inbound_seen = true;
        }
        let can_depart = matches!(self.pass_phase, PassPhase::Committed | PassPhase::Failed)
            || (self.pass_phase == PassPhase::Armed && self.armed_inbound_seen);
        if can_depart {
            if command_closing <= -threshold && (self.departure_ready || !local_target) {
                self.pass_phase = PassPhase::OutboundProof;
                self.departure_proven = true;
                self.outbound_motion_seen = false;
                self.outbound_velocity = Some(command_velocity);
                self.outbound_peak_distance = Some(distance);
            }
            return;
        }

        if self.pass_phase == PassPhase::OutboundProof
            && self.departure_proven
            && !local_target
            && command_closing <= -threshold
        {
            // the command at contact can precede the actual outbound target leg.
            self.outbound_velocity = Some(command_velocity);
        }
        if self.pass_phase != PassPhase::OutboundProof || !local_target {
            return;
        }
        // radial separation disappears when the player follows the ball.
        let command_return = self.target_departed
            && self.departure_proven
            && self.outbound_velocity.is_some_and(|outbound| {
                dot(normalized(outbound), normalized(command_velocity)) < 0.0
            });
        if command_closing >= threshold
            && (command_return
                || self.reentry_separated(distance, self.tuning.target_reentry_distance))
        {
            self.arm_next_pass(distance);
        }
    }

    pub(crate) fn command_evidence_changed(&mut self, command_velocity: Option<Vec3>) -> bool {
        let Some(command_velocity) = command_velocity.filter(|value| length(*value) >= 5.0) else {
            self.last_command_velocity = None;
            return false;
        };
        let speed = length(command_velocity);
        let changed = self.last_command_velocity.is_none_or(|previous| {
            let previous_speed = length(previous);
            let direction = dot(normalized(previous), normalized(command_velocity));
            let scale = previous_speed.max(speed).max(1.0);
            direction < 0.985 || (speed - previous_speed).abs() / scale > 0.1
        });
        if changed {
            self.last_command_velocity = Some(command_velocity);
        }
        changed
    }

    pub(crate) fn observe_outbound_distance(&mut self, distance: f32) {
        if !distance.is_finite() {
            return;
        }
        self.outbound_peak_distance = Some(
            self.outbound_peak_distance
                .map_or(distance, |current| current.max(distance)),
        );
    }

    pub(crate) fn reentry_separated(&self, distance: f32, hysteresis: f32) -> bool {
        let minimum = self.pass_min_distance.unwrap_or(distance);
        let peak = self
            .outbound_peak_distance
            .unwrap_or(distance)
            .max(distance);
        let threshold = hysteresis.max(self.tuning.target_reentry_distance);
        peak - minimum >= threshold && peak - distance >= threshold
    }

    pub(crate) fn arm_next_pass(&mut self, distance: f32) {
        // acknowledged input can reverse the visual ball before its target changes.
        if !self.target_departed
            && (self.input_ack_state == InputAckState::Acknowledged
                || (self.return_confirmed && self.fired_generation == Some(self.pass_generation)))
        {
            return;
        }
        self.advance_pass(distance);
    }

    pub(crate) fn advance_pass(&mut self, distance: f32) {
        self.pass_generation = self.pass_generation.wrapping_add(1).max(1);
        self.pass_phase = PassPhase::Armed;
        self.reset_generation();
        self.pass_min_distance = distance.is_finite().then_some(distance);
    }
}
