use super::*;

impl AutoParryEngine {
    pub(crate) fn sync_cooldown_return(&mut self, ball: &BallState, local: &str, relative: Vec3) -> bool {

        let input_cycle = matches!(
            self.input_ack_state,
            InputAckState::Acknowledged
                | InputAckState::PendingPrimary
                | InputAckState::PendingRetry
        );
        let eligible = input_cycle
            && self.fired_generation == Some(self.pass_generation)
            && self.cooldown_rescue_generation != Some(self.pass_generation)
            && ball.snapshot_consistent
            && ball.target == local
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != local);

        let Some(command) = ball.command_velocity.filter(|v| valid_vec(*v) && length(*v) >= 5.0).filter(|_| eligible)
        else {

            self.cooldown_outbound = None;
            return false;

        };

        let threshold = (length(command) * 0.12).max(self.tuning.pass_radial_minimum);
        let radial = closing(relative, command);

        if radial <= -threshold {

            self.cooldown_outbound = Some(command);
            return false;

        }

        if self.input_ack_state != InputAckState::Acknowledged {
            return false;
        }

        // a self-curve is not a new pass without observed role departure.
        if !self.target_departed && !self.origin_departed {
            return false;
        }

        if radial < threshold
            || !self.cooldown_outbound.is_some_and(|outbound| dot(normalized(outbound), normalized(command)) < 0.0)
        {
            return false;
        }

        // an acknowledged command cycle can replace a missed target edge.
        self.advance_pass(length(relative));
        self.cooldown_return_rearmed = true;

        true

    }

    pub(crate) fn sync_motion_return(
        &mut self,
        ball: &BallState,
        local: &str,
        relative: Vec3,
        motion: Option<MotionEstimate>,
        opponent_distance: Option<f32>,
    ) -> bool {

        let accepted = self.last_action_sequence.is_some_and(|sequence| self.parry_accepted_sequence == Some(sequence))
            || self.parry_baseline.zip(self.parry_sample).zip(self.last_action_at).is_some_and(
                |((before, after), action_at)| {
                    self.tracked_player_model == Some(before.model)
                        && before.model == after.model
                        && before.observed <= action_at
                        && after.started > action_at
                        && after.observed >= after.started
                        && before.parrying == Some(false)
                        && after.parrying == Some(true)
                },
            );
        let spatial_return = self.opponent_reached
            && self.tracked_ball == Some(ball.address)
            && self.tracked_player_model.is_some()
            && self.cooldown_rescue_generation != Some(self.pass_generation)
            && self.last_action_sequence.zip(self.last_input_receipt).is_some_and(|(sequence, receipt)| {
                receipt.sequence == sequence
                    && receipt.sent > 0
                    && receipt.sent == receipt.requested
                    && !receipt.partial
            });
        let cancelled_input = self.input_ack_state == InputAckState::Cancelled
            && (self.input_ack_reason == "awaiting_physical_evidence"
                || (self.input_ack_reason == "local_parry_activated"
                    && self
                        .last_action_sequence
                        .is_some_and(|sequence| self.parry_accepted_sequence == Some(sequence))));
        let acknowledged = self.input_ack_state == InputAckState::Acknowledged
            || (spatial_return
                && (cancelled_input
                    || matches!(
                        self.input_ack_state,
                        InputAckState::PendingPrimary | InputAckState::PendingRetry
                    )));

        // actual opponent contact can prove the trip after a delayed target edge was consumed.
        if self.pass_phase != PassPhase::OutboundProof
            || (!accepted && !spatial_return)
            || self.fired_generation != Some(self.pass_generation)
            || !acknowledged
            || !self.departure_proven
            || !self.outbound_motion_seen
            || self.target_departed
            || self.origin_departed
            || self.predictive_generation.is_some()
            || !ball.snapshot_consistent
            || ball.target != local
            // verified opponent contact can precede the replicated origin update.
            || (!spatial_return
                && !ball
                    .from
                    .as_deref()
                    .is_some_and(|from| !from.is_empty() && from != local))
        {
            return false;
        }

        let Some((motion, opponent)) = motion.zip(opponent_distance) else {
            return false;
        };
        let Some(command) = ball.command_velocity else {
            return false;
        };

        let physical = sub(motion.observed_ball_velocity, motion.player_velocity);
        let speed = length(physical);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let hysteresis = (speed * motion.latest.dt * 0.25).max(0.35);
        // unchanged roles need a full observed trip to the opponent, not a self-curve.
        let returned = opponent.is_finite()
            && opponent > 2.0 + ball.radius
            && (spatial_return || self.outbound_peak_distance.is_some_and(|peak| peak.is_finite() && peak >= opponent))
            && motion.distinct_segments >= 2
            && (0.0..=50.0).contains(&motion.observation_age_ms)
            && valid_vec(physical)
            && speed >= 5.0
            && motion.latest.closing >= threshold
            && closing(relative, physical) >= speed * 0.7
            && valid_vec(command)
            && length(command) >= 5.0
            && closing(relative, command) >= length(command) * 0.7
            && (spatial_return
                || self
                    .cooldown_outbound
                    .is_some_and(|outbound| dot(normalized(outbound), normalized(command)) < -0.5))
            && self.reentry_separated(length(relative), hysteresis);
        if !returned {
            return false;
        }

        self.advance_pass(length(relative));
        self.return_confirmed = true;
        self.cooldown_return_rearmed = true;
        // unchanged roles can still deliver this same cycle after the physical return.
        self.outbound_overlap_generation = Some(self.pass_generation);
        self.outbound_overlap_until = None;
        self.outbound_overlap_departed = false;

        true

    }
}
