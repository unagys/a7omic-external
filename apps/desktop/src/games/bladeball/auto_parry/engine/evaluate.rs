use super::*;

impl AutoParryEngine {
    pub(crate) fn preparry_snapshot(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        model: usize,
        now: Instant,
    ) -> Result<Option<(BallState, Vec3)>, String> {

        self.dispatch_snapshot(process, workspace, local_player, model, now, true)

    }

    pub(crate) fn dispatch_snapshot(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        model: usize,
        now: Instant,
        refresh_target: bool,
    ) -> Result<Option<(BallState, Vec3)>, String> {

        if !refresh_target {
            return Ok(self.live_snapshot(process, workspace, local_player, model));
        }

        if self.cache.workspace != workspace {
            return Ok(None);
        }

        let Some(player) = self
            .cache
            .player
            .as_ref()
            .filter(|player| player.local_player == local_player && player.model == model)
        else {
            return Ok(None);
        };

        let alive = Instance::new(process, model)
            .parent()
            .ok()
            .flatten()
            .zip(player.alive_parent)
            .is_some_and(|(parent, alive)| parent.address == alive);
        let same_model = Instance::new(process, local_player)
            .model()
            .ok()
            .flatten()
            .is_some_and(|current| current.address == model);
        if !alive || !same_model {
            return Ok(None);
        }

        let position = player
            .root_primitive
            .or(player.parry_primitive)
            .and_then(|primitive| {
                read_value::<Vec3>(process, primitive + offsets::primitive::position()).ok()
            })
            .filter(|position| valid_vec(*position));
        let Some(position) = position else {
            return Ok(None);
        };

        // dispatch only revisits cached identities; discovery belongs to observation.
        if let Some(ball) = self.cache.ball.as_mut() {
            ball.target_attribute = None;
        }
        Ok(self.cache.read_selected_ball(process, workspace, now)?.map(|ball| (ball, position)))

    }

    pub(crate) fn live_snapshot(
        &self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        model: usize,
    ) -> Option<(BallState, Vec3)> {

        if self.cache.workspace != workspace {
            return None;
        }

        let player = self
            .cache
            .player
            .as_ref()
            .filter(|player| player.local_player == local_player && player.model == model)?;

        let alive = Instance::new(process, model)
            .parent()
            .ok()
            .flatten()
            .zip(player.alive_parent)
            .is_some_and(|(parent, alive)| parent.address == alive);
        let same_model = Instance::new(process, local_player)
            .model()
            .ok()
            .flatten()
            .is_some_and(|current| current.address == model);
        let healthy = player.humanoid.is_some_and(|humanoid| {
            Instance::new(process, humanoid)
                .parent()
                .ok()
                .flatten()
                .is_some_and(|parent| parent.address == model)
                && read_value::<f32>(process, humanoid + offsets::humanoid::health())
                    .is_ok_and(|health| health.is_finite() && health > 0.0)
        });
        if !alive || !same_model || !healthy {
            return None;
        }

        let position = player
            .root_primitive
            .or(player.parry_primitive)
            .and_then(|primitive| read_value::<Vec3>(process, primitive + offsets::primitive::position()).ok())
            .filter(|position| valid_vec(*position))?;

        if !self.cache.selected_ball_current(process, workspace) {
            return None;
        }
        let ball = reader::sample_cached_ball(process, self.cache.ball.as_ref()?)?;
        self.cache.selected_ball_current(process, workspace).then_some((ball, position))

    }

    pub(crate) fn preparry_lead(
        &self,
        ball: &BallTelemetryDto,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
    ) -> f32 {

        let timing = timing::evaluate(TimingContext {
            hard_lead: ball.required_lead_ms.unwrap_or(0.0) / 1000.0,

            closing_speed: ball.derived_speed.unwrap_or(0.0),
            physical_speed: ball.derived_speed.unwrap_or(0.0),
            acceleration: 0.0,
            observation_age_ms: ball.observation_age_ms.unwrap_or(0.0),
            replication_interval_ms: ball.replication_interval_ms.unwrap_or(0.0),
            confidence: ball.motion_confidence.unwrap_or(0.0),
            derived_speed: ball.derived_speed.unwrap_or(0.0),
            command_speed: ball.command_speed.unwrap_or(0.0),
            lag_ball: ball.lag_ball_compensated,

            clash: true,
            geometry_radius: 0.0,
            ping_ms: ball.ping_ms,
            humanizer_active: false,
            humanizer_offset_studs: 0.0,
            proximity_lead: 0.0,
        });

        if ball.required_lead_ms.is_none() {
            return 0.0;
        }

        1000.0
            * if activity.external2_mode {
                accuracy_deadline(timing, settings.accuracy)
            } else {
                normal_deadline(timing)
            }

    }

    pub(crate) fn sync_tuning(&mut self, settings: &AutoParrySettings, external2_mode: bool) {

        self.tuning = settings.tuning;
        self.recovery_retry_limit = u8::from(!external2_mode && self.tuning.recovery_enabled);

    }

    pub(crate) fn revalidate_dispatch(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        expected_ball_id: Option<&str>,
        preclick: Option<PreclickContext<'_>>,
        now: Instant,
    ) -> Result<bool, String> {

        let expected_player_model = self.tracked_player_model;
        self.cache.last_player_scan = None;
        if let Some(ball) = self.cache.ball.as_mut() {
            ball.target_attribute = None;
        }

        let Some(player) = self.cache.read_player(process, workspace, local_player, now)? else {
            return Ok(false);
        };
        let Some(ball) = self.cache.read_selected_ball(process, workspace, now)? else {
            return Ok(false);
        };

        if let Some(context) = preclick {
            return Ok(preclick_dispatch_context_matches(
                expected_ball_id,
                expected_player_model,
                &player,
                &ball,
                context,
            ));
        }

        let observed = if self.predictive_return && ball.target != player.name {
            if let Some(position) = player.position {

                self.motion.push(ball.address, ball.position, position, ball.reported_velocity, now);
                self.motion.estimate(now)

            } else {
                None
            }
        } else {
            None
        };

        Ok(dispatch_context_matches_with_observed(
            expected_ball_id,
            expected_player_model,
            &player,
            &ball,
            self.predictive_return,
            observed,
        ))

    }

    pub(crate) fn revalidate_slashes_fury_dispatch(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        expected_ball_id: Option<&str>,
        now: Instant,
    ) -> Result<(bool, Option<u8>), String> {

        let expected_player_model = self.tracked_player_model;
        self.cache.last_player_scan = None;

        let Some(player) = self.cache.read_player(process, workspace, local_player, now)? else {
            return Ok((false, None));
        };
        let Some(ball) = self.cache.read_selected_ball(process, workspace, now)? else {
            return Ok((false, None));
        };

        let current_ball_id = format!("{:016x}", ball.address);
        let valid = expected_ball_id == Some(current_ball_id.as_str())
            && expected_player_model == Some(player.model)
            && ball.snapshot_consistent
            && player.alive
            && player.position.is_some()
            && !(ball.from.as_deref() == Some(player.name.as_str()) && ball.target != player.name);

        let counter = valid
            .then(|| {
                self.cache.read_slashes_fury_counter(
                    process,
                    ball.address,
                    player.model,
                    local_player,
                    false,
                    Instant::now(),
                )
            })
            .flatten();

        Ok((valid, counter))

    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        poll_interval_ms: f32,
        now: Instant,
    ) -> Result<BallTelemetryDto, String> {

        let started = Instant::now();
        self.sync_tuning(settings, activity.external2_mode);
        self.intent_ready = false;
        self.latency.begin_tick(now, poll_interval_ms);

        let mut result = self.tick_inner(process, workspace, local_player, ping_ms, game_fps, settings, activity, now);
        if let Ok(telemetry) = &mut result {

            if telemetry.ball_id.is_none() {
                self.finish_observation(telemetry, activity, now);
            }
            let reads = telemetry.timings.cooldown_read_us
                + telemetry.timings.player_read_us
                + telemetry.timings.ball_read_us
                + telemetry.timings.slashes_fury_counter_read_us;
            telemetry.timings.decision_us = (started.elapsed().as_micros() as u64).saturating_sub(reads);

        }

        self.latency.observe_compute(started.elapsed());
        result

    }

    pub(super) fn finish_observation(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        activity: FeatureActivity,
        now: Instant,
    ) {

        self.apply_generation_telemetry(telemetry);
        telemetry.last_input_result = self.last_input_result.clone();
        telemetry.input_receipt = self.last_input_receipt;
        telemetry.input_key = self.last_input_key;
        telemetry.action_sequence = self.last_action_sequence;
        telemetry.cooldown_rescue_sent = self.cooldown_rescue_generation == Some(self.pass_generation);
        telemetry.target_state = if telemetry.target.as_deref().is_none_or(str::is_empty) {
            "unknown".to_string()
        } else {
            effective_target_state(telemetry.local_target, self.pass_phase)
        };
        let observed_at = Instant::now().max(now);
        self.refresh_cooldown_rescue(telemetry, observed_at);
        if activity.auto_parry
            && activity.input_allowed
            && activity.external2_mode
            && activity.cooldown_protection
            && self.cooldown_retry(telemetry, observed_at)
        {

            self.intent_ready = true;
            telemetry.cooldown_rescue_retry = true;
            telemetry.decision = "cooldown_q_retry_ready".to_string();

        }
        telemetry.pass_min_distance = self.pass_min_distance;
        telemetry.outbound_peak_distance = self.outbound_peak_distance;
        telemetry.outbound_motion_seen = self.outbound_motion_seen;

    }
}
