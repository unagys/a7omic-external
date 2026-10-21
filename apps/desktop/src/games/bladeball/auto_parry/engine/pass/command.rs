use super::*;

impl AutoParryEngine {
    pub(crate) fn sync_fury_release(
        &mut self,
        terminal_at: Option<Instant>,
        local_target: bool,
        from_other: bool,
        distance: f32,
        contact: bool,
        command_velocity: Option<Vec3>,
        motion: Option<MotionEstimate>,
    ) -> bool {

        let terminal = terminal_at.zip(self.last_action_at).is_some_and(|(terminal, action)| terminal >= action);
        if !terminal
            || !local_target
            || !from_other
            || !distance.is_finite()
            || distance < 0.0
            || !matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof
            )
            || self.fired_generation != Some(self.pass_generation)
            || self.cooldown_rescue_generation != Some(self.pass_generation)
            || !matches!(
                self.input_ack_state,
                InputAckState::PendingRescue | InputAckState::Cancelled
            )
        {
            return false;
        }
        if !contact {

            let Some(motion) = motion else {
                return false;
            };
            let speed = motion.latest.speed.max(motion.relative_speed);
            let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
            let physical_inbound = motion.distinct_segments > 0
                && speed.is_finite()
                && speed >= 5.0
                && motion.latest.closing >= threshold
                && closing(motion.relative, motion.observed_ball_velocity) >= threshold;
            let command_inbound = command_velocity.is_some_and(|command| {

                let speed = length(command);
                speed.is_finite()
                    && speed >= 5.0
                    && closing(motion.relative, command) >= (speed * 0.12).max(self.tuning.pass_radial_minimum)

            });
            if !physical_inbound || !command_inbound {
                return false;
            }

        }

        // the terminal volley is a new threat even when the target never changed.
        self.advance_pass(distance);
        true

    }

    pub(crate) fn sync_command_pass(&mut self, relative: Vec3, command_velocity: Option<Vec3>, local_target: bool) {

        let Some(command_velocity) = command_velocity.filter(|value| length(*value) >= 5.0) else {
            return;
        };
        let speed = length(command_velocity);
        let command_closing = closing(relative, command_velocity);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let distance = length(relative);

        if self.pass_phase != PassPhase::OutboundProof {
            self.pass_min_distance = Some(self.pass_min_distance.map_or(distance, |current| current.min(distance)));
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
            && self
                .outbound_velocity
                .is_some_and(|outbound| {
                    dot(normalized(outbound), normalized(command_velocity)) < 0.0
                });

        if command_closing >= threshold
            && (command_return || self.reentry_separated(distance, self.tuning.target_reentry_distance))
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

        self.outbound_peak_distance =
            Some(self.outbound_peak_distance.map_or(distance, |current| current.max(distance)));

    }

    pub(crate) fn reentry_separated(&self, distance: f32, hysteresis: f32) -> bool {

        let minimum = self.pass_min_distance.unwrap_or(distance);
        let peak = self.outbound_peak_distance.unwrap_or(distance).max(distance);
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

        let return_confirmed = self.return_confirmed || self.target_departed;
        self.advance_pass(distance);

        // the old parrying flag can outlive a proven return.
        self.return_confirmed = return_confirmed;

    }

    pub(crate) fn advance_pass(&mut self, distance: f32) {

        self.dribble.consume_return();
        self.pass_generation = self.pass_generation.wrapping_add(1).max(1);
        self.pass_phase = PassPhase::Armed;
        self.reset_generation();
        self.pass_min_distance = distance.is_finite().then_some(distance);

    }
}
