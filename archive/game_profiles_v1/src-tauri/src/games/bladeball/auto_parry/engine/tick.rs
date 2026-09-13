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
        let cooldown = if activity.external2_mode {
            self.cooldown.read(process, local_player, now)
        } else {
            (false, false)
        };
        self.block_cooldown_active = cooldown.0;
        self.cooldown_rescue_allowed = cooldown.1;
        self.update_input_ack(now);
        let player = self
            .cache
            .read_player(process, workspace, local_player, now)?;
        let local_name = player.as_ref().map(|value| value.name.as_str());
        let ball = self.cache.read_ball(process, workspace, local_name, now)?;
        let mut telemetry = BallTelemetryDto {
            ping_ms,
            local_player: player.as_ref().map(|value| value.name.clone()),
            local_alive: player.as_ref().is_some_and(|value| value.alive),
            block_cooldown_active: self.block_cooldown_active,
            cooldown_rescue_available: self.cooldown_rescue_allowed,
            cooldown_rescue_sent: self.cooldown_rescue_generation == Some(self.pass_generation),
            auto_curve_active: activity.auto_curve,
            last_input_result: self.last_input_result.clone(),
            action_sequence: self.last_action_sequence,
            pass_generation: self.pass_generation,
            pass_phase: self.pass_phase.as_str().to_string(),
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        let Some(player) = player else {
            self.reset_tracking();
            telemetry.decision = "local_player_unavailable".to_string();
            return Ok(telemetry);
        };
        if !player.alive {
            self.reset_tracking();
            telemetry.decision = "local_player_inactive".to_string();
            return Ok(telemetry);
        }
        let Some(player_position) = player.position else {
            telemetry.decision = "local_root_unavailable".to_string();
            return Ok(telemetry);
        };
        let Some(ball) = ball else {
            self.ball_missing_since.get_or_insert(now);
            telemetry.pass_generation = self.pass_generation;
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            return Ok(telemetry);
        };
        telemetry.ball_id = Some(format!("{:016x}", ball.address));
        telemetry.ball_name = Some(ball.name.clone());
        telemetry.target = Some(ball.target.clone());
        telemetry.real_ball = true;
        telemetry.position = Some(ball.position);
        telemetry.velocity = Some(ball.reported_velocity);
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
        let signals = if activity.scan_special_signals {
            self.cache
                .read_signals(process, player.model, ball.address, now)
        } else {
            SpecialSignals::default()
        };
        telemetry.singularity_active = signals.singularity;
        telemetry.dribble_active = signals.dribble;
        telemetry.bounty_active = signals.bounty;
        telemetry.aerodynamic_slash_active = signals.aerodynamic_slash;
        telemetry.telekinesis_active = signals.telekinesis;
        telemetry.freeze_active = signals.freeze;
        telemetry.martyrdom_active = signals.martyrdom;
        telemetry.phantom_active = signals.phantom;
        telemetry.pulse_active = signals.pulse;

        self.sync_ball(ball.address, now);
        if !ball.snapshot_consistent {
            telemetry.distance = Some(length(sub(ball.position, player_position)));
            telemetry.decision = "replication_transition".to_string();
            return Ok(telemetry);
        }
        let (projected_ball_position, command_projected) =
            self.command
                .project(ball.address, ball.position, ball.command_velocity, now);
        let observed_relative = sub(ball.position, player_position);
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
        if activity.external2_mode {
            self.sync_external2_latch(&ball.target, current_distance, now);
        }
        let physical_rearm_allowed = self.physical_rearm_allowed(activity.external2_mode);
        if physical_rearm_allowed {
            self.sync_target_pass(telemetry.local_target, current_distance, now);
        }
        if self.pass_generation != generation_before {
            self.mark_clash(now);
        }
        if telemetry.local_target {
            self.ensure_generation(settings, activity.humanizer);
        }
        let source_velocity = source_velocity(
            ball.reported_velocity,
            ball.command_velocity,
            activity.external2_mode,
        );
        let source_speed = length(source_velocity);
        let curve_observation = CurveObservation {
            ball: ball.address,
            velocity: source_velocity,
            distance: current_distance,
            ball_position: ball.position,
            player_position,
            ping_ms: ping_ms.unwrap_or_default(),
            now,
        };
        let source_curve = if activity.external2_mode {
            self.source_curve.observe_external2(
                curve_observation,
                &ball.target,
                settings.dot_protection,
            )
        } else {
            self.source_curve.observe(curve_observation)
        };
        let humanizer_offset = if activity.humanizer {
            self.humanizer_distance
        } else {
            0.0
        };
        let source_distance_multiplier = if activity.external2_mode && telemetry.local_target {
            self.sample_external2_curve_multiplier(settings, activity.randomized_curve_multiplier)
        } else {
            1.0
        };
        let source_distance = if activity.external2_mode {
            source_logic::external2_parry_distance(
                source_speed,
                ping_ms,
                source_distance_multiplier,
            )
        } else {
            source_logic::parry_distance(source_speed, ping_ms, settings.accuracy)
        };
        let source_trigger_distance = (source_distance + humanizer_offset).max(0.0);
        let source_distance_ready =
            telemetry.local_target && current_distance <= source_trigger_distance;
        let source_ready =
            source_distance_ready && (!activity.external2_mode || !source_curve.rejected);
        telemetry.curve_multiplier = activity
            .external2_mode
            .then_some(source_distance_multiplier);
        telemetry.accuracy_chance = self.accuracy_chance;
        telemetry.humanizer_offset_studs = activity.humanizer.then_some(humanizer_offset);
        telemetry.approach_dot = Some(source_curve.dot);
        telemetry.curve_score = Some(source_curve.score);
        let estimate = self.motion.estimate(now);
        let reported_speed = length(ball.reported_velocity);
        let command_speed = ball.command_velocity.map(length).unwrap_or_default();
        let clash_distance =
            clash_radius_with_tuning(reported_speed.max(command_speed), ping_ms, &self.tuning);
        let Some(estimate) = estimate else {
            let generation_before = self.pass_generation;
            if !activity.external2_mode && physical_rearm_allowed && command_changed {
                self.sync_command_pass(
                    command_relative,
                    ball.command_velocity,
                    telemetry.local_target,
                );
            }
            if physical_rearm_allowed {
                self.sync_stationary_target(
                    telemetry.local_target,
                    contact_ready,
                    current_distance,
                    now,
                );
            }
            if self.pass_generation != generation_before {
                self.mark_clash(now);
            }
            telemetry.pass_generation = self.pass_generation;
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            telemetry.target_state =
                effective_target_state(telemetry.local_target, self.pass_phase);
            telemetry.distance = Some(current_distance);
            telemetry.observation_age_ms = Some(observation_age_ms);
            telemetry.trigger_distance = Some(source_trigger_distance);
            telemetry.hard_trigger_distance = telemetry.trigger_distance;
            telemetry.lag_ball_compensated = command_projected;
            let command_geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
            let command_tti =
                command_time_to_impact(command_relative, ball.command_velocity, command_geometry);
            let base_required_lead = self.latency.required_lead_with_tuning(
                now,
                ping_ms,
                render_fps,
                0.0,
                command_projected,
                &self.tuning,
            );
            let close_clash_bonus = close_clash_lead_bonus_with_tuning(
                activity.closest_player_distance,
                command_speed,
                &self.tuning,
            );
            let required_lead = speed_required_lead_with_tuning(
                base_required_lead + close_clash_bonus,
                command_speed,
                command_projected,
                &self.tuning,
            );
            let command_closing = ball
                .command_velocity
                .map(|velocity| closing(command_relative, velocity).max(0.0))
                .unwrap_or_default();
            telemetry.clash_ready = self.clash_ready(now, current_distance, clash_distance);
            let timing = timing::evaluate(TimingContext {
                hard_lead: required_lead,
                closing_speed: command_closing,
                physical_speed: command_speed,
                acceleration: 0.0,
                observation_age_ms,
                replication_interval_ms: 0.0,
                confidence: if command_tti.is_some() { 0.35 } else { 0.0 },
                derived_speed: 0.0,
                command_speed,
                lag_ball: command_projected,
                clash: telemetry.clash_ready,
                geometry_radius: command_geometry.bounding_radius(),
                ping_ms,
                humanizer_offset_studs: if activity.humanizer {
                    self.humanizer_distance
                } else {
                    0.0
                },
            });
            let _stationary_contact_radius = timing.stationary_contact_radius;
            apply_timing(&mut telemetry, timing);
            let ready = source_ready;
            telemetry.trigger_distance = Some(source_trigger_distance);
            telemetry.hard_trigger_distance = telemetry.trigger_distance;
            telemetry.conservative_tti_ms = command_tti.map(|time| time * 1_000.0);
            telemetry.time_to_impact_ms = telemetry.conservative_tti_ms;
            telemetry.closing_speed = Some(command_closing);
            telemetry.humanizer_offset_studs =
                activity.humanizer.then_some(self.humanizer_distance);
            if command_tti.is_some() {
                telemetry.geometry_mode = if command_projected {
                    "command_projected"
                } else {
                    "command"
                }
                .to_string();
                telemetry.hard_trigger_distance =
                    Some(command_geometry.bounding_radius() + command_closing * timing.hard_lead);
                telemetry.trigger_distance = Some(
                    command_geometry.bounding_radius() + command_closing * timing.preferred_lead,
                );
            }
            self.recover_unaccepted_pass(
                activity.external2_mode,
                !activity.external2_mode
                    || (telemetry.snapshot_consistent && activity.input_allowed),
                telemetry.local_target,
                current_distance,
                command_closing,
                contact_ready,
                command_tti,
                now,
            );
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            telemetry.target_state =
                effective_target_state(telemetry.local_target, self.pass_phase);
            let curve_hold = if activity.external2_mode {
                hold_external2_curve(source_curve.rejected, source_distance_ready)
            } else {
                hold_source_curve(settings.dot_protection, source_curve.curved, source_ready)
            };
            if curve_hold {
                telemetry.decision = "curve_hold".to_string();
                return Ok(telemetry);
            }
            if ready {
                if source_ready {
                    telemetry.geometry_mode = "source_distance".to_string();
                }
                telemetry.stationary_fallback = source_speed < 0.001;
                telemetry.timing_reason = if activity.external2_mode {
                    if source_ready {
                        "external2_source_distance"
                    } else {
                        "external2_hard_deadline"
                    }
                } else {
                    "source_distance"
                }
                .to_string();
                telemetry.would_fire = true;
                if !activity.auto_parry {
                    telemetry.decision = "disabled".to_string();
                    return Ok(telemetry);
                }
                if !self.prepare_generation(&mut telemetry, settings, activity.humanizer) {
                    return Ok(telemetry);
                }
                return Ok(self.queue_intent(telemetry));
            }
            telemetry.decision = if activity.external2_mode && source_ready {
                "source_wait_timing"
            } else if !activity.external2_mode && settings.dot_protection && source_curve.curved {
                "curve_hold"
            } else {
                "source_tracking"
            }
            .to_string();
            return Ok(telemetry);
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
            distinct_motion,
            physical_rearm_allowed,
            command_changed,
            contact_ready,
            source_curve,
            source_distance_ready,
            source_ready,
            source_trigger_distance,
            contact_radius,
            command_speed,
        })
    }
}
use super::*;
