use super::*;
use crate::games::bladeball::__target::CursorTarget;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum CursorStage {
    #[default]
    Waiting,
    Local,
    Opponent,
    Predicted,
    Prepared,
    Clash,
}

impl CursorStage {
    fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Local => "local",
            Self::Opponent => "opponent",
            Self::Predicted => "predicted_return",
            Self::Prepared => "preparry_sent",
            Self::Clash => "clash",
        }
    }
}

#[derive(Default)]
pub(super) struct CursorClash {
    context: (usize, usize),
    selected: Option<CursorTarget>,
    ball_id: Option<String>,
    local_name: Option<String>,
    opponent_at: Option<Instant>,
    predicted_at: Option<Instant>,
    last_input_at: Option<Instant>,
    return_deadline_at: Option<Instant>,
    turn_generation: u64,
    outbound_seen: bool,
    preparry_sent: bool,
    deadline_advanced: bool,
    stage: CursorStage,
}

impl CursorClash {
    fn reset_turn(&mut self) {
        self.stage = CursorStage::Waiting;
        self.opponent_at = None;
        self.predicted_at = None;
        self.last_input_at = None;
        self.return_deadline_at = None;
        self.turn_generation = 0;
        self.outbound_seen = false;
        self.preparry_sent = false;
        self.deadline_advanced = false;
    }

    pub(super) fn select(
        &mut self,
        workspace: usize,
        local_root: usize,
        selected: Option<CursorTarget>,
    ) -> bool {
        let changed = self.context != (workspace, local_root)
            || match (&self.selected, &selected) {
                (Some(old), Some(new)) => !old.same_identity(new),
                (None, None) => false,
                _ => true,
            };
        if changed {
            *self = Self::default();
        }
        self.context = (workspace, local_root);
        self.selected = selected;
        changed
    }

    pub(super) fn observe(
        &mut self,
        ball: &BallTelemetryDto,
        now: Instant,
        return_window: Duration,
    ) -> &'static str {
        if !ball.local_alive || !ball.real_ball || self.selected.is_none() {
            self.reset_turn();
            self.ball_id = None;
            self.local_name = None;
            return "cursor_unavailable";
        }
        if !ball.snapshot_consistent {
            self.reset_turn();
            return "cursor_inconsistent_ball";
        }
        if ball
            .observation_age_ms
            .is_some_and(|age| !age.is_finite() || age > 100.0)
        {
            self.reset_turn();
            return "cursor_stale_ball";
        }
        if self.ball_id != ball.ball_id || self.local_name != ball.local_player {
            self.reset_turn();
            self.ball_id = ball.ball_id.clone();
            self.local_name = ball.local_player.clone();
        }
        if ball.ball_id.is_none() || ball.local_player.is_none() {
            self.stage = CursorStage::Waiting;
            self.opponent_at = None;
            return "cursor_missing_ball_identity";
        }
        let selected = self.selected.as_ref().unwrap();
        let local = ball.target.as_deref() == ball.local_player.as_deref() && ball.local_target;
        let opponent = ball.target.as_deref() == Some(selected.name.as_str());
        if local {
            if matches!(
                self.stage,
                CursorStage::Opponent
                    | CursorStage::Predicted
                    | CursorStage::Prepared
                    | CursorStage::Clash
            ) {
                self.stage = CursorStage::Clash;
                "cursor_return"
            } else {
                self.stage = CursorStage::Local;
                self.opponent_at = None;
                "cursor_waiting_for_opponent"
            }
        } else if opponent && self.stage != CursorStage::Waiting {
            if matches!(self.stage, CursorStage::Local | CursorStage::Clash) {
                self.turn_generation = self.turn_generation.saturating_add(1);
                self.opponent_at = Some(now);
                self.predicted_at = None;
                self.return_deadline_at = None;
                self.outbound_seen = false;
                self.preparry_sent = false;
                self.deadline_advanced = false;
                self.stage = CursorStage::Opponent;
            }
            if self.physical_outbound(ball) {
                self.outbound_seen = true;
            }
            if self.outbound_seen && self.physical_return(ball, return_window) {
                if self.stage != CursorStage::Prepared {
                    self.stage = CursorStage::Predicted;
                }
                self.predicted_at.get_or_insert(now);
                let deadline = ball
                    .conservative_tti_ms
                    .or(ball.time_to_impact_ms)
                    .zip(ball.required_lead_ms)
                    .and_then(|(tti, lead)| {
                        let remaining = (tti - lead).max(0.0);
                        now.checked_add(Duration::from_secs_f32(remaining / 1_000.0))
                    });
                if let Some(deadline) = deadline {
                    self.return_deadline_at = Some(
                        self.return_deadline_at
                            .map_or(deadline, |current| current.min(deadline)),
                    );
                }
                "cursor_predictive_return"
            } else if self.stage == CursorStage::Predicted
                && self.predicted_at.is_some_and(|started| {
                    now.checked_duration_since(started)
                        .is_some_and(|elapsed| elapsed > return_window)
                })
            {
                self.stage = CursorStage::Opponent;
                self.predicted_at = None;
                self.return_deadline_at = None;
                "cursor_prediction_expired"
            } else {
                "cursor_opponent_turn"
            }
        } else {
            self.reset_turn();
            "cursor_target_mismatch"
        }
    }

    fn physical_closing(&self, ball: &BallTelemetryDto) -> Option<(f32, f32)> {
        let relative = ball.relative_position?;
        let observed = ball.observed_ball_velocity?;
        let player = ball.player_velocity.unwrap_or_default();
        let x = observed.x - player.x;
        let y = observed.y - player.y;
        let z = observed.z - player.z;
        let distance =
            (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let speed = (x * x + y * y + z * z).sqrt();
        if !distance.is_finite() || distance <= f32::EPSILON || !speed.is_finite() || speed < 5.0 {
            return None;
        }
        let closing = -(relative.x * x + relative.y * y + relative.z * z) / distance;
        closing.is_finite().then_some((closing, speed))
    }

    fn physical_outbound(&self, ball: &BallTelemetryDto) -> bool {
        ball.reported_velocity_valid
            && ball.from.as_deref() == ball.local_player.as_deref()
            && self
                .physical_closing(ball)
                .is_some_and(|(closing, speed)| closing <= -(speed * 0.08).max(12.0))
    }

    fn physical_return(&self, ball: &BallTelemetryDto, return_window: Duration) -> bool {
        let deadline = ball
            .required_lead_ms
            .filter(|value| value.is_finite() && *value >= 0.0);
        let tti = ball
            .conservative_tti_ms
            .or(ball.time_to_impact_ms)
            .filter(|value| value.is_finite() && *value >= 0.0);
        ball.reported_velocity_valid
            && ball.from.as_deref().is_some_and(|from| {
                ball.local_player.as_deref() == Some(from)
                    || self
                        .selected
                        .as_ref()
                        .is_some_and(|selected| selected.name == from)
            })
            && ball
                .approach_dot
                .is_none_or(|approach| approach.is_finite() && approach >= 0.7)
            && self
                .physical_closing(ball)
                .is_some_and(|(closing, speed)| closing >= (speed * 0.65).max(40.0))
            && tti
                .zip(deadline)
                .is_some_and(|(tti, _)| tti <= return_window.as_secs_f32() * 1_000.0)
            && (ball.swept_contact || ball.predicted_miss.is_none_or(|miss| miss <= 0.0))
    }

    pub(super) fn predictive_return(&self) -> bool {
        matches!(self.stage, CursorStage::Predicted | CursorStage::Prepared)
    }

    pub(super) fn preparry_pending(&self) -> bool {
        self.stage == CursorStage::Predicted && !self.preparry_sent
    }

    pub(super) fn turn_handled(&self, ball: &BallTelemetryDto) -> bool {
        self.preparry_sent && self.ball_id == ball.ball_id
    }

    pub(super) fn record_input(&mut self, now: Instant, deadline_advanced: bool) {
        if matches!(self.stage, CursorStage::Predicted | CursorStage::Clash) {
            self.preparry_sent = true;
            self.deadline_advanced |= deadline_advanced;
            self.last_input_at = Some(now);
            if self.stage == CursorStage::Predicted {
                self.stage = CursorStage::Prepared;
            }
        }
    }

    pub(super) fn stage(&self) -> &'static str {
        self.stage.as_str()
    }

    pub(super) fn pair(&self) -> Option<String> {
        self.local_name
            .as_ref()
            .zip(self.selected.as_ref())
            .map(|(local, selected)| format!("{local}->{}", selected.name))
    }

    pub(super) fn turn_generation(&self) -> Option<u64> {
        (self.turn_generation > 0).then_some(self.turn_generation)
    }

    pub(super) fn return_deadline_ms(&self, now: Instant) -> Option<f32> {
        self.return_deadline_at.map(|deadline| {
            deadline
                .checked_duration_since(now)
                .unwrap_or_default()
                .as_secs_f32()
                * 1_000.0
        })
    }

    pub(super) fn last_input_ms(&self, now: Instant) -> Option<f32> {
        self.last_input_at
            .and_then(|last| now.checked_duration_since(last))
            .map(|elapsed| elapsed.as_secs_f32() * 1_000.0)
    }

    pub(super) fn preparry_sent(&self) -> bool {
        self.preparry_sent
    }

    pub(super) fn deadline_advanced(&self) -> bool {
        self.deadline_advanced
    }

    #[cfg(test)]
    pub(super) fn force_predicted(&mut self, ball_id: &str) {
        self.ball_id = Some(ball_id.to_string());
        self.stage = CursorStage::Predicted;
    }

    #[cfg(test)]
    pub(super) fn force_predicted_deadline(
        &mut self,
        ball_id: &str,
        now: Instant,
        deadline_ms: f32,
    ) {
        self.force_predicted(ball_id);
        self.return_deadline_at = now.checked_add(Duration::from_secs_f32(deadline_ms / 1_000.0));
    }
}

impl CombatEngine {
    pub(crate) fn set_cursor_target(
        &mut self,
        workspace: usize,
        local_root: usize,
        selected: Option<CursorTarget>,
    ) {
        if self
            .cursor_clash
            .select(workspace, local_root, selected.clone())
        {
            self.auto_spam.pause();
        }
        self.state.cursor_target = selected;
    }

    pub(crate) fn cursor_target(&self) -> Option<&CursorTarget> {
        self.state.cursor_target.as_ref()
    }

    pub(super) fn cursor_spam(
        &mut self,
        ball: &mut BallTelemetryDto,
        settings: &AppSettings,
        now: Instant,
    ) -> SourceSpamDecision {
        let tuning = &settings.auto_spam.tuning;
        let return_window = Duration::from_millis(u64::from(tuning.clash_latch_ms));
        let reason = self.cursor_clash.observe(ball, now, return_window);
        self.state.cursor_clash_reason = reason.to_string();
        self.state.observed_ball_target = ball.target.clone();
        self.state.cursor_snapshot_age_ms = self
            .state
            .cursor_target
            .as_ref()
            .map(|target| unix_ms().saturating_sub(target.sampled_at_ms));
        let speed = ball.stable_speed.or(ball.derived_speed).or(ball.speed);
        let tti = ball.conservative_tti_ms.or(ball.time_to_impact_ms);
        let predictive_return = self.cursor_clash.predictive_return();
        if predictive_return {
            ball.predictive_return = true;
            ball.target_state = "cursor_predicted_return".to_string();
            self.auto_parry.predictive_return = true;
        }
        let preparry = predictive_return && self.cursor_clash.preparry_pending();
        let clash_ready = reason == "cursor_return"
            && inbound_clash_ready(ball)
            && !ball.pulse_active
            && speed.is_some_and(|speed| speed.is_finite() && speed >= tuning.clash_minimum_speed)
            && tti.is_some_and(|tti| {
                tti.is_finite() && tti >= 0.0 && tti <= tuning.clash_maximum_tti_ms
            })
            && !self.spam_departing(ball);
        let ready = (preparry || clash_ready) && !ball.pulse_active;
        self.state.cursor_clash_stage = self.cursor_clash.stage().to_string();
        self.state.cursor_pair = self.cursor_clash.pair();
        self.state.cursor_turn_generation = self.cursor_clash.turn_generation();
        self.state.cursor_preparry_sent = self.cursor_clash.preparry_sent();
        self.state.cursor_return_deadline_ms = self.cursor_clash.return_deadline_ms(now);
        self.state.cursor_last_input_ms = self.cursor_clash.last_input_ms(now);
        self.state.cursor_deadline_advanced = self.cursor_clash.deadline_advanced();
        SourceSpamDecision {
            ready,
            predictive_return,
            reason: if preparry {
                "cursor_preparry"
            } else if reason == "cursor_return" && !ready {
                "cursor_waiting_for_contact"
            } else {
                reason
            },
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::math::Vec2;

    fn selected() -> CursorTarget {
        CursorTarget {
            player_address: 2,
            character_address: 22,
            generation: 1,
            name: "opponent".into(),
            screen: Vec2::default(),
            cursor: Vec2::default(),
            screen_distance: 0.0,
            sampled_at_ms: 1,
        }
    }

    fn ball(target: &str) -> BallTelemetryDto {
        BallTelemetryDto {
            ball_id: Some("ball".into()),
            target: Some(target.into()),
            local_player: Some("local".into()),
            local_alive: true,
            real_ball: true,
            snapshot_consistent: true,
            local_target: target == "local",
            ..Default::default()
        }
    }

    #[test]
    fn requires_observed_reciprocal_pair() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));
        assert_eq!(
            pair.observe(&ball("opponent"), now, window),
            "cursor_target_mismatch"
        );
        assert_eq!(
            pair.observe(&ball("local"), now, window),
            "cursor_waiting_for_opponent"
        );
        assert_eq!(
            pair.observe(&ball("opponent"), now + Duration::from_millis(10), window,),
            "cursor_opponent_turn"
        );
        assert_eq!(
            pair.observe(&ball("local"), now + Duration::from_millis(20), window,),
            "cursor_return"
        );
        assert_eq!(
            pair.observe(&ball("third"), now, window),
            "cursor_target_mismatch"
        );
        assert_eq!(
            pair.observe(&ball("local"), now, window),
            "cursor_waiting_for_opponent"
        );
    }

    #[test]
    fn a_slow_normal_return_keeps_the_pair_without_opening_spam() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));

        pair.observe(&ball("local"), now, window);
        pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);
        assert_eq!(
            pair.observe(&ball("local"), now + Duration::from_millis(131), window,),
            "cursor_return"
        );
        assert_eq!(
            pair.observe(&ball("local"), now + Duration::from_millis(140), window,),
            "cursor_return"
        );
    }

    #[test]
    fn physical_return_opens_preparry_before_the_target_attribute_changes() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));

        pair.observe(&ball("local"), now, window);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.pass_phase = "outbound_proof".into();
        outbound.reported_velocity_valid = true;
        outbound.relative_position = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 300.0,
            y: 0.0,
            z: 0.0,
        });
        outbound.closing_speed = Some(-300.0);
        assert_eq!(
            pair.observe(&outbound, now + Duration::from_millis(10), window),
            "cursor_opponent_turn"
        );

        let mut returning = outbound;
        returning.pass_phase = "armed".into();
        returning.observed_ball_velocity.as_mut().unwrap().x = -1_000.0;
        returning.closing_speed = Some(1_000.0);
        returning.stable_speed = Some(1_000.0);
        returning.approach_dot = Some(1.0);
        returning.swept_contact = true;
        returning.conservative_tti_ms = Some(50.0);
        returning.required_lead_ms = Some(36.0);

        assert_eq!(
            pair.observe(&returning, now + Duration::from_millis(20), window),
            "cursor_predictive_return"
        );
        assert_eq!(
            pair.return_deadline_ms(now + Duration::from_millis(20)),
            Some(14.0)
        );
    }

    #[test]
    fn selected_opponent_can_prove_the_return_but_a_third_player_cannot() {
        let now = Instant::now();
        let window = Duration::from_millis(120);
        for (from, expected) in [
            ("opponent", "cursor_predictive_return"),
            ("third", "cursor_opponent_turn"),
        ] {
            let mut pair = CursorClash::default();
            pair.select(1, 11, Some(selected()));
            pair.observe(&ball("local"), now, window);
            let mut outbound = ball("opponent");
            outbound.from = Some("local".into());
            outbound.reported_velocity_valid = true;
            outbound.relative_position = Some(crate::shared::math::Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            });
            outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            });
            pair.observe(&outbound, now + Duration::from_millis(10), window);

            let mut returning = outbound;
            returning.from = Some(from.into());
            returning.observed_ball_velocity.as_mut().unwrap().x = -1_000.0;
            returning.approach_dot = Some(1.0);
            returning.swept_contact = true;
            returning.conservative_tti_ms = Some(24.0);
            returning.required_lead_ms = Some(36.0);
            assert_eq!(
                pair.observe(&returning, now + Duration::from_millis(20), window),
                expected
            );
        }
    }

    #[test]
    fn a_far_selected_opponent_keeps_the_pair_until_the_ball_returns() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));

        pair.observe(&ball("local"), now, window);
        pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);

        assert_eq!(
            pair.observe(&ball("local"), now + Duration::from_millis(500), window),
            "cursor_return"
        );
    }

    #[test]
    fn a_completed_clash_opens_a_fresh_opponent_turn() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));

        pair.observe(&ball("local"), now, window);
        pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);
        let incoming = ball("local");
        pair.observe(&incoming, now + Duration::from_millis(20), window);
        pair.record_input(now + Duration::from_millis(20), false);
        assert!(pair.turn_handled(&incoming));

        assert_eq!(
            pair.observe(&ball("opponent"), now + Duration::from_millis(30), window),
            "cursor_opponent_turn"
        );
        assert_eq!(pair.turn_generation(), Some(2));
        assert!(!pair.preparry_sent());
    }

    #[test]
    fn inconsistent_sample_respawn_and_ball_change_break_pair() {
        for cause in 0..4 {
            let mut pair = CursorClash::default();
            let now = Instant::now();
            let window = Duration::from_millis(120);
            pair.select(1, 11, Some(selected()));
            pair.observe(&ball("local"), now, window);
            pair.observe(&ball("opponent"), now, window);
            let mut incoming = ball("local");
            match cause {
                0 => {
                    let mut transient = ball("opponent");
                    transient.snapshot_consistent = false;
                    pair.observe(&transient, now, window);
                }
                1 => {
                    pair.select(1, 12, Some(selected()));
                }
                2 => {
                    let mut target = selected();
                    target.character_address += 1;
                    pair.select(1, 11, Some(target));
                }
                _ => incoming.ball_id = Some("replacement".into()),
            }
            assert_eq!(
                pair.observe(&incoming, now, window),
                "cursor_waiting_for_opponent"
            );
        }
    }

    #[test]
    fn cooldown_reset_cannot_complete_or_manufacture_a_cursor_clash() {
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let settings = AppSettings::default();
        let mut incoming = ball("local");
        incoming.stable_speed = Some(1000.0);
        incoming.closing_speed = Some(1000.0);
        incoming.time_to_impact_ms = Some(15.0);
        incoming.pass_phase = "armed".into();
        incoming.block_cooldown_known = true;
        incoming.block_cooldown_component = Some(-0.4);
        let now = Instant::now();
        assert!(!engine.cursor_spam(&mut incoming, &settings, now).ready);
        incoming.block_cooldown_component = Some(0.5);
        assert!(!engine.cursor_spam(&mut incoming, &settings, now).ready);
        let mut opponent = ball("opponent");
        engine.cursor_spam(&mut opponent, &settings, now + Duration::from_millis(10));
        assert!(
            engine
                .cursor_spam(&mut incoming, &settings, now + Duration::from_millis(20))
                .ready
        );
        incoming.block_cooldown_active = true;
        incoming.block_cooldown_component = Some(-0.4);
        assert!(
            engine
                .cursor_spam(&mut incoming, &settings, now + Duration::from_millis(30))
                .ready
        );
        incoming.block_cooldown_active = false;
        incoming.block_cooldown_component = Some(0.5);
        assert!(
            engine
                .cursor_spam(&mut incoming, &settings, now + Duration::from_millis(40))
                .ready
        );
        incoming.pulse_active = true;
        assert!(
            !engine
                .cursor_spam(&mut incoming, &settings, now + Duration::from_millis(50))
                .ready
        );
    }

    #[test]
    fn target_change_and_death_clear_the_pair_without_nearest_player_fallback() {
        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));
        pair.observe(&ball("local"), now, window);
        pair.observe(&ball("opponent"), now, window);
        let mut replacement = selected();
        replacement.player_address = 3;
        replacement.name = "third".into();
        pair.select(1, 11, Some(replacement));
        assert_eq!(
            pair.observe(&ball("local"), now, window),
            "cursor_waiting_for_opponent"
        );
        pair.observe(&ball("third"), now, window);
        let mut dead = ball("local");
        dead.local_alive = false;
        assert_eq!(pair.observe(&dead, now, window), "cursor_unavailable");
        assert_eq!(
            pair.observe(&ball("local"), now, window),
            "cursor_waiting_for_opponent"
        );
        pair.select(1, 11, None);
        assert_eq!(
            pair.observe(&ball("local"), now, window),
            "cursor_unavailable"
        );
    }
}
