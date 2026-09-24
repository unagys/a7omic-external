impl AutoParryEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_inner(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        now: Instant,
    ) -> Result<BallTelemetryDto, String> {
        let read_started = Instant::now();
        let cooldown = if activity.external2_mode || activity.input_allowed {
            self.cooldown.read(process, local_player, now)
        } else {
            (CooldownState::Inactive, false)
        };
        self.block_cooldown_known = cooldown.0.known();
        self.block_cooldown_active = cooldown.0.active();
        self.cooldown_rescue_allowed = cooldown.1;
        self.cooldown_rescue_key = (activity.external2_mode || activity.input_allowed)
            .then_some(self.cooldown.rescue_key)
            .flatten();
        let physical_ability_key_down = activity.input_allowed
            && self
                .cooldown_rescue_key
                .is_some_and(crate::runtime::physical_key_down);
        if physical_ability_key_down {
            self.cooldown.refresh_ability_name(process, local_player);
        }
        self.ability_press.observe(
            activity.input_allowed,
            physical_ability_key_down,
            self.cooldown.ability_name.as_deref(),
            now,
        );
        self.update_input_ack(now);
        let cooldown_read_us = read_started.elapsed().as_micros() as u64;
        let read_started = Instant::now();
        let player = self
            .cache
            .read_player(process, workspace, local_player, now)?;
        let local_name = player.as_ref().map(|value| value.name.as_str());
        let player_read_us = read_started.elapsed().as_micros() as u64;
        let read_started = Instant::now();
        let ball = self.cache.read_ball(process, workspace, local_name, now)?;
        let ball_read_us = read_started.elapsed().as_micros() as u64;
        let mut telemetry = BallTelemetryDto {
            timings: DecisionTimings {
                cooldown_read_us,
                player_read_us,
                ball_read_us,
                ..Default::default()
            },
            ping_ms,
            closest_player_distance: activity.closest_player_distance,
            local_player: player.as_ref().map(|value| value.name.clone()),
            local_alive: player.as_ref().is_some_and(|value| value.alive),
            block_cooldown_known: self.block_cooldown_known,
            block_cooldown_active: self.block_cooldown_active,
            block_cooldown_component: self.cooldown.component,
            ability_cooldown_component: self.cooldown.ability_component,
            cooldown_rescue_available: self.cooldown_rescue_allowed,
            cooldown_rescue_key: self.cooldown_rescue_key,
            cooldown_rescue_sent: self.cooldown_rescue_generation == Some(self.pass_generation),
            auto_curve_active: activity.auto_curve,
            last_input_result: self.last_input_result.clone(),
            input_receipt: self.last_input_receipt,
            input_key: self.last_input_key,
            action_sequence: self.last_action_sequence,
            pass_generation: self.pass_generation,
            pass_phase: self.pass_phase.as_str().to_string(),
            dribble_support_mode: DribbleSupportMode::HeuristicOnly.as_str().to_string(),
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        let Some(player) = player else {
            self.cache.clear_slashes_fury_counter();
            self.reset_tracking();
            telemetry.decision = "local_player_unavailable".to_string();
            return Ok(telemetry);
        };
        if !player.alive {
            self.cache.clear_slashes_fury_counter();
            self.reset_tracking();
            telemetry.decision = "local_player_inactive".to_string();
            return Ok(telemetry);
        }
        let Some(player_position) = player.position else {
            self.cache.clear_slashes_fury_counter();
            telemetry.decision = "local_root_unavailable".to_string();
            return Ok(telemetry);
        };
        self.sync_player(player.model);
        let signals = if activity.scan_special_signals {
            self.cache.read_signals(
                process,
                workspace,
                player.model,
                ball.as_ref().map(|ball| ball.address).unwrap_or_default(),
                player_position,
                activity.aerodynamic_slash_detection,
                now,
            )
        } else {
            SpecialSignals::default()
        };
        telemetry.singularity_active = signals.singularity;
        telemetry.bounty_active = signals.bounty;
        telemetry.aerodynamic_slash_active = signals.aerodynamic_slash;
        telemetry.telekinesis_active = signals.telekinesis;
        telemetry.freeze_active = signals.freeze;
        telemetry.martyrdom_active = signals.martyrdom;
        telemetry.phantom_active = signals.phantom;
        telemetry.pulse_active = signals.pulse;
        let Some(ball) = ball else {
            self.cache.clear_slashes_fury_counter();
            self.ball_missing_since.get_or_insert(now);
            telemetry.pass_generation = self.pass_generation;
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            return Ok(telemetry);
        };
        telemetry.ball_id = Some(format!("{:016x}", ball.address));
        telemetry.ball_name = Some(ball.name.clone());
        telemetry.target = Some(ball.target.clone());
        telemetry.from = ball.from.clone();
        telemetry.real_ball = true;
        telemetry.position = Some(ball.position);
        telemetry.ball_radius = Some(ball.radius);
        telemetry.velocity = Some(ball.reported_velocity);
        telemetry.reported_velocity_valid = ball.reported_velocity_valid;
        telemetry.command_velocity = ball.command_velocity;
        telemetry.command_speed = ball.command_velocity.map(length);
        telemetry.command_velocity_valid = ball.command_velocity.is_some();
        telemetry.speed = Some(
            length(ball.reported_velocity)
                .max(ball.command_velocity.map(length).unwrap_or_default()),
        );
        telemetry.local_target = !ball.target.is_empty() && ball.target == player.name;
        telemetry.target_state = effective_target_state(telemetry.local_target, self.pass_phase);
        telemetry.snapshot_consistent = ball.snapshot_consistent;
        self.sync_ball(ball.address, now);
        let ability_state_known = self.cooldown.ability_component.is_some();
        let ability_active = self
            .cooldown
            .ability_component
            .is_some_and(external2_cooldown_active);
        let ability_ready = ability_state_known && !ability_active;
        let buffered_ability_press = self
            .ability_press
            .take(self.cooldown.ability_name.as_deref(), now);
        let ability_key_down = physical_ability_key_down || buffered_ability_press;
        let dribble = self.dribble.update(
            DribbleObservation {
                scope: DribbleScope {
                    local_model: player.model,
                    ball_address: ball.address,
                    ball_generation: self.ball_generation,
                },
                observed_at: now,
                ball_position: ball.position,
                measured_velocity: ball
                    .reported_velocity_valid
                    .then_some(ball.reported_velocity),
                local_position: player_position,
                target: (!ball.target.is_empty()).then_some(ball.target.as_str()),
                local_target: telemetry.local_target,
                snapshot_consistent: ball.snapshot_consistent,
                partial_read: false,
                discontinuity: !ball.snapshot_consistent,
                input_allowed: activity.input_allowed,
                ability_key_down,
                ability_state_known,
                ability_ready,
                ability_active,
                ability_name: self.cooldown.ability_name.as_deref(),
            },
            DribbleConfig {
                support_mode: DribbleSupportMode::HeuristicOnly,
                ..Default::default()
            },
        );
        dribble.apply(&mut telemetry);
        let slashes_fury_equipped = self
            .cooldown
            .ability_name
            .as_deref()
            .is_some_and(slashes_fury_ability);
        let slashes_fury_takeover_started = dribble.hold_parry
            && matches!(
                dribble.reason_code,
                "ability_trigger_confirmed" | "ability_outbound_observed"
            );
        telemetry.slashes_fury_triggered =
            slashes_fury_equipped && (buffered_ability_press || slashes_fury_takeover_started);
        let slashes_fury_probe = activity.slashes_fury && slashes_fury_equipped;
        if slashes_fury_probe && activity.input_allowed {
            let slashes_fury_wide_search =
                telemetry.slashes_fury_triggered || slashes_fury_takeover_started || ability_active;
            let counter_read_started = Instant::now();
            telemetry.slashes_fury_counter = self.cache.read_slashes_fury_counter(
                process,
                ball.address,
                player.model,
                local_player,
                slashes_fury_wide_search,
                now,
            );
            telemetry.timings.slashes_fury_counter_read_us =
                counter_read_started.elapsed().as_micros() as u64;
        } else {
            self.cache.clear_slashes_fury_counter();
        }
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
            self.command
                .project(ball.address, ball.position, ball.command_velocity, now);
        let observed_relative = sub(ball.position, player_position);
        telemetry.relative_position = Some(observed_relative);
        let command_relative = sub(projected_ball_position, player_position);
        let distinct_motion = self.motion.push(
            ball.address,
            ball.position,
            player_position,
            ball.reported_velocity,
            now,
        );
        let command_changed = self.command_evidence_changed(ball.command_velocity);
        let current_relative = source_relative(
            observed_relative,
            command_relative,
            command_projected,
            activity.external2_mode,
        );
        let current_distance = length(current_relative);
        let observation_age_ms = self.motion.observation_age_ms(now).unwrap_or(0.0);
        let generation_before = self.pass_generation;
        let contact_radius = target_contact_radius(
            player.fallback_radius,
            ball.radius,
            ping_ms,
            observation_age_ms,
        );
        let contact_ready =
            target_contact_ready(telemetry.local_target, current_distance, contact_radius);
        let estimate = self.motion.estimate(now);
        if dribble.hold_parry {
            if dribble.motion_phase == DribbleMotionPhase::OutboundCandidate {
                self.observe_outbound_distance(current_distance);
            }
            self.defer_intent();
            telemetry.distance = Some(current_distance);
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            telemetry.decision = "ability_takeover_hold".to_string();
            return Ok(telemetry);
        }
        let predictive_hold = activity.external2_mode
            && self.hold_predictive_return(telemetry.local_target, estimate, now);
        if !predictive_hold {
            telemetry.dribble_rearmed = self.sync_dribble_return(
                &dribble,
                telemetry.local_target,
                length(observed_relative),
            );
            let target_changed = telemetry.local_target != self.last_local_target;
            let origin_returned =
                activity.external2_mode && self.origin_returned(&ball, &player.name);
            self.sync_target_pass(telemetry.local_target, length(observed_relative), now);
            if command_changed || target_changed {
                self.sync_command_pass(
                    observed_relative,
                    ball.command_velocity,
                    telemetry.local_target,
                );
            }
            if distinct_motion && let Some(estimate) = estimate {
                self.sync_pass(estimate, telemetry.local_target);
            }
            self.observe_physical_ack(
                &ball,
                &player.name,
                observed_relative,
                estimate,
                distinct_motion,
                now,
            );
            if activity.external2_mode {
                telemetry.origin_rearmed =
                    self.sync_origin_return(&ball, &player.name, observed_relative, estimate);
                telemetry.cooldown_rearmed =
                    self.sync_cooldown_return(&ball, &player.name, observed_relative);
                self.sync_curved_return(
                    target_changed && telemetry.local_target,
                    observed_relative,
                    ball.command_velocity,
                    estimate,
                );
                self.sync_retarget(
                    telemetry.local_target,
                    command_changed,
                    observed_relative,
                    ball.command_velocity,
                );
                self.sync_contact_return(
                    telemetry.local_target,
                    contact_ready,
                    length(observed_relative),
                    estimate,
                );
            }
            self.sync_stationary_target(
                telemetry.local_target,
                contact_ready,
                current_distance,
                now,
            );
            self.return_confirmed |= origin_returned;
        }
        if self.pass_generation != generation_before {
            self.mark_clash(now);
        }
        // rearm clears timing choices, so finish it before drawing this pass's radius.
        if telemetry.local_target {
            self.ensure_generation(settings, activity.humanizer);
        }
        let source_velocity = source_velocity(
            ball.reported_velocity,
            ball.command_velocity,
            activity.external2_mode,
        );
        let source_speed = length(source_velocity);
        let source_velocity_valid = if activity.external2_mode {
            ball.reported_velocity_valid
        } else {
            ball.reported_velocity_valid || ball.command_velocity.is_some()
        };
        let source_inbound = source_velocity_valid
            && source_speed >= 5.0
            && closing(current_relative, source_velocity) > 5.0;
        let curve_observation = CurveObservation {
            ball: ball.address,
            target: &ball.target,
            relative: observed_relative,
            velocity: estimate
                .filter(|estimate| estimate.distinct_segments > 0)
                .map(|estimate| {
                    if estimate.reported_trusted {
                        estimate.raw_velocity.unwrap_or(estimate.latest_velocity)
                    } else {
                        estimate.latest_velocity
                    }
                })
                .or_else(|| {
                    ball.reported_velocity_valid.then_some(sub(
                        ball.reported_velocity,
                        estimate
                            .map(|estimate| estimate.player_velocity)
                            .unwrap_or_default(),
                    ))
                }),
            radius: fallback_geometry(player.fallback_radius, ball.radius, 0.25).bounding_radius(),
            coherent: ball.snapshot_consistent,
            now,
        };
        let source_curve = self.source_curve.observe(curve_observation);
        let humanizer_distance = if activity.humanizer && estimate.is_some() {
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
        let source_trigger_distance =
            humanized_trigger_distance(source_distance, humanizer_distance);
        telemetry.humanizer_offset_studs = activity.humanizer.then_some(humanizer_distance);
        let source_distance_ready = telemetry.local_target
            && current_distance <= source_trigger_distance
            && (!activity.external2_mode || source_inbound);
        let source_ready = source_distance_ready;
        telemetry.curve_multiplier = activity
            .external2_mode
            .then_some(source_distance_multiplier);
        telemetry.accuracy_chance = self.accuracy_chance;
        // spam and legacy ball stats consume the reported-source dot.
        telemetry.approach_dot = Some(if source_speed >= 0.001 {
            dot(
                normalized(sub(player_position, ball.position)),
                normalized(source_velocity),
            )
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
        let reported_speed = length(ball.reported_velocity);
        let command_speed = ball.command_velocity.map(length).unwrap_or_default();
        let clash_distance =
            clash_radius_with_tuning(reported_speed.max(command_speed), ping_ms, &self.tuning);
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
                render_fps,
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
            render_fps,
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
use super::*;
