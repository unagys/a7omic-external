use super::*;

impl AutoParryEngine {
    pub(crate) fn hold_predictive_return(
        &mut self,
        local_target: bool,
        motion: Option<MotionEstimate>,
        now: Instant,
    ) -> bool {
        let pending = self.predictive_generation == Some(self.pass_generation)
            && self.fired_generation == Some(self.pass_generation);
        if !pending {
            self.predictive_generation = None;
            self.outbound_overlap_generation = None;
            self.outbound_overlap_until = None;
            self.outbound_overlap_departed = false;
            self.outbound_overlap_started_local = false;
            return false;
        }
        let outbound_overlap = self.outbound_overlap_generation == Some(self.pass_generation);
        if outbound_overlap {
            let current = self
                .outbound_overlap_until
                .is_some_and(|until| now <= until);
            if !current {
                self.predictive_generation = None;
                self.outbound_overlap_generation = None;
                self.outbound_overlap_until = None;
                self.outbound_overlap_departed = false;
                self.outbound_overlap_started_local = false;
                self.predictive_return = false;
                return false;
            }
            if !local_target {
                self.outbound_overlap_departed = true;
            }
            if !local_target || !self.outbound_overlap_departed {
                self.predictive_return = true;
                self.last_local_target = local_target;
                return true;
            }
            if self.outbound_overlap_started_local {
                let distance = motion
                    .map(|motion| length(motion.relative))
                    .or(self.committed_distance)
                    .or(self.pass_min_distance)
                    .unwrap_or_default();
                self.last_local_target = true;
                self.advance_pass(distance);
                return false;
            }
        }
        let outbound = motion.is_some_and(|motion| {
            let speed = motion.latest.speed.max(motion.relative_speed);
            let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
            motion.distinct_segments > 0
                && motion.latest.closing <= -threshold
                && closing(motion.relative, motion.observed_ball_velocity) <= -threshold
        });
        if local_target {
            // this is the delayed target edge for the input we already sent.
            self.predictive_generation = None;
            self.outbound_overlap_generation = None;
            self.outbound_overlap_until = None;
            self.outbound_overlap_departed = false;
            self.outbound_overlap_started_local = false;
            self.predictive_return = false;
            self.last_local_target = true;
            self.target_departed = false;
            self.origin_departed = false;
            self.return_confirmed = true;
            return true;
        }
        if outbound {
            // the bounce itself also confirms the input when the target edge is skipped.
            self.predictive_generation = None;
            self.outbound_overlap_generation = None;
            self.outbound_overlap_until = None;
            self.outbound_overlap_departed = false;
            self.outbound_overlap_started_local = false;
            self.predictive_return = false;
            return false;
        }
        self.predictive_return = true;
        self.last_local_target = false;
        true
    }

    pub(crate) fn arm_outbound_overlap(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        now: Instant,
    ) -> bool {
        let acknowledged_outbound = self.pass_phase == PassPhase::OutboundProof
            && self.input_ack_state == InputAckState::Acknowledged;
        let proven_target_departure = self.pass_phase == PassPhase::OutboundProof
            && self.outbound_motion_seen
            && !telemetry.local_target
            && telemetry
                .from
                .as_deref()
                .zip(telemetry.local_player.as_deref())
                .is_some_and(|(from, local)| from == local);
        if (!acknowledged_outbound && !proven_target_departure)
            || self.fired_generation != Some(self.pass_generation)
            || self.outbound_overlap_generation == Some(self.pass_generation)
        {
            return false;
        }
        let distance = telemetry.distance.unwrap_or_default();
        self.advance_pass(distance);
        self.predictive_return = true;
        self.outbound_overlap_generation = Some(self.pass_generation);
        self.outbound_overlap_until = Some(now + __OUTBOUND_OVERLAP_WINDOW);
        self.outbound_overlap_departed = !telemetry.local_target;
        self.outbound_overlap_started_local = telemetry.local_target;
        telemetry.pass_generation = self.pass_generation;
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.predictive_return = true;
        telemetry.target_state = "predicted_return".to_string();
        telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
        true
    }

    pub(crate) fn sync_predictive_return(
        &mut self,
        ball: &BallState,
        local: &str,
        motion: MotionEstimate,
        curve: CurveResult,
        geometry: CollisionGeometry,
        closest_player_distance: Option<f32>,
    ) -> bool {
        self.predictive_return = false;
        let departure_observed = self.outbound_motion_seen
            || (self.input_ack_state == InputAckState::Acknowledged && self.origin_turn_seen);
        let close_clash = self
            .pass_min_distance
            .zip(self.outbound_peak_distance)
            .is_some_and(|(minimum, peak)| {
                peak >= minimum && peak - minimum <= self.tuning.close_clash_full_distance
            });
        let close_player = closest_player_distance.is_some_and(|distance| {
            distance.is_finite() && distance >= 0.0 && distance < self.tuning.close_clash_distance
        });
        let observed_return = self.input_ack_state == InputAckState::Acknowledged
            && motion.observation_age_ms <= 80.0
            && curve.valid
            && !curve.rejected
            && curve.sample_age_ms <= 80.0
            && curve.dot >= 0.7;
        let eligible = self.pass_phase == PassPhase::OutboundProof
            && self.fired_generation == Some(self.pass_generation)
            && self.target_departed
            && self.departure_proven
            && departure_observed
            && ((close_clash && close_player) || observed_return)
            && self.block_cooldown_known
            && !self.block_cooldown_active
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
        let horizon = if length(motion.relative) <= self.tuning.close_clash_distance {
            0.120
        } else {
            (self.tuning.minimum_lead_ms / 1_000.0).min(0.120)
        };
        let imminent = vertical_reachable
            && (geometry.contains(motion.relative)
                || geometry
                    .ray_toi(motion.relative, physical, horizon)
                    .is_some());
        if !command_outbound || !directions_reversed || !physical_inbound || !imminent {
            return false;
        }
        self.advance_pass(length(motion.relative));
        self.predictive_return = true;
        true
    }

    pub(crate) fn sync_cooldown_return(
        &mut self,
        ball: &BallState,
        local: &str,
        relative: Vec3,
    ) -> bool {
        let input_cycle = matches!(
            self.input_ack_state,
            InputAckState::Acknowledged
                | InputAckState::PendingPrimary
                | InputAckState::PendingRetry
        );
        let eligible = input_cycle
            && self.fired_generation == Some(self.pass_generation)
            && self.cooldown_rescue_generation != Some(self.pass_generation)
            && self.block_cooldown_known
            && ball.snapshot_consistent
            && ball.target == local
            && ball
                .from
                .as_deref()
                .is_some_and(|from| !from.is_empty() && from != local);
        let Some(command) = ball
            .command_velocity
            .filter(|v| valid_vec(*v) && length(*v) >= 5.0)
            .filter(|_| eligible)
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
        if self.block_cooldown_active && !self.cooldown_rescue_allowed {
            // the server pulse can overlap the next physical turn.
            return false;
        }
        if radial < threshold
            || !self
                .cooldown_outbound
                .is_some_and(|outbound| dot(normalized(outbound), normalized(command)) < 0.0)
        {
            return false;
        }
        // only a new command cycle after cooldown may replace a missed target edge.
        self.advance_pass(length(relative));
        self.cooldown_return_rearmed = true;
        true
    }

    pub(crate) fn origin_returned(&self, ball: &BallState, local: &str) -> bool {
        self.origin_departed
            && ball.snapshot_consistent
            && ball.target == local
            && ball
                .from
                .as_deref()
                .is_some_and(|from| !from.is_empty() && from != local)
    }

    pub(crate) fn physical_turn_lead(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        deadline: f32,
    ) -> f32 {
        if self.return_confirmed {
            return deadline;
        }
        self.latency
            .turn_guard_lead_with_tuning(now, ping_ms, render_fps, &self.tuning)
    }

    pub(crate) fn sync_origin_return(
        &mut self,
        ball: &BallState,
        local: &str,
        relative: Vec3,
        motion: Option<MotionEstimate>,
    ) -> bool {
        if !ball.snapshot_consistent {
            self.origin_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
            return false;
        }
        let Some(from) = ball.from.as_deref().filter(|value| !value.is_empty()) else {
            self.origin_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
            return false;
        };
        if from == local || ball.target != local {
            self.return_confirmed = false;
        }
        if self.fired_generation != Some(self.pass_generation) {
            return false;
        }
        if from == local && !ball.target.is_empty() && ball.target != local {
            self.origin_departed = true;
            self.return_confirmed = false;
            if motion.is_some_and(|motion| {
                let observed = sub(motion.observed_ball_velocity, motion.player_velocity);
                let reported = sub(ball.reported_velocity, motion.player_velocity);
                let strong_outbound = [observed, reported].into_iter().any(|physical| {
                    if !valid_vec(physical) {
                        return false;
                    }
                    let speed = length(physical);
                    let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
                    let radial = closing(relative, physical);
                    speed >= 5.0 && radial <= -threshold
                });
                let separated_leg = self
                    .pass_min_distance
                    .zip(self.outbound_peak_distance)
                    .is_some_and(|(minimum, peak)| {
                        peak - minimum >= self.tuning.target_reentry_distance
                    });
                // the first nonlocal sample can already be the return at clash speed.
                motion.distinct_segments > 0 && (strong_outbound || separated_leg)
            }) {
                // a target edge can lead the visual bounce. wait until the old inbound leg ends.
                self.origin_turn_seen = true;
            }
        }
        if from != local && ball.target == local && self.origin_departed {
            // both replicated roles completed a cycle, even if visual motion still points inward.
            self.target_departed = true;
            self.arm_next_pass(length(relative));
            return true;
        }
        let Some(command) = ball.command_velocity.filter(|value| length(*value) >= 5.0) else {
            return false;
        };
        let threshold = (length(command) * 0.12).max(self.tuning.pass_radial_minimum);
        if from == local {
            if closing(relative, command) <= -threshold {
                self.origin_outbound = Some(command);
            }
            return false;
        }
        let reversed = self
            .origin_outbound
            .is_some_and(|outbound| dot(normalized(outbound), normalized(command)) < 0.0);
        let incoming = closing(relative, command) >= threshold
            || motion.is_some_and(|motion| {
                let threshold = (motion.latest.speed * 0.12).max(self.tuning.pass_radial_minimum);
                motion.distinct_segments > 0
                    && motion.latest.closing >= threshold
                    && closing(relative, motion.observed_ball_velocity) >= threshold
            });
        if ball.target != local || !reversed || !incoming {
            return false;
        }
        // a replicated parrier cycle also proves a handoff when the target leg was missed.
        self.target_departed = true;
        self.arm_next_pass(length(relative));
        true
    }
}
