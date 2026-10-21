use super::*;

impl EngineSession {
    #[cfg(test)]
    pub fn update_auto_parry(
        &mut self,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: std::time::Instant,
    ) -> Result<BallTelemetryDto, String> {

        let settings = AppSettings { auto_parry: settings.clone(), ..Default::default() };
        self.update_combat(
            &settings,
            CombatActivity {
                auto_parry: activity.auto_parry,
                humanizer: activity.humanizer,
                auto_curve: activity.auto_curve,
                ..Default::default()
            },
            CombatGuards::default(),
            input_allowed,
            poll_interval_ms,
            now,
        )
        .map(|update| update.ball)

    }
}
