use super::*;

pub(super) struct TickFrameContext<'a> {
    pub(super) telemetry: BallTelemetryDto,
    pub(super) ball: &'a BallState,
    pub(super) player: &'a PlayerState,
    pub(super) dribble: &'a DribbleAssessment,
    pub(super) player_position: Vec3,
    pub(super) slashes_fury_equipped: bool,
    pub(super) reported_speed: f32,
    pub(super) command_speed: Option<f32>,
    pub(super) settings: &'a AutoParrySettings,
    pub(super) activity: FeatureActivity,
    pub(super) now: Instant,
    pub(super) ping_ms: Option<f32>,
    pub(super) game_fps: Option<f32>,
}

impl AutoParryEngine {
    pub(super) fn tick_frame(&mut self, context: TickFrameContext<'_>) -> Result<BallTelemetryDto, String> {

        let TickFrameContext {
            mut telemetry,
            ball,
            player,
            dribble,
            player_position,
            slashes_fury_equipped,
            reported_speed,
            command_speed,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
        } = context;

        if !ball.snapshot_consistent {

            self.cooldown_outbound = None;
            self.origin_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
            self.predictive_return = false;
            self.predictive_generation = None;
            telemetry.distance = Some(length(sub(ball.position, player_position)));
            telemetry.decision = "replication_transition".to_string();
            return Ok(telemetry);

        }

        if ball.target.is_empty() {

            self.cooldown_outbound = None;
            self.origin_departed = false;
            self.origin_turn_seen = false;
            self.return_confirmed = false;
            self.predictive_return = false;
            self.predictive_generation = None;
            telemetry.distance = Some(length(sub(ball.position, player_position)));
            telemetry.target_state = "unknown".to_string();
            telemetry.decision = "target_unavailable".to_string();
            return Ok(telemetry);

        }

        let (projected_ball_position, command_projected) =
            self.command.project(ball.address, ball.position, ball.command_velocity, now);
        let observed_relative = sub(ball.position, player_position);
        telemetry.relative_position = Some(observed_relative);
        let command_relative = sub(projected_ball_position, player_position);

        let distinct_motion =
            self.motion.push(ball.address, ball.position, player_position, ball.reported_velocity, now);
        telemetry.ball_displacement_age_ms = self.motion.ball_displacement_age_ms(now);

        let command_changed = self.command_evidence_changed(ball.command_velocity);
        let current_relative =
            source_relative(observed_relative, command_relative, command_projected, activity.external2_mode);
        let current_distance = length(current_relative);
        let observation_age_ms = self.motion.observation_age_ms(now).unwrap_or(0.0);
        let generation_before = self.pass_generation;
        let contact_radius = target_contact_radius(player.fallback_radius, ball.radius, ping_ms, observation_age_ms);
        let contact_ready = target_contact_ready(telemetry.local_target, current_distance, contact_radius);

        let estimate = self.motion.estimate(now);
        let measured_closing = estimate.map_or(0.0, |motion| motion.closing_high);
        let reported_closing = ball
            .reported_velocity_valid
            .then(|| closing(current_relative, ball.reported_velocity))
            .unwrap_or(0.0);
        let pending_fury = dribble.hold_parry
            && dribble.reason_code == "ability_trigger_pending"
            && dribble.ability_policy == AbilityTakeoverPolicy::BallControl
            && dribble.ability_name.as_deref().is_some_and(slashes_fury_ability);
        let urgent_fury = urgent_fury_parry(
            pending_fury,
            telemetry.local_target,
            current_distance,
            contact_radius,
            measured_closing.max(reported_closing),
        );

        if urgent_fury {

            telemetry.ability_takeover_active = false;
            telemetry.ability_takeover_reason = "urgent_local_threat".to_string();

        }

        if activity.external2_mode
            && distinct_motion
            && self.predictive_generation == Some(self.pass_generation)
            && self.fired_generation == Some(self.pass_generation)
            && let Some(estimate) = estimate
        {

            // holding a spent predictive input must not erase its observed outbound trip.
            self.observe_pass(estimate, telemetry.local_target);
            self.observe_return_target(&ball, &player.name, player.fallback_radius, unix_ms(), now);

        }

        let predictive_hold =
            activity.external2_mode && self.hold_predictive_return(telemetry.local_target, estimate, now);

        if !predictive_hold {

            telemetry.dribble_rearmed = activity.slashes_fury
                && slashes_fury_equipped
                && self.sync_fury_release(
                    self.cache.slashes_fury_terminal_at,
                    telemetry.local_target,
                    ball.from.as_deref().is_some_and(|from| from != player.name),
                    length(observed_relative),
                    target_contact_ready(telemetry.local_target, length(observed_relative), contact_radius),
                    ball.command_velocity,
                    estimate,
                );
            telemetry.dribble_rearmed |=
                self.sync_dribble_return(&dribble, telemetry.local_target, length(observed_relative));
            let target_changed = telemetry.local_target != self.last_local_target;
            let origin_returned = activity.external2_mode && self.origin_returned(&ball, &player.name);
            self.sync_target_pass(telemetry.local_target, length(observed_relative), now);
            if command_changed || target_changed {
                self.sync_command_pass(observed_relative, ball.command_velocity, telemetry.local_target);
            }
            if distinct_motion && let Some(estimate) = estimate {
                self.sync_pass(estimate, telemetry.local_target);
            }
            self.observe_return_target(&ball, &player.name, player.fallback_radius, unix_ms(), now);

            if let Some(shape) = self.return_target.as_ref().and_then(|target| {
                self.cache
                    .parry_reader
                    .as_ref()
                    .and_then(|reader| reader.poll_target(target.character_address, Instant::now()))
            }) {

                telemetry.opponent_collider_size = Some(shape.size);
                telemetry.opponent_collider_age_ms =
                    Instant::now().checked_duration_since(shape.observed).map(|age| age.as_secs_f32() * 1_000.0);

            }

            self.observe_physical_ack(&ball, &player.name, observed_relative, estimate, distinct_motion, now);

            self.command.observe_turn(
                self.pass_generation,
                self.fired_generation == Some(self.pass_generation)
                    && self.last_input_receipt.is_some_and(|receipt| receipt.sent > 0
                        && receipt.sent == receipt.requested && !receipt.partial
                        && Some(receipt.sequence) == self.last_action_sequence)
                    && !telemetry.local_target
                    && ball.command_velocity.is_some_and(|velocity| closing(observed_relative, velocity) < -5.0),
                ball.command_velocity,
                estimate
                    .filter(|_| self.outbound_motion_seen && ball.reported_velocity_valid)
                    .map(|motion| (motion.observed_ball_velocity, ball.reported_velocity)),
                now,
            );

            if activity.external2_mode {

                telemetry.origin_rearmed = self.sync_origin_return(&ball, &player.name, observed_relative, estimate);
                telemetry.cooldown_rearmed = self.sync_cooldown_return(&ball, &player.name, observed_relative)
                    || self.sync_motion_return(
                        &ball,
                        &player.name,
                        observed_relative,
                        estimate,
                        activity.closest_player_distance,
                    );
                self.sync_curved_return(
                    target_changed && telemetry.local_target,
                    observed_relative,
                    ball.command_velocity,
                    estimate,
                );
                self.sync_retarget(telemetry.local_target, command_changed, observed_relative, ball.command_velocity);
                self.sync_contact_return(telemetry.local_target, contact_ready, length(observed_relative), estimate);

            }

            self.sync_stationary_target(telemetry.local_target, contact_ready, current_distance, now);
            self.return_confirmed |= origin_returned;

        }

        if self.pass_generation != generation_before {
            self.mark_clash(now);
        }

        // ability ownership blocks input, not observation of the next trip.
        if dribble.hold_parry && !urgent_fury {

            if dribble.motion_phase == DribbleMotionPhase::OutboundCandidate {
                self.observe_outbound_distance(current_distance);
            }
            self.defer_intent();
            telemetry.distance = Some(current_distance);
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            telemetry.decision = "ability_takeover_hold".to_string();
            return Ok(telemetry);

        }

        // rearm clears timing choices, so finish it before drawing this pass's radius.
        if telemetry.local_target {
            self.ensure_generation(settings, activity.humanizer);
        }

        let source_velocity = source_velocity(ball.reported_velocity, ball.command_velocity, activity.external2_mode);
        let source_speed = length(source_velocity);
        let source_velocity_valid = if activity.external2_mode {
            ball.reported_velocity_valid
        } else {
            ball.reported_velocity_valid || ball.command_velocity.is_some()
        };
        let source_inbound =
            source_velocity_valid && source_speed >= 5.0 && closing(current_relative, source_velocity) > 5.0;

        let curve_observation = CurveObservation {
            ball: ball.address,
            target: &ball.target,
            relative: observed_relative,

            velocity: estimate
                .filter(|estimate| estimate.distinct_segments > 0)
                .map(|estimate| {
                    // bounty boosts can leave the reported direction behind the actual return.
                    if telemetry.bounty_active {
                        estimate.latest_velocity
                    } else if estimate.reported_trusted {
                        estimate.raw_velocity.unwrap_or(estimate.latest_velocity)
                    } else {
                        estimate.latest_velocity
                    }
                })
                .or_else(|| {
                    (ball.reported_velocity_valid && !telemetry.bounty_active).then_some(sub(
                        ball.reported_velocity,
                        estimate.map(|estimate| estimate.player_velocity).unwrap_or_default(),
                    ))
                }),
            radius: fallback_geometry(player.fallback_radius, ball.radius, 0.25).bounding_radius(),
            coherent: ball.snapshot_consistent,
            now,
        };
        let source_curve = self.source_curve.observe(curve_observation);

        telemetry.source_age_compensation_ms = (activity.external2_mode
            && telemetry.local_target
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.dot >= 0.75
            && estimate.is_some_and(|motion| motion.distinct_segments >= 2
                && motion.observation_age_ms <= 35.0 && motion.confidence >= 0.6
                && closing(observed_relative, motion.observed_ball_velocity) > 5.0)
            && source_inbound
            && ball.command_velocity.is_some_and(|command| {
                [
                    command,
                    sub(command, estimate.map(|motion| motion.player_velocity).unwrap_or_default()),
                ]
                .into_iter()
                .all(|velocity| closing(observed_relative, velocity) > 5.0)
            }))
        .then(|| self.command.turn_delay_ms(now))
        .flatten();

        let humanizer_distance = if activity.humanizer && !settings.multiplier_timing && estimate.is_some() {
            self.humanizer_distance
        } else {
            0.0
        };
        let source_distance_multiplier = if activity.external2_mode && telemetry.local_target {
            self.ensure_external2_curve_multiplier(settings, activity.randomized_curve_multiplier)
        } else {
            1.0
        };
        let source_distance = if activity.external2_mode {
            source_logic::external2_parry_distance(source_speed, ping_ms, settings.accuracy)
        } else {
            source_logic::parry_distance(source_speed, ping_ms, settings.accuracy)
        };
        let source_trigger_distance = humanized_trigger_distance(source_distance, humanizer_distance);

        telemetry.humanizer_offset_studs = activity.humanizer.then_some(self.humanizer_distance);
        telemetry.sampled_accuracy_multiplier = settings
            .multiplier_timing
            .then_some(self.humanizer_multiplier.unwrap_or(settings.accuracy).clamp(0.5, 2.0));

        let source_distance_ready = telemetry.local_target
            && current_distance <= source_trigger_distance
            && (!activity.external2_mode || source_inbound);
        let source_ready = source_distance_ready;
        telemetry.source_ready = Some(source_ready);
        telemetry.curve_multiplier = activity.external2_mode.then_some(source_distance_multiplier);
        telemetry.accuracy_chance = self.accuracy_chance;

        // spam and legacy ball stats consume the reported-source dot.
        telemetry.approach_dot = Some(if source_speed >= 0.001 {
            dot(normalized(sub(player_position, ball.position)), scale(source_velocity, 1.0 / source_speed))
                .clamp(-1.0, 1.0)
        } else {
            0.0
        });
        telemetry.curve_score = Some(source_curve.score);
        telemetry.curve_dot = Some(source_curve.dot);
        telemetry.curve_detected = source_curve.curved;
        telemetry.curve_rejected = source_curve.rejected;
        telemetry.curve_turn_rate = Some(source_curve.turn_rate);
        telemetry.curve_sample_age_ms = Some(source_curve.sample_age_ms);

        let command_speed = command_speed.unwrap_or_default();
        let clash_distance = clash_radius_with_tuning(reported_speed.max(command_speed), ping_ms, &self.tuning);

        let Some(estimate) = estimate else {
            return self.tick_sparse(SparseTickContext {
                telemetry,
                ball: &ball,
                player: &player,

                command_relative,
                command_projected,
                current_relative,
                current_distance,
                source_velocity,
                source_velocity_valid,
                source_speed,
                source_inbound,

                settings,
                activity,
                now,
                ping_ms,
                game_fps,

                contact_ready,
                source_curve,
                source_ready,
                source_trigger_distance,
                observation_age_ms,
                clash_distance,
                command_speed,
            });
        };

        self.tick_estimate(EstimateTickContext {
            telemetry,
            ball: &ball,
            player: &player,
            estimate,

            command_relative,
            command_projected,
            current_distance,
            source_distance_multiplier,

            settings,
            activity,
            now,
            ping_ms,
            game_fps,

            contact_ready,
            source_curve,
            source_ready,
            source_inbound,
            source_trigger_distance,
            contact_radius,
            command_speed,
        })

    }
}
