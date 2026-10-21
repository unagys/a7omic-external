use super::*;

impl AutoParryEngine {
    pub(crate) fn sync_predictive_return(
        &mut self,
        ball: &BallState,
        local: &str,
        motion: MotionEstimate,
        curve: CurveResult,
        geometry: CollisionGeometry,
        closest_player_distance: Option<f32>,
        return_lead: f32,
    ) -> bool {

        let armed_return = self.pending_return_generation == Some(self.pass_generation)
            && self.pass_phase == PassPhase::Armed
            && self.fired_generation != Some(self.pass_generation)
            && self.return_target.as_ref().is_some_and(|target| target.name == ball.target);

        // a verified return survives a tick that cannot dispatch yet.
        if (armed_return
            || (self.predictive_return
                && self.pass_phase == PassPhase::Committed
                && self.predictive_generation == Some(self.pass_generation)
                && self.fired_generation == Some(self.pass_generation)
                && matches!(
                    self.input_ack_state,
                    InputAckState::PendingPrimary | InputAckState::PendingRetry
                )))
            && self.tracked_ball == Some(ball.address)
            && ball.snapshot_consistent
            && !ball.target.is_empty()
            && ball.target != local
            && ball.from.as_deref() == Some(local)
            && motion.distinct_segments > 0
            && (0.0..=80.0).contains(&motion.observation_age_ms)
            && motion.latest.closing > 5.0
            && closing(motion.relative, sub(motion.observed_ball_velocity, motion.player_velocity)) > 5.0
            && curve.valid
            && !curve.rejected
            && (0.0..=80.0).contains(&curve.sample_age_ms)
            && curve.dot >= 0.7
        {

            self.predictive_return = true;
            return true;

        }

        self.pending_return_generation = None;
        self.predictive_return = false;

        let outbound_reach = self
            .outbound_peak_distance
            .filter(|peak| peak.is_finite() && *peak >= 0.0)
            .unwrap_or_else(|| length(motion.relative))
            + geometry.bounding_radius();
        let departure_observed = self.outbound_motion_seen
            || (self.input_ack_state == InputAckState::Acknowledged
                && self.origin_turn_seen
                // a role edge without outbound motion must still reach the opponent.
                && closest_player_distance.is_some_and(|distance| {
                    distance.is_finite() && (0.0..=outbound_reach).contains(&distance)
                }));
        let close_clash = self
            .pass_min_distance
            .zip(self.outbound_peak_distance)
            .is_some_and(|(minimum, peak)| {
                peak >= minimum && peak - minimum <= self.tuning.close_clash_full_distance
            });
        let close_player = closest_player_distance.is_some_and(|distance| {
            distance.is_finite() && distance >= 0.0 && distance < self.tuning.close_clash_distance
        });
        let observed = sub(motion.observed_ball_velocity, motion.player_velocity);
        let observed_speed = length(observed);

        let coherent_return = self.outbound_motion_seen
            && self.tracked_ball == Some(ball.address)
            && self
                .last_input_receipt
                .is_some_and(|receipt| {
                    receipt.sent > 0 && self.last_action_sequence == Some(receipt.sequence)
                })
            && closest_player_distance.is_some_and(|distance| {
                distance.is_finite() && distance > geometry.bounding_radius() && distance <= outbound_reach
            })
            && (0.0..=35.0).contains(&motion.observation_age_ms)
            && curve.valid
            && !curve.rejected
            && curve.dot >= 0.7
            && (0.0..=35.0).contains(&curve.sample_age_ms)
            && valid_vec(observed)
            && observed_speed >= 5.0
            && closing(motion.relative, observed) >= observed_speed * 0.7
            && ball.command_velocity.is_some_and(|command| {
                valid_vec(command) && length(command) >= 5.0
                    // a verified opponent bounce can precede the command's return update.
                    && closing(motion.relative, command).abs() >= length(command) * 0.7
            });

        let observed_return = (self.input_ack_state == InputAckState::Acknowledged || coherent_return)
            // reaching the opponent stays proven while the ball comes back.
            && closest_player_distance.is_some_and(|distance| {
                distance.is_finite()
                    && distance >= 0.0
                    && distance <= self.tuning.close_clash_distance.max(outbound_reach)
            })
            && motion.observation_age_ms <= 80.0
            && curve.valid
            && !curve.rejected
            && curve.sample_age_ms <= 80.0
            && curve.dot >= 0.7;

        let eligible = self.pass_phase == PassPhase::OutboundProof
            && self.fired_generation == Some(self.pass_generation)
            && self.opponent_reached
            && self.return_target.as_ref().is_some_and(|target| target.name == ball.target)
            && self.target_departed
            && self.departure_proven
            && departure_observed
            && ((close_clash && close_player) || observed_return)
            && ball.snapshot_consistent
            && !ball.target.is_empty()
            && ball.target != local
            && ball.from.as_deref() == Some(local)
            && ball.reported_velocity_valid
            && motion.distinct_segments >= 2;

        let Some(command) = ball
            .command_velocity
            .filter(|value| valid_vec(*value) && length(*value) >= 5.0)
            .filter(|_| eligible)
        else {
            return false;
        };

        let physical = if observed_return {
            sub(motion.observed_ball_velocity, motion.player_velocity)
        } else {
            sub(ball.reported_velocity, motion.player_velocity)
        };
        let physical_speed = length(physical);
        if !valid_vec(physical) || physical_speed < 5.0 {
            return false;
        }

        let physical_threshold = (physical_speed * 0.12).max(self.tuning.pass_radial_minimum);
        let command_threshold = (length(command) * 0.12).max(self.tuning.pass_radial_minimum);
        let physical_closing = closing(motion.relative, physical);
        let physical_alignment = physical_closing / physical_speed;
        let command_outbound = closing(motion.relative, command) <= -command_threshold;
        let directions_reversed = dot(normalized(command), normalized(physical)) < -0.1;
        let physical_inbound = physical_alignment >= 0.7
            && physical_closing >= physical_threshold
            && motion.latest.closing >= physical_threshold;
        let vertical_reachable = motion.relative.y.abs() <= geometry.bounding_radius();

        // distant self-curves need an immediate deadline before spending the block.
        let horizon = if coherent_return && return_lead.is_finite() && return_lead > 0.0 {
            return_lead.min(self.tuning.maximum_lead_ms / 1_000.0)
        } else if length(motion.relative) <= self.tuning.close_clash_distance {
            0.120
        } else {
            (self.tuning.minimum_lead_ms / 1_000.0).min(0.120)
        };
        let imminent = vertical_reachable
            && (geometry.contains(motion.relative) || geometry.ray_toi(motion.relative, physical, horizon).is_some());

        // a fully observed return can have its command updated before its target label.
        if (!(command_outbound && directions_reversed) && !coherent_return) || !physical_inbound || !imminent {
            return false;
        }

        self.advance_pass(length(motion.relative));
        self.predictive_return = true;
        self.pending_return_generation = Some(self.pass_generation);

        true

    }
}
