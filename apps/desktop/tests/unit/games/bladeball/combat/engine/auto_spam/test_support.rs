use super::*;

#[test]
fn humanized_spam_tempo_keeps_the_configured_rate_under_deadline_pressure() {

    let now = Instant::now();
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    settings.auto_parry.randomized_accuracy_min = 0.85;
    settings.auto_parry.randomized_accuracy_max = 1.95;
    let mut engine = CombatEngine::default();
    let activity = FeatureActivity { humanizer: true, ..Default::default() };
    let mut ball = BallTelemetryDto {
        physical_tti_ms: Some(300.0),
        required_lead_ms: Some(70.0),
        ..Default::default()
    };
    for (multiplier, expected) in [(0.85, 12), (1.40, 15), (1.95, 18)] {

        engine.auto_parry.humanizer_multiplier = Some(multiplier);
        let rate = engine.spam_rate(&ball, &settings, activity);
        assert_eq!(rate, expected);
        engine.auto_spam.rate = rate;
        engine.auto_spam.last_tick = Some(now);
        engine.state.owner = CombatOwner::AutoSpam;
        let next = engine
            .next_spam_input(&settings, CombatActivity { humanizer: true, auto_spam: true, ..Default::default() }, now)
            .unwrap();
        assert_eq!(next, now + Duration::from_nanos(1_000_000_000_u64.div_ceil(u64::from(rate))));

    }
    assert_eq!(engine.spam_rate(&ball, &settings, FeatureActivity::default()), 100);
    for pressure in 0..5 {

        let mut changed = ball.clone();
        match pressure {

            0 => changed.active_ball_count = 2,
            1 => changed.deadline_forced = true,
            2 => changed.current_contact = true,
            3 => changed.physical_tti_ms = Some(100.0),
            _ => changed.physical_tti_ms = None,

        }
        assert_eq!(engine.spam_rate(&changed, &settings, activity), 100);

    }
    settings.auto_spam.rps = 8;
    assert_eq!(engine.spam_rate(&ball, &settings, activity), 8);
    settings.auto_spam.rps = 0;
    assert_eq!(engine.spam_rate(&ball, &settings, activity), 0);
    ball.physical_tti_ms = Some(f32::NAN);
    assert_eq!(engine.spam_rate(&ball, &settings, activity), 0);

}

impl CombatEngine {
    #[cfg(test)]
    pub(crate) fn spam_turn(
        &self,
        decision: &mut SourceSpamDecision,
        ball: &BallTelemetryDto,
        closest: Option<f32>,
        settings: &AppSettings,
    ) {

        if self.state.owner == CombatOwner::AutoSpam {
            return;
        }
        let tuning = &settings.auto_spam.tuning;
        let windows = auto_spam_windows(ball, settings);
        let speed = [ball.stable_speed, ball.derived_speed, ball.speed, ball.command_speed]
            .into_iter()
            .flatten()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .fold(0.0, f32::max);
        let tti_ready = ball.conservative_tti_ms.or(ball.time_to_impact_ms).is_some()
            && [ball.conservative_tti_ms, ball.time_to_impact_ms]
                .into_iter()
                .flatten()
                .all(|time| time.is_finite() && time >= 0.0 && time <= tuning.clash_maximum_tti_ms);
        let cooldown_return = cooldown_clash_return_ready(ball, closest, windows, self.recent_parries.len(), tuning);
        let close_return = ball.pass_phase == "armed"
            && !ball.pulse_active
            && auto_spam_can_own(true, true, ball)
            && inbound_clash_ready(ball)
            && speed >= tuning.clash_minimum_speed
            && spatial_clash_ready(ball, closest, windows)
            && tti_ready;
        if cooldown_return {

            decision.ready = true;
            decision.reason = "cooldown_clash_return";

        } else if close_return {

            decision.ready = true;
            decision.reason = "clash_return";

        } else if decision.ready && !self.auto_parry.has_intent() {

            decision.ready = false;
            decision.reason = "spam_waiting_for_contact";

        }
        if let Some(reason) = self.auto_parry.auto_spam_suppression_for(cooldown_return) {

            decision.ready = false;
            decision.reason = reason;

        }

    }

    #[cfg(test)]
    pub(crate) fn dispatch_auto_spam(
        &mut self,
        mut ball: BallTelemetryDto,
        settings: &AppSettings,
        mut activity: FeatureActivity,
        closest_player_distance: Option<f32>,
        now: Instant,
        source_window: Duration,
    ) -> BallTelemetryDto {

        let terminal_rescue = terminal_spam_ready(&ball, now, &settings.auto_spam.tuning);
        let cooldown_return = cooldown_clash_return_ready(
            &ball,
            closest_player_distance,
            auto_spam_windows(&ball, settings),
            self.recent_parries.len(),
            &settings.auto_spam.tuning,
        );
        if !activity.input_allowed || self.input.blocked() {
            return ball;
        }
        if !terminal_rescue
            && (!auto_spam_can_own_with_cooldown(activity.auto_parry, activity.external2_mode, cooldown_return, &ball)
                || self.auto_parry.auto_spam_suppression_for(cooldown_return).is_some())
        {
            return ball;
        }
        let period = manual_period(external_auto_spam_rps(settings.auto_spam.rps));
        if self.auto_rate.samples.back().is_some_and(|(last, _)| now.saturating_duration_since(*last) < period) {

            if !terminal_rescue {
                self.auto_parry.defer_intent();
            }
            return ball;

        }
        if terminal_rescue {

            if self
                .dispatch_spam(
                    CombatOwner::AutoSpam,
                    1,
                    settings.auto_spam.parry_type,
                    settings.auto_parry.game_parry_key,
                    true,
                    ball.pass_generation,
                    now,
                    source_window,
                )
                .is_some()
            {

                ball.decision = "terminal_spam".to_string();
                ball.last_input_result = self.state.last_input_result.clone();

            }
            return ball;

        }
        if !self.auto_parry.prepare_generation(&mut ball, &settings.auto_parry, activity.humanizer) {
            return ball;
        }
        let mut parry = settings.auto_parry.clone();
        parry.parry_type = settings.auto_spam.parry_type;
        activity.auto_curve = false;
        activity.cooldown_protection = false;
        self.input.sync_config(parry.parry_type, parry.game_parry_key);
        let previous = self.auto_parry.last_action_sequence;
        // one held key press owns the pass across both automatic features.
        ball = self.auto_parry.dispatch_ready(ball, &parry, activity, &mut self.input, now);
        self.state.last_input_result = ball.last_input_result.clone();
        if self.auto_parry.last_action_sequence != previous
            && ball.input_receipt.is_some_and(|receipt| receipt.sent > 0)
        {

            self.auto_rate.record(now, 1);
            self.record_recent_parries(now, 1, source_window);
            self.last_auto_spam_pass = Some((self.auto_parry.ball_generation, ball.pass_generation));
            self.state.last_action_source = Some(CombatOwner::AutoSpam);
            ball.decision = "clash_spam".to_string();

        }
        ball

    }
}
