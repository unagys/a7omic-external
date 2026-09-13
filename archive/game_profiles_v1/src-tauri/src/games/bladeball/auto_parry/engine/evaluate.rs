impl AutoParryEngine {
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
        self.tuning = settings.tuning;
        if activity.external2_mode {
            self.tuning.recovery_enabled = true;
            self.tuning.recovery_delay_ms = __EXTERNAL2_ACK_DELAY_MS;
            self.tuning.recovery_normal_delay_ms = __EXTERNAL2_ACK_DELAY_MS;
            self.tuning.recovery_deadline_ms = __EXTERNAL2_RECOVERY_DEADLINE_MS;
        }
        self.recovery_retry_limit = 1;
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
        }
        self.latency.observe_compute(started.elapsed());
        result
    }
}
use super::*;
