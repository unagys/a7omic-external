impl AutoParryEngine {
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
        Ok(dispatch_context_matches(
            expected_ball_id,
            expected_player_model,
            &player,
            &ball,
            self.predictive_return,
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
            && player.position.is_some();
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
