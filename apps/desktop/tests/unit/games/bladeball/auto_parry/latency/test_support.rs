use super::*;

impl LatencyTracker {
    #[cfg(test)]
    pub(crate) fn required_lead(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
    ) -> f32 {

        self.required_lead_with_tuning(
            now,
            ping_ms,
            game_fps,
            observation_age_ms,
            lag_ball,
            &AutoParryTuningSettings::default(),
        )

    }
}
