impl AutoParryEngine {
    pub(crate) fn preparry_snapshot(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        model: usize,
        now: Instant,
    ) -> Result<Option<(BallState, Vec3)>, String> {
        if self.cache.workspace != workspace || self.cooldown.local_player != local_player {
            return Ok(None);
        }
        let ready = self
            .cooldown
            .gradient
            .and_then(|gradient| read_gradient_component(process, gradient))
            .is_some_and(|component| !external2_cooldown_active(component));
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
        if !ready || !alive || !same_model {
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
        let Some(ball) = self.cache.ball.as_mut() else {
            return Ok(None);
        };
        // dispatch only revisits cached identities; discovery belongs to observation.
        ball.target_attribute = None;
        Ok(reader::read_cached_ball(process, ball, now)?.map(|ball| (ball, position)))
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
        let Some(player) = self
            .cache
            .read_player(process, workspace, local_player, now)?
        else {
            return Ok(false);
        };
        let Some(ball) = self
            .cache
            .read_ball(process, workspace, Some(&player.name), now)?
        else {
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
                self.motion.push(
                    ball.address,
                    ball.position,
                    position,
                    ball.reported_velocity,
                    now,
                );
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
        let Some(player) = self
            .cache
            .read_player(process, workspace, local_player, now)?
        else {
            return Ok((false, None));
        };
        let Some(ball) = self
            .cache
            .read_ball(process, workspace, Some(&player.name), now)?
        else {
            return Ok((false, None));
        };
        let current_ball_id = format!("{:016x}", ball.address);
        let valid = expected_ball_id == Some(current_ball_id.as_str())
            && expected_player_model == Some(player.model)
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
        render_fps: Option<f32>,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        poll_interval_ms: f32,
        now: Instant,
    ) -> Result<BallTelemetryDto, String> {
        let started = Instant::now();
        self.sync_tuning(settings, activity.external2_mode);
        self.intent_ready = false;
        self.latency.begin_tick(now, poll_interval_ms);
        let mut result = self.tick_inner(
            process,
            workspace,
            local_player,
            ping_ms,
            render_fps,
            settings,
            activity,
            now,
        );
        if let Ok(telemetry) = &mut result {
            self.apply_generation_telemetry(telemetry);
            telemetry.pass_min_distance = self.pass_min_distance;
            telemetry.outbound_peak_distance = self.outbound_peak_distance;
            telemetry.outbound_motion_seen = self.outbound_motion_seen;
            let reads = telemetry.timings.cooldown_read_us
                + telemetry.timings.player_read_us
                + telemetry.timings.ball_read_us
                + telemetry.timings.slashes_fury_counter_read_us;
            telemetry.timings.decision_us =
                (started.elapsed().as_micros() as u64).saturating_sub(reads);
        }
        self.latency.observe_compute(started.elapsed());
        result
    }
}
use super::*;
