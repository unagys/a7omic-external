use super::*;

impl AutoParryCore {
    #[cfg(test)]
    pub(in crate::games::bladeball::auto_parry) fn should_parry(
        &mut self,
        observation: BallObservation<'_>,
        curve_multiplier: f32,
        now: Instant,
    ) -> bool {

        self.evaluate(
            observation,
            CoreSettings {
                curve_multiplier,
                dot_protection: false,
                stationary_ball_protection: false,
                randomized_curve_multiplier: false,
                min_curve_multiplier: curve_multiplier,
                max_curve_multiplier: curve_multiplier,
            },
            now,
        )
        .status
            == CoreDecisionStatus::Ready

    }
}
