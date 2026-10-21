use super::*;
use super::deadline::urgent_fury_parry;

mod frame;
use frame::TickFrameContext;

impl AutoParryEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_inner(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        now: Instant,
    ) -> Result<BallTelemetryDto, String> {

        self.diagnostic_balls.clear();
        let ping_jump_delta_ms = self.latency.observe_ping(now, ping_ms);
        let read_started = Instant::now();
        let cooldown = if activity.assist {
            (CooldownState::Unknown, false)
        } else if activity.external2_mode || activity.input_allowed {
            self.cooldown.read(process, local_player, now)
        } else {
            (CooldownState::Inactive, false)
        };

        self.block_cooldown_known = cooldown.0.known();
        self.block_cooldown_active = cooldown.0.active();
        self.cooldown_rescue_allowed = cooldown.1;
        self.cooldown_rescue_key = (!activity.assist && (activity.external2_mode || activity.input_allowed))
            .then_some(self.cooldown.rescue_key)
            .flatten();
        let physical_ability_key_down =
            activity.input_allowed && self.cooldown_rescue_key.is_some_and(crate::services::input::output::key_down);
        if physical_ability_key_down {
            self.cooldown.refresh_ability_name(process, local_player);
        }

        self.ability_press.observe(
            activity.input_allowed && !activity.assist,
            physical_ability_key_down,
            self.cooldown.ability_name.as_deref(),
            now,
        );
        self.update_input_ack(now);
        self.set_fracture_reader(local_player, activity);
        let cooldown_read_us = read_started.elapsed().as_micros() as u64;

        let read_started = Instant::now();
        let player = self.cache.read_player(process, workspace, local_player, now)?;
        let player_read_us = read_started.elapsed().as_micros() as u64;

        let mut telemetry = BallTelemetryDto {
            timings: DecisionTimings { cooldown_read_us, player_read_us, ..Default::default() },
            ping_ms,
            ping_jumping: ping_jump_delta_ms.is_some(),
            ping_jump_delta_ms,
            game_fps,
            closest_player_distance: activity.closest_player_distance,

            local_player: player.as_ref().map(|value| value.name.clone()),
            local_alive: player.as_ref().is_some_and(|value| value.alive),
            player_collider_size: player.as_ref().and_then(|value| value.collider_size),
            player_collider_rotation: player.as_ref().and_then(|value| value.collider_rotation),
            player_collision_radius: player.as_ref().map(|value| value.fallback_radius),

            block_cooldown_known: self.block_cooldown_known,
            block_cooldown_active: self.block_cooldown_active,
            block_cooldown_component: self.cooldown.component,
            block_cooldown_progress_age_ms: self.cooldown.block_progress_age_ms(now),
            ability_cooldown_component: self.cooldown.ability_component,
            cooldown_rescue_available: false,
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
        if (activity.assist || (activity.input_allowed && activity.external2_mode))
            && !self.cache.slashes_fury_counter_value.is_some_and(|counter| counter < 35)
        {

            let sample = self.cache.parry_reader.as_ref().and_then(|reader| {

                let sample = reader.poll(player.model, now);
                reader.request(player.model);
                sample

            });
            if let Some(sample) = sample {
                self.observe_parry_input(sample);
            }

        }

        let sampled_at = Instant::now().max(now);
        let sample = self.parry_input_sample(sampled_at);
        telemetry.block_input_active = sample.and_then(|sample| sample.parrying);
        telemetry.block_input_age_ms =
            sample.map(|sample| sampled_at.duration_since(sample.started).as_secs_f32() * 1_000.0);
        telemetry.cooldown_rescue_available =
            self.cooldown_rescue_allowed && telemetry.block_input_active == Some(false);

        let read_started = Instant::now();
        if let Some(reader) = &self.cache.parry_reader {
            reader.set_ball_signals(
                self.cache.alive_folder,
                activity.freeze_detection,
                activity.bounty_detection,
                activity.martyrdom_detection,
            );
        }
        let balls = self.cache.read_balls(process, workspace, now)?;
        telemetry.timings.ball_read_us = read_started.elapsed().as_micros() as u64;
        // deadline and feedback decisions need the same catalog as selection.
        telemetry.active_ball_count = balls.len() as u16;
        self.retain_balls(&balls, now);
        self.update_fracture(local_player, &player, &balls, activity, now);
        telemetry.fracture_charge_count = self.fracture.count();
        if balls.is_empty() {

            self.cache.clear_slashes_fury_counter();
            self.ball_missing_since.get_or_insert(now);
            telemetry.pass_generation = self.pass_generation;
            telemetry.pass_phase = self.pass_phase.as_str().to_string();
            return Ok(telemetry);

        }
        let previous = self.tracked_ball;
        let buffered_ability_press = self.ability_press.take(self.cooldown.ability_name.as_deref(), now);
        let fury_equipped = self.cooldown.ability_name.as_deref().is_some_and(slashes_fury_ability);
        if activity.slashes_fury && fury_equipped && activity.input_allowed {

            if buffered_ability_press {
                self.cache.clear_slashes_fury_counter();
            }
            let counter_started = Instant::now();
            let ball = balls.iter().find(|ball| previous == Some(ball.address)).unwrap_or(&balls[0]);
            telemetry.slashes_fury_counter = self.cache.read_slashes_fury_counter(
                process,
                ball.address,
                player.model,
                local_player,
                buffered_ability_press
                    || (self.cooldown.ability_component.is_some()
                        && !external2_q_rescue_allowed(true, self.cooldown.ability_component)),
                now,
            );
            telemetry.timings.slashes_fury_counter_read_us = counter_started.elapsed().as_micros() as u64;

        } else {
            self.cache.clear_slashes_fury_counter();
        }
        let mut selected: Option<(usize, BallTelemetryDto, bool)> = None;
        for ball in &balls {

            self.sync_ball(ball.address, now);
            self.cache.select_ball(ball.address);
            let primitive = self.cache.ball.as_ref().map(|cached| cached.primitive);
            if self.tracked_primitive.is_some() && self.tracked_primitive != primitive {
                self.start_ball(ball.address, now);
            }
            self.tracked_primitive = primitive;
            self.fracture.motion(&player, ball, self.ball_generation, now);
            self.intent_ready = false;
            self.update_input_ack(now);
            if let Some(sample) = sample {
                self.observe_parry_input(sample);
            }
            let mut observed = self.tick_ball(
                process,
                workspace,
                &player,
                player_position,
                ball,
                telemetry.clone(),
                settings,
                activity,
                physical_ability_key_down,
                buffered_ability_press,
                ping_ms,
                game_fps,
                now,
            )?;
            self.finish_observation(&mut observed, activity, now);
            if self.diagnostic_capture {
                self.diagnostic_balls.push(observed.clone());
            }
            let pinned = self.primary_pinned && previous == Some(ball.address);
            let preferred = selected.as_ref().is_none_or(|(address, current, ready)| {
                pinned
                    || (!(self.primary_pinned && previous == Some(*address))
                        && (tracking::prefer_ball(&observed, self.intent_ready, current, *ready)
                            || (previous == Some(ball.address)
                                && !tracking::prefer_ball(current, *ready, &observed, self.intent_ready))))
            });
            if preferred {
                selected = Some((ball.address, observed, self.intent_ready));
            }

        }
        let (address, observed, ready) = selected.unwrap();
        self.sync_ball(address, now);
        self.cache.select_ball(address);
        self.intent_ready = ready;
        if previous != Some(address) {
            self.cancel_curve(now);
        }
        Ok(observed)

    }

    #[allow(clippy::too_many_arguments)]
    fn tick_ball(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        player: &PlayerState,
        player_position: Vec3,
        ball: &BallState,
        mut telemetry: BallTelemetryDto,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        physical_ability_key_down: bool,
        buffered_ability_press: bool,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        now: Instant,
    ) -> Result<BallTelemetryDto, String> {

        let mut signals = if activity.scan_special_signals {
            self.cache.read_signals(process, workspace, player.model, ball.address, activity, now)
        } else {
            SpecialSignals::default()
        };

        if let Some(reader) = &self.cache.parry_reader {

            let scope = Some(ball).and_then(|ball| {
                self.cache
                    .ball
                    .as_ref()
                    .filter(|cached| cached.address == ball.address)
                    .map(|cached| (workspace, cached.folder, cached.address, cached.primitive))
            });
            if let Some(scope) = scope {

                let (freeze, bounty, martyrdom) = reader.poll_ball_signals(scope, Instant::now());
                signals.freeze = activity.freeze_detection && freeze;
                signals.bounty = activity.bounty_detection && bounty;
                signals.martyrdom = activity.martyrdom_detection && martyrdom;

            }
            if activity.telekinesis_detection {
                signals.telekinesis = reader.poll_telekinesis(workspace, Instant::now());
            }

        }

        telemetry.singularity_active = signals.singularity;
        telemetry.bounty_active = signals.bounty;
        telemetry.aerodynamic_slash_active = signals.aerodynamic_slash;
        telemetry.telekinesis_active = signals.telekinesis;
        telemetry.freeze_active = signals.freeze;
        telemetry.martyrdom_active = signals.martyrdom;
        telemetry.phantom_active = signals.phantom;
        telemetry.pulse_active = signals.pulse;

        let reported_speed = length(ball.reported_velocity);
        let command_speed = ball.command_velocity.map(length);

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
        telemetry.command_speed = command_speed;
        telemetry.command_velocity_valid = ball.command_velocity.is_some();
        telemetry.speed = Some(reported_speed.max(command_speed.unwrap_or_default()));
        telemetry.local_target = !ball.target.is_empty() && ball.target == player.name;
        telemetry.target_state = effective_target_state(telemetry.local_target, self.pass_phase);
        telemetry.snapshot_consistent = ball.snapshot_consistent;

        let ability_state_known = !activity.assist && self.cooldown.ability_component.is_some();
        let ability_ready = external2_q_rescue_allowed(true, self.cooldown.ability_component);
        let ability_active = ability_state_known && !ability_ready;
        let ability_key_down = physical_ability_key_down || buffered_ability_press;

        let mut dribble = self.dribble.update(
            DribbleObservation {
                scope: DribbleScope {
                    local_model: player.model,
                    ball_address: ball.address,
                    ball_generation: self.ball_generation,
                },

                observed_at: now,
                ball_position: ball.position,
                measured_velocity: ball.reported_velocity_valid.then_some(ball.reported_velocity),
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
        self.fracture.apply(&mut dribble);
        dribble.apply(&mut telemetry);

        let slashes_fury_equipped = self.cooldown.ability_name.as_deref().is_some_and(slashes_fury_ability);
        let slashes_fury_takeover_started = dribble.hold_parry
            && matches!(
                dribble.reason_code,
                "ability_trigger_confirmed" | "ability_outbound_observed"
            );
        telemetry.slashes_fury_triggered =
            slashes_fury_equipped && (buffered_ability_press || slashes_fury_takeover_started);
        self.tick_frame(TickFrameContext {
            telemetry,
            ball: &ball,
            player: &player,
            dribble: &dribble,
            player_position,
            slashes_fury_equipped,
            reported_speed,
            command_speed,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
        })

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/engine/tick/inline_urgent_fury_tests.rs"]
mod urgent_fury_tests;
