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
            (CooldownState::Inactive, false)
        };
        self.block_cooldown_known = cooldown.0.known();
        self.block_cooldown_active = cooldown.0.active();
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
            block_cooldown_known: self.block_cooldown_known,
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
        telemetry.dribble_active = signals.dribble;
        telemetry.bounty_active = signals.bounty;
        telemetry.aerodynamic_slash_active = signals.aerodynamic_slash;
        telemetry.telekinesis_active = signals.telekinesis;
        telemetry.freeze_active = signals.freeze;
        telemetry.martyrdom_active = signals.martyrdom;
        telemetry.phantom_active = signals.phantom;
        telemetry.pulse_active = signals.pulse;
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
        self.sync_target_pass(telemetry.local_target, current_distance, now);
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
            humanizer_offset(self.humanizer_distance)
        } else {
            0.0
        };
        let source_distance_multiplier = if activity.external2_mode && telemetry.local_target {
            self.ensure_external2_curve_multiplier(settings, activity.randomized_curve_multiplier)
        } else {
            1.0
        };
        let source_distance = if activity.external2_mode {
            source_logic::external2_parry_distance(
                source_speed,
                ping_ms,
                survival_curve_multiplier(source_distance_multiplier),
            )
        } else {
            source_logic::parry_distance(source_speed, ping_ms, settings.accuracy)
        };
        let source_trigger_distance = humanized_trigger_distance(source_distance, humanizer_offset);
        let source_distance_ready = telemetry.local_target
            && current_distance <= source_trigger_distance
            && (!activity.external2_mode || source_inbound);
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
                command_changed,
                contact_ready,
                source_curve,
                source_distance_ready,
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
            distinct_motion,
            command_changed,
            contact_ready,
            source_curve,
            source_distance_ready,
            source_ready,
            source_inbound,
            source_trigger_distance,
            contact_radius,
            command_speed,
        })
    }
}
use super::*;
