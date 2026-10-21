use super::*;

mod physical;
mod predictive;

impl AutoParryEngine {
    pub(crate) fn set_return_target(&mut self, selected: Option<&crate::games::bladeball::target::CursorTarget>) {

        if let Some(reader) = self.cache.parry_reader.as_ref() {

            let same =
                self.return_target.as_ref().zip(selected).is_some_and(|(current, selected)| {
                    current.same_identity(selected) && current.name == selected.name
                });
            reader.set_target(selected.map_or(0, |target| target.character_address), !same);

        }
        if let Some((current, selected)) = self.return_target.as_mut().zip(selected)
            && current.same_identity(selected)
            && current.name == selected.name
        {

            current.position = selected.position;
            current.sampled_at_ms = selected.sampled_at_ms;
            return;

        }
        self.return_target = selected.cloned();
        self.opponent_reached = false;
        self.opponent_sample = None;
        self.clear_opponents();

    }

    pub(crate) fn observe_return_target(
        &mut self,
        ball: &BallState,
        local: &str,
        player_radius: f32,
        now_ms: u64,
        now: Instant,
    ) {

        let delayed_departure =
            self.pass_phase == PassPhase::OutboundProof && self.departure_proven && self.outbound_motion_seen;
        let target = self.return_target.as_ref().filter(|target| {

            // contact can precede the replicated departure, but cannot open an input itself.
            let roles_match = (target.name == ball.target && ball.from.as_deref() == Some(local))
                || (delayed_departure
                    && ball.target == local
                    && ball.from.as_deref() == Some(target.name.as_str()));
            target.player_address != 0
                && target.character_address != 0
                && roles_match
                && target.name != local
                && now_ms.checked_sub(target.sampled_at_ms).is_some_and(|age| {
                    age <= crate::games::bladeball::target::target_max_age_ms
                })

        });
        let shape = target.and_then(|target| {
            self.cache
                .parry_reader
                .as_ref()
                .and_then(|reader| reader.poll_target(target.character_address, Instant::now()))
        });
        let position = shape
            .map(|shape| shape.position)
            .or_else(|| {
            target
                .and_then(|target| target.position)
                .filter(|value| valid_vec(*value))
        });
        let eligible = self.tracked_ball == Some(ball.address)
            && self.fired_generation == Some(self.pass_generation)
            && ball.snapshot_consistent
            && valid_vec(ball.position)
            && player_radius.is_finite()
            && ball.radius.is_finite();
        let Some(position) = position.filter(|_| eligible) else {

            self.opponent_sample = None;
            return;

        };
        let relative = sub(ball.position, position);
        // the opponent's parry collider can be much larger than our root part.
        let geometry = shape
            .and_then(|shape| CollisionGeometry::obb(shape.rotation, shape.size, ball.radius, 0.25))
            .unwrap_or_else(|| fallback_geometry(player_radius, ball.radius, 0.25));
        let crossed = self.opponent_sample.is_some_and(|(previous, sampled_at)| {
            now.checked_duration_since(sampled_at)
                .filter(|age| !age.is_zero() && *age <= Duration::from_millis(50))
                .is_some_and(|age| {
                    geometry
                        .segment_toi(previous, relative, age.as_secs_f32())
                        .is_some()
                })
        });
        // radial distance from us cannot prove that a curved ball reached its opponent.
        self.opponent_reached |= geometry.contains(relative) || crossed;
        self.opponent_sample = Some((relative, now));

    }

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
            if self.pass_phase == PassPhase::Armed
                && self.fired_generation != Some(self.pass_generation)
                && self.outbound_overlap_generation == Some(self.pass_generation)
                && self.outbound_overlap_until.is_none()
            {
                return false;
            }
            self.outbound_overlap_generation = None;
            self.outbound_overlap_until = None;
            self.outbound_overlap_departed = false;
            return false;

        }
        let outbound_overlap = self.outbound_overlap_generation == Some(self.pass_generation);
        if outbound_overlap {

            let current = self.outbound_overlap_until.is_none_or(|until| now <= until);
            if !current {

                self.predictive_generation = None;
                self.outbound_overlap_generation = None;
                self.outbound_overlap_until = None;
                self.outbound_overlap_departed = false;
                self.predictive_return = false;
                return false;

            }
            if !local_target {
                self.outbound_overlap_departed = true;
            }
            if self.outbound_overlap_until.is_some() && (!local_target || !self.outbound_overlap_departed) {

                self.predictive_return = true;
                self.last_local_target = local_target;
                return true;

            }

        }
        let outbound = motion.is_some_and(|motion| {

            let speed = motion.latest.speed.max(motion.relative_speed);
            let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
            motion.distinct_segments > 0
                && motion.latest.closing <= -threshold
                && closing(motion.relative, motion.observed_ball_velocity) <= -threshold

        });
        let returned = self.pass_phase == PassPhase::OutboundProof
            && self.departure_proven
            && self.outbound_motion_seen
            // a near-self loop still belongs to the pending predictive input.
            && self.opponent_reached
            && motion.is_some_and(|motion| {

                let speed = motion.latest.speed.max(motion.relative_speed);
                let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
                let hysteresis = (speed * motion.latest.dt * 0.25).max(0.35);
                motion.distinct_segments > 0
                    && motion.latest.closing >= threshold
                    && closing(
                        motion.relative,
                        sub(motion.observed_ball_velocity, motion.player_velocity),
                    ) >= threshold
                    && self.reentry_separated(length(motion.relative), hysteresis)

            });
        if returned {

            // a complete physical return can replace a target edge that never arrived.
            self.predictive_generation = None;
            self.predictive_return = false;
            return false;

        }
        if local_target && (!outbound_overlap || self.outbound_overlap_departed) {

            // this is the delayed target edge for the input we already sent.
            self.predictive_generation = None;
            self.outbound_overlap_generation = None;
            self.outbound_overlap_until = None;
            self.outbound_overlap_departed = false;
            self.predictive_return = false;
            self.last_local_target = true;
            self.target_departed = false;
            self.origin_departed = false;
            // the next tick must not replay the command proof from this consumed cycle.
            self.origin_outbound = None;
            self.origin_turn_seen = false;
            self.cooldown_outbound = None;
            self.return_confirmed = true;
            return true;

        }
        if outbound {

            // keep the spent input bound to its delayed target edge after the bounce.
            if !outbound_overlap {

                self.outbound_overlap_until = None;
                self.outbound_overlap_departed = false;

            }
            self.predictive_return = false;
            return false;

        }
        self.predictive_return = true;
        self.last_local_target = local_target;
        true

    }

    pub(crate) fn arm_outbound_overlap(&mut self, telemetry: &mut BallTelemetryDto, now: Instant) -> bool {

        let acknowledged_outbound =
            self.pass_phase == PassPhase::OutboundProof && self.input_ack_state == InputAckState::Acknowledged;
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
        self.outbound_overlap_until = Some(now + outbound_overlap_window);
        self.outbound_overlap_departed = !telemetry.local_target;
        telemetry.pass_generation = self.pass_generation;
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.predictive_return = true;
        telemetry.target_state = "predicted_return".to_string();
        telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
        true

    }

    pub(crate) fn origin_returned(&self, ball: &BallState, local: &str) -> bool {

        self.origin_departed
            && ball.snapshot_consistent
            && ball.target == local
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != local)

    }

    pub(crate) fn physical_turn_lead(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        deadline: f32,
    ) -> f32 {

        if self.return_confirmed {
            return deadline;
        }
        self.latency.turn_guard_lead_with_tuning(now, ping_ms, game_fps, &self.tuning)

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
        let reversed =
            self.origin_outbound.is_some_and(|outbound| dot(normalized(outbound), normalized(command)) < 0.0);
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
