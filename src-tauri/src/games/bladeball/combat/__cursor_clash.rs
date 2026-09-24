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
    handoff_at: Option<Instant>,
    predicted_at: Option<Instant>,
    last_input_at: Option<Instant>,
    return_deadline_at: Option<Instant>,
    turn_generation: u64,
    outbound_seen: bool,
    preparry_sent: bool,
    close_preclick: bool,
    deadline_advanced: bool,
    stage: CursorStage,
}

impl CursorClash {
    fn reset_turn(&mut self) {
        self.stage = CursorStage::Waiting;
        self.opponent_at = None;
        self.handoff_at = None;
        self.predicted_at = None;
        self.last_input_at = None;
        self.return_deadline_at = None;
        self.turn_generation = 0;
        self.outbound_seen = false;
        self.preparry_sent = false;
        self.close_preclick = false;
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
        let selected_return = opponent
            && ball.from.as_deref() == Some(selected.name.as_str())
            && self.physical_return(ball, return_window);
        if local {
            if matches!(
                self.stage,
                CursorStage::Opponent | CursorStage::Predicted | CursorStage::Prepared
            ) && ball.from.as_deref() == Some(selected.name.as_str())
            {
                self.handoff_at = Some(now);
            }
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
        } else if opponent
            && (self.stage != CursorStage::Waiting
                || self.physical_outbound(ball)
                || selected_return)
        {
            if matches!(
                self.stage,
                CursorStage::Waiting | CursorStage::Local | CursorStage::Clash
            ) {
                self.turn_generation = self.turn_generation.saturating_add(1);
                self.opponent_at = Some(now);
                self.handoff_at =
                    (ball.from.as_deref() == ball.local_player.as_deref()).then_some(now);
                self.predicted_at = None;
                self.return_deadline_at = None;
                self.outbound_seen = false;
                self.preparry_sent = false;
                self.close_preclick = false;
                self.deadline_advanced = false;
                self.stage = CursorStage::Opponent;
            }
            if self.physical_outbound(ball) {
                self.outbound_seen = true;
            }
            if selected_return || (self.outbound_seen && self.physical_return(ball, return_window))
            {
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

    fn preclick(
        &mut self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        now: Instant,
    ) -> bool {
        if self.stage != CursorStage::Opponent
            || self.preparry_sent
            || ball.from.as_deref() != ball.local_player.as_deref()
        {
            return false;
        }
        let Some((distance, opponent)) = ball.distance.zip(opponent_distance).filter(|(d, o)| {
            d.is_finite()
                && o.is_finite()
                && *d >= 0.0
                && (0.0..=tuning.clash_player_distance).contains(o)
        }) else {
            return false;
        };
        if self.close_spam(ball, opponent_distance, tuning, now) {
            self.stage = CursorStage::Predicted;
            self.close_preclick = true;
            self.predicted_at = Some(now);
            self.return_deadline_at = Some(now);
            return true;
        }
        let speed = ball
            .command_speed
            .filter(|_| ball.command_velocity_valid)
            .or(ball.speed.filter(|_| ball.reported_velocity_valid))
            .filter(|speed| speed.is_finite() && *speed >= 5.0);
        let Some(speed) = speed else { return false };
        let window = f32::from(tuning.contact_rescue_window_ms.min(tuning.clash_latch_ms));
        if window <= 0.0 {
            return false;
        }
        let lead = ball
            .send_deadline_ms
            .or(ball.required_lead_ms)
            .filter(|lead| lead.is_finite() && *lead > 0.0)
            .unwrap_or(window);
        let pair_preclick =
            opponent <= tuning.contact_rescue_distance && self.fresh_turn(now, lead.min(window));
        let remaining_ms = if pair_preclick {
            (2.0 * opponent / speed * 1_000.0 - self.turn_age_ms(now).unwrap_or(0.0))
                .max(0.0)
                .min((distance + opponent) / speed * 1_000.0)
        } else {
            (distance + opponent) / speed * 1_000.0
        };
        if remaining_ms > lead.min(window) {
            return false;
        }
        self.stage = CursorStage::Predicted;
        self.close_preclick = true;
        self.predicted_at = Some(now);
        self.return_deadline_at = Some(now);
        true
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

    pub(super) fn physical_return(&self, ball: &BallTelemetryDto, return_window: Duration) -> bool {
        let deadline = ball
            .required_lead_ms
            .filter(|value| value.is_finite() && *value >= 0.0);
        let tti = ball
            .conservative_tti_ms
            .or(ball.time_to_impact_ms)
            .filter(|value| value.is_finite() && *value >= 0.0);
        ball.reported_velocity_valid
            && ball
                .relative_position
                .zip(ball.observed_ball_velocity)
                .is_some_and(|(position, velocity)| {
                    let distance = (position.x * position.x
                        + position.y * position.y
                        + position.z * position.z)
                        .sqrt();
                    -(position.x * velocity.x + position.y * velocity.y + position.z * velocity.z)
                        > distance * 5.0
                })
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

    pub(super) fn preclick_pending(&self) -> bool {
        self.close_preclick && self.preparry_pending()
    }

    pub(super) fn fresh_turn(&self, now: Instant, window_ms: f32) -> bool {
        self.turn_age_ms(now).is_some_and(|age| age <= window_ms)
    }

    pub(super) fn turn_age_ms(&self, now: Instant) -> Option<f32> {
        self.opponent_at
            .and_then(|at| now.checked_duration_since(at))
            .map(|age| age.as_secs_f32() * 1_000.0)
    }

    pub(super) fn turn_handled(&self, ball: &BallTelemetryDto) -> bool {
        self.preparry_sent && self.ball_id == ball.ball_id
    }

    pub(super) fn close_spam_age_ms(&self, now: Instant) -> Option<f32> {
        self.predicted_at
            .into_iter()
            .chain(self.handoff_at)
            .max()
            .and_then(|at| now.checked_duration_since(at))
            .map(|age| age.as_secs_f32() * 1_000.0)
    }

    pub(super) fn close_spam(
        &self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        now: Instant,
    ) -> bool {
        let Some((local, selected)) = ball.local_player.as_deref().zip(self.selected.as_ref())
        else {
            return false;
        };
        let pair = (ball.target.as_deref() == Some(selected.name.as_str())
            && ball.from.as_deref() == Some(local))
            || (ball.local_target
                && ball.target.as_deref() == Some(local)
                && ball.from.as_deref() == Some(selected.name.as_str()));
        matches!(
            self.stage,
            CursorStage::Opponent
                | CursorStage::Predicted
                | CursorStage::Prepared
                | CursorStage::Clash
        ) && self.ball_id == ball.ball_id
            && ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && pair
            && tuning.clash_latch_ms > 0
            && tuning.contact_rescue_window_ms > 0
            && self.close_spam_age_ms(now).is_some_and(|age| {
                age <= f32::from(if self.preparry_sent {
                    tuning.clash_latch_ms
                } else {
                    tuning.contact_rescue_window_ms.min(tuning.clash_latch_ms)
                })
            })
            && opponent_distance.is_some_and(|distance| {
                distance.is_finite()
                    && (0.0..=tuning
                        .contact_rescue_distance
                        .min(tuning.clash_player_distance))
                        .contains(&distance)
            })
    }

    pub(super) fn record_input(&mut self, now: Instant, deadline_advanced: bool) {
        if matches!(
            self.stage,
            CursorStage::Predicted | CursorStage::Prepared | CursorStage::Clash
        ) {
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
            self.state.cursor_target_distance = None;
        }
        self.state.cursor_target = selected;
    }

    pub(crate) fn cursor_target(&self) -> Option<&CursorTarget> {
        self.state.cursor_target.as_ref()
    }

    pub(super) fn cursor_spam(
        &mut self,
        ball: &mut BallTelemetryDto,
        opponent_distance: Option<f32>,
        settings: &AppSettings,
        now: Instant,
    ) -> SourceSpamDecision {
        let tuning = &settings.auto_spam.tuning;
        let return_window = Duration::from_millis(u64::from(tuning.clash_latch_ms));
        let mut reason = self.cursor_clash.observe(ball, now, return_window);
        let physical_return = self.cursor_clash.predictive_return()
            && self.cursor_clash.physical_return(ball, return_window);
        if ball.curve_rejected && physical_return {
            ball.curve_override = true;
        }
        let close_pair = !ball.slashes_fury_active
            && ball.reported_velocity_valid
            && ball
                .speed
                .is_some_and(|speed| speed.is_finite() && speed >= tuning.clash_minimum_speed)
            && ball.distance.is_some_and(|distance| {
                distance.is_finite() && (0.0..=tuning.contact_rescue_distance).contains(&distance)
            })
            && self
                .cursor_clash
                .close_spam(ball, opponent_distance, tuning, now);
        // the bounded close exchange owns spam, never ordinary parry or a released sof ball.
        let curve_hold = ball.curve_rejected && !ball.curve_override && !close_pair;
        if curve_hold {
            reason = "cursor_curve_hold";
        } else if auto_spam_distance_ready(
            ball,
            opponent_distance,
            auto_spam_windows(ball, settings),
        ) && self
            .cursor_clash
            .preclick(ball, opponent_distance, tuning, now)
        {
            reason = "cursor_close_preclick";
        }
        self.state.cursor_clash_reason = reason.to_string();
        self.state.observed_ball_target = ball.target.clone();
        self.state.cursor_target_distance = opponent_distance;
        self.state.cursor_snapshot_age_ms = self
            .state
            .cursor_target
            .as_ref()
            .map(|target| unix_ms().saturating_sub(target.sampled_at_ms));
        let speed = [
            ball.stable_speed,
            ball.derived_speed,
            ball.speed,
            ball.command_speed,
        ]
        .into_iter()
        .flatten()
        .filter(|speed| speed.is_finite() && *speed >= 0.0)
        .fold(0.0, f32::max);
        let tti = ball.conservative_tti_ms.or(ball.time_to_impact_ms);
        let predictive_return = !curve_hold && self.cursor_clash.predictive_return();
        if predictive_return {
            ball.predictive_return = true;
            ball.target_state = "cursor_predicted_return".to_string();
            self.auto_parry.predictive_return = true;
        }
        let preparry = predictive_return && self.cursor_clash.preparry_pending();
        let close_return = ball.distance.is_some_and(|distance| {
            distance.is_finite() && (0.0..=tuning.contact_rescue_distance).contains(&distance)
        }) && opponent_distance.is_some_and(|distance| {
            distance.is_finite() && (0.0..=tuning.clash_player_distance).contains(&distance)
        }) && tti.is_some_and(|tti| {
            tti.is_finite() && (0.0..=tuning.contact_rescue_window_ms as f32).contains(&tti)
        });
        let fast_return = speed >= tuning.clash_minimum_speed
            && tti.is_some_and(|tti| {
                tti.is_finite() && (0.0..=tuning.clash_maximum_tti_ms).contains(&tti)
            });
        let physical_contact = close_return
            && ball.pass_phase == "outbound_proof"
            && !ball.outbound_motion_seen
            && ball.reported_velocity_valid
            && ball.reported_velocity_trusted
            && ball
                .from
                .as_deref()
                .zip(ball.local_player.as_deref())
                .is_some_and(|(from, local)| from != local)
            && self
                .cursor_clash
                .physical_closing(ball)
                .is_some_and(|(closing, speed)| closing >= (speed * 0.65).max(40.0));
        let clash_ready = reason == "cursor_return"
            && ((inbound_clash_ready(ball) && (fast_return || close_return)) || physical_contact)
            && !ball.pulse_active
            && !self.spam_departing(ball);
        let close_spam = self
            .cursor_clash
            .close_spam(ball, opponent_distance, tuning, now)
            && auto_spam_distance_ready(ball, opponent_distance, auto_spam_windows(ball, settings));
        let ready = (preparry || close_spam || clash_ready) && !ball.pulse_active && !curve_hold;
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
            reason: if curve_hold {
                "cursor_curve_hold"
            } else if preparry {
                "cursor_preparry"
            } else if close_spam {
                "cursor_close_spam"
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
    fn selected_opponent_return_recovers_after_a_target_switch() {
        let now = Instant::now();
        for from in ["opponent", "previous_opponent", "local"] {
            let mut engine = CombatEngine::default();
            let mut previous = selected();
            previous.name = "previous_opponent".into();
            previous.character_address = 33;
            engine.set_cursor_target(1, 11, Some(previous));
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut incoming = ball("opponent");
            incoming.from = Some(from.into());
            incoming.distance = Some(12.0);
            incoming.reported_velocity_valid = true;
            incoming.relative_position = Some(crate::shared::math::Vec3 {
                x: 12.0,
                y: 0.0,
                z: 0.0,
            });
            incoming.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: -300.0,
                y: 0.0,
                z: 0.0,
            });
            incoming.player_velocity = Some(crate::shared::math::Vec3::default());
            incoming.approach_dot = Some(1.0);
            incoming.closing_speed = Some(300.0);
            incoming.speed = Some(300.0);
            incoming.conservative_tti_ms = Some(20.0);
            incoming.required_lead_ms = Some(70.0);
            incoming.predicted_miss = Some(0.0);
            let result =
                engine.cursor_spam(&mut incoming, Some(10.0), &AppSettings::default(), now);
            assert_eq!(
                result.ready,
                from == "opponent",
                "from={from}: {}",
                result.reason
            );
            assert_eq!(result.predictive_return, from == "opponent");
        }
    }

    #[test]
    fn fast_close_pair_keeps_a_bounded_pulse_window_through_curve_samples() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(4.0), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(3.0);
        outgoing.speed = Some(600.0);
        outgoing.reported_velocity_valid = true;
        outgoing.curve_rejected = true;
        outgoing.curve_dot = Some(-1.0);
        let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, now);
        assert!(decision.ready, "{}", decision.reason);
        assert!(
            !outgoing.curve_override,
            "close spam must not unlock ordinary parry"
        );

        for (distance, speed, fury) in
            [(20.0, 600.0, false), (3.0, 50.0, false), (3.0, 600.0, true)]
        {
            let mut rejected = outgoing.clone();
            rejected.distance = Some(distance);
            rejected.speed = Some(speed);
            rejected.slashes_fury_active = fury;
            let decision = engine.cursor_spam(
                &mut rejected,
                Some(4.0),
                &settings,
                now + Duration::from_millis(1),
            );
            assert!(
                !decision.ready,
                "distance={distance}, speed={speed}, fury={fury}"
            );
        }
        let expired = engine.cursor_spam(
            &mut outgoing,
            Some(4.0),
            &settings,
            now + Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms) + 1),
        );
        assert!(!expired.ready);
    }

    #[test]
    fn refine_curve_rejection_stops_close_spam_without_losing_the_pair() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut local = ball("local");
        local.distance = Some(6.0);
        engine.cursor_spam(&mut local, Some(5.0), &settings, now);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.distance = Some(6.0);
        outbound.curve_rejected = true;
        outbound.curve_dot = Some(-0.89);
        let held = engine.cursor_spam(
            &mut outbound,
            Some(5.0),
            &settings,
            now + Duration::from_millis(10),
        );
        assert!(!held.ready);
        assert!(!held.predictive_return);
        assert_eq!(held.reason, "cursor_curve_hold");
        assert_eq!(engine.cursor_target().unwrap().name, "opponent");
        outbound.curve_rejected = false;
        let recovered = engine.cursor_spam(
            &mut outbound,
            Some(5.0),
            &settings,
            now + Duration::from_millis(20),
        );
        assert!(recovered.ready);
    }

    #[test]
    fn refine_confirmed_close_return_can_resume_spam_during_a_curve_hold() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(10.0), &settings, now);
        let mut shot = ball("opponent");
        shot.from = Some("local".into());
        shot.distance = Some(12.0);
        shot.reported_velocity_valid = true;
        shot.relative_position = Some(crate::shared::math::Vec3 {
            x: 12.0,
            y: 0.0,
            z: 0.0,
        });
        shot.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        });
        shot.player_velocity = Some(crate::shared::math::Vec3::default());
        shot.curve_rejected = true;
        assert!(
            !engine
                .cursor_spam(
                    &mut shot,
                    Some(10.0),
                    &settings,
                    now + Duration::from_millis(4)
                )
                .ready
        );
        shot.observed_ball_velocity.as_mut().unwrap().x = -300.0;
        shot.approach_dot = Some(1.0);
        shot.conservative_tti_ms = Some(20.0);
        shot.required_lead_ms = Some(70.0);
        shot.predicted_miss = Some(0.0);
        let returned = engine.cursor_spam(
            &mut shot,
            Some(10.0),
            &settings,
            now + Duration::from_millis(16),
        );
        assert!(returned.ready, "{}", returned.reason);
        assert!(returned.predictive_return);
        assert!(shot.curve_override);
        shot.curve_override = false;
        shot.observed_ball_velocity.as_mut().unwrap().x = 20.0;
        shot.player_velocity.as_mut().unwrap().x = 100.0;
        let chasing = engine.cursor_spam(
            &mut shot,
            Some(10.0),
            &settings,
            now + Duration::from_millis(20),
        );
        assert!(
            !chasing.ready,
            "player pursuit must not manufacture a physical return"
        );
    }

    #[test]
    fn refine_new_opponent_recognizes_a_verified_local_departure() {
        let now = Instant::now();
        for origin in ["local", "third"] {
            let mut pair = CursorClash::default();
            pair.select(1, 11, Some(selected()));
            let mut outbound = ball("opponent");
            outbound.from = Some(origin.into());
            outbound.reported_velocity_valid = true;
            outbound.relative_position = Some(crate::shared::math::Vec3 {
                x: 8.0,
                y: 0.0,
                z: 0.0,
            });
            outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: 300.0,
                y: 0.0,
                z: 0.0,
            });
            let reason = pair.observe(&outbound, now, Duration::from_millis(120));
            assert_eq!(
                reason,
                if origin == "local" {
                    "cursor_opponent_turn"
                } else {
                    "cursor_target_mismatch"
                }
            );
            assert_eq!(
                pair.turn_generation(),
                if origin == "local" { Some(1) } else { None }
            );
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
        assert!(
            !engine
                .cursor_spam(&mut incoming, Some(8.0), &settings, now)
                .ready
        );
        incoming.block_cooldown_component = Some(0.5);
        assert!(
            !engine
                .cursor_spam(&mut incoming, Some(8.0), &settings, now)
                .ready
        );
        let mut opponent = ball("opponent");
        engine.cursor_spam(
            &mut opponent,
            Some(8.0),
            &settings,
            now + Duration::from_millis(10),
        );
        assert!(
            engine
                .cursor_spam(
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    now + Duration::from_millis(20)
                )
                .ready
        );
        incoming.block_cooldown_active = true;
        incoming.block_cooldown_component = Some(-0.4);
        assert!(
            engine
                .cursor_spam(
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    now + Duration::from_millis(30)
                )
                .ready
        );
        incoming.block_cooldown_active = false;
        incoming.block_cooldown_component = Some(0.5);
        assert!(
            engine
                .cursor_spam(
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    now + Duration::from_millis(40)
                )
                .ready
        );
        incoming.pulse_active = true;
        assert!(
            !engine
                .cursor_spam(
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    now + Duration::from_millis(50)
                )
                .ready
        );
    }

    #[test]
    fn fury_release_preclick_requires_a_physical_return() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        let activity = CombatActivity {
            auto_spam: true,
            ..Default::default()
        };
        let guards = CombatGuards::default();
        engine.spam_decision(
            1,
            &mut ball("local"),
            Some(2.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.slashes_fury_counter = Some(35);
        outgoing.distance = Some(2.0);
        outgoing.command_speed = Some(300.0);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(70.0);
        assert!(!engine.slashes_fury.observe(true, true, &outgoing, now));
        outgoing.slashes_fury_active = engine.slashes_fury.blocks_auto_parry();
        assert!(outgoing.slashes_fury_active);
        let decision = engine.spam_decision(
            1,
            &mut outgoing,
            Some(2.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );
        assert!(!decision.ready);
        assert_eq!(decision.reason, "slashes_fury_hold");
        assert!(outgoing.slashes_fury_active);
        assert!(engine.slashes_fury.blocks_normal_spam());
        outgoing.reported_velocity_valid = true;
        outgoing.relative_position = Some(crate::shared::math::Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        });
        outgoing.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -1_000.0,
            y: 0.0,
            z: 0.0,
        });
        outgoing.player_velocity = Some(crate::shared::math::Vec3::default());
        outgoing.approach_dot = Some(1.0);
        outgoing.conservative_tti_ms = Some(10.0);
        outgoing.predicted_miss = Some(0.0);
        let decision = engine.spam_decision(
            1,
            &mut outgoing,
            Some(2.0),
            &settings,
            activity,
            guards,
            false,
            now + Duration::from_millis(4),
        );
        assert!(decision.ready, "{}", decision.reason);
        assert!(!outgoing.slashes_fury_active);
        assert!(!engine.slashes_fury.blocks_normal_spam());
        assert!(auto_spam_guard(&outgoing, guards.auto_spam).is_none());
    }

    #[test]
    fn close_cursor_preclick_does_not_wait_for_inbound_motion() {
        let now = Instant::now();
        for case in 0..8 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            let activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let guards = CombatGuards::default();
            let mut outgoing = ball("opponent");
            outgoing.from = Some("local".into());
            outgoing.distance = Some(2.0);
            outgoing.command_speed = Some(300.0);
            outgoing.command_velocity_valid = true;
            outgoing.required_lead_ms = Some(70.0);
            let mut opponent_distance = Some(2.0);
            match case {
                1 => opponent_distance = Some(60.0),
                2 => settings.auto_spam.max_spam_distance = 1.0,
                3 => outgoing.from = Some("unrelated".into()),
                4 => outgoing.command_speed = Some(5.0),
                5 => outgoing.snapshot_consistent = false,
                6 => settings.auto_spam.tuning.clash_latch_ms = 0,
                7 => settings.auto_spam.tuning.clash_latch_ms = 5,
                _ => {}
            }
            engine.spam_decision(
                1,
                &mut ball("local"),
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            // the target edge arrived before its origin, so use the motion fallback.
            engine
                .cursor_clash
                .observe(&ball("opponent"), now, Duration::from_millis(120));
            let decision = engine.spam_decision(
                1,
                &mut outgoing,
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            assert_eq!(
                decision.ready,
                case == 0,
                "case {case}: {}",
                decision.reason
            );
            if case == 0 {
                assert!(decision.predictive_return);
                assert_eq!(engine.cursor_clash.return_deadline_ms(now), Some(0.0));
                assert!(engine.cursor_clash.preclick_pending());
                engine.cursor_clash.record_input(now, true);
                assert!(!engine.cursor_clash.preclick_pending());
                let repeated = engine.spam_decision(
                    1,
                    &mut outgoing,
                    opponent_distance,
                    &settings,
                    activity,
                    guards,
                    false,
                    now + Duration::from_millis(1),
                );
                assert!(repeated.ready);
                assert_eq!(repeated.reason, "cursor_close_spam");
                assert!(!engine.cursor_clash.preparry_pending());
            }
        }
    }

    #[test]
    fn close_spam_stops_when_its_pair_or_configured_window_is_lost() {
        let now = Instant::now();
        for case in 0..17 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            settings.auto_spam.min_spam_distance = 30.0;
            settings.auto_spam.max_spam_distance = 30.0;
            let mut activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let guards = CombatGuards::default();
            let mut opponent = Some(7.658869);
            engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
            let mut current = ball("opponent");
            current.from = Some("local".into());
            current.distance = Some(2.7880116);
            current.command_speed = Some(425.29922);
            current.command_velocity_valid = true;
            current.required_lead_ms = Some(71.0);
            assert!(
                engine
                    .cursor_spam(&mut current, opponent, &settings, now)
                    .ready
            );
            engine.cursor_clash.record_input(now, true);
            let mut at = now + Duration::from_millis(35);
            match case {
                1 => opponent = Some(8.1),
                2 => current.distance = Some(30.1),
                3 => current.target = Some("unrelated".into()),
                4 => current.from = Some("unrelated".into()),
                5 => current.snapshot_consistent = false,
                6 => current.local_alive = false,
                7 => current.ball_id = Some("replacement".into()),
                8 => current.observation_age_ms = Some(101.0),
                9 => current.pulse_active = true,
                10 => at = now + Duration::from_millis(121),
                11 => settings.auto_spam.tuning.contact_rescue_distance = 7.0,
                12 => settings.auto_spam.tuning.clash_latch_ms = 30,
                13 => settings.auto_spam.max_spam_distance = 2.0,
                14 => activity.auto_spam = false,
                15 => opponent = None,
                16 => {
                    let mut replacement = selected();
                    replacement.character_address += 1;
                    engine.set_cursor_target(1, 11, Some(replacement));
                }
                _ => {}
            }
            let decision = engine.spam_decision(
                1,
                &mut current,
                opponent,
                &settings,
                activity,
                guards,
                false,
                at,
            );
            assert_eq!(
                decision.ready,
                case == 0,
                "case {case}: {}",
                decision.reason
            );
        }
    }

    #[test]
    fn close_handoff_starts_spam_before_the_slow_command_estimate() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            ..Default::default()
        };
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let opponent = Some(3.6857345);
        engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(4.4436655);
        outgoing.command_speed = Some(61.342);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(119.3962);
        let decision = engine.cursor_spam(&mut outgoing, opponent, &settings, now);
        assert!(decision.ready, "{}", decision.reason);
        assert!(engine.cursor_clash.preclick_pending());
        assert!(engine.cursor_clash.close_spam(
            &outgoing,
            opponent,
            &settings.auto_spam.tuning,
            now
        ));
    }

    #[test]
    fn refine_close_handoff_keeps_spam_bounded_without_velocity() {
        let now = Instant::now();
        let calls = std::sync::Arc::new(std::sync::Mutex::new(
            super::super::tests::FakeCalls::default(),
        ));
        let mut engine = CombatEngine::default();
        engine.input = InputDispatcher::with_sink(
            Box::new(super::super::tests::FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.rps = 100;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        settings.auto_spam.tuning.contact_rescue_window_ms = 40;
        settings.auto_spam.tuning.clash_latch_ms = 120;
        let activity = FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        };
        engine.cursor_spam(&mut ball("local"), Some(4.0), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(10.0);
        outgoing.observation_age_ms = Some(0.0);
        let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, now);
        assert!(decision.ready);
        assert!(engine.cursor_clash.preparry_pending());
        engine.dispatch_cps_spam(
            outgoing.clone(),
            &settings,
            activity,
            now,
            Duration::from_millis(500),
        );
        assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);

        for elapsed in [41, 80, 120] {
            let at = now + Duration::from_millis(elapsed);
            let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, at);
            assert!(decision.ready, "at {elapsed}: {}", decision.reason);
            engine.dispatch_cps_spam(
                outgoing.clone(),
                &settings,
                activity,
                at,
                Duration::from_millis(500),
            );
        }
        assert!(
            !engine
                .cursor_spam(
                    &mut outgoing,
                    Some(4.0),
                    &settings,
                    now + Duration::from_millis(121),
                )
                .ready
        );
    }

    #[test]
    fn close_return_can_start_spam_without_an_earlier_preparry() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            ..Default::default()
        };
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        engine.cursor_spam(&mut ball("local"), Some(0.3522587), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(33.061962);
        assert!(
            !engine
                .cursor_spam(&mut outgoing, Some(0.3522587), &settings, now)
                .ready
        );
        let mut incoming = ball("local");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(29.60719);
        incoming.pass_phase = "outbound_proof".into();
        incoming.outbound_motion_seen = true;
        let at = now + Duration::from_millis(38);
        let decision = engine.cursor_spam(&mut incoming, Some(0.3522587), &settings, at);
        assert!(decision.ready, "{}", decision.reason);
        assert_eq!(decision.reason, "cursor_close_spam");
        assert!(!engine.cursor_clash.preparry_sent());
    }

    #[test]
    fn contact_handoff_requires_a_fresh_pair_inside_user_limits() {
        let now = Instant::now();
        for case in 0..16 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings {
                combat_logic_mode: CombatLogicMode::External2,
                ..Default::default()
            };
            settings.auto_spam.min_spam_distance = 30.0;
            settings.auto_spam.max_spam_distance = 30.0;
            let mut activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let mut opponent = Some(0.35);
            let mut incoming = ball("local");
            incoming.from = Some("opponent".into());
            incoming.distance = Some(29.6);
            if case != 1 {
                engine
                    .cursor_clash
                    .observe(&ball("local"), now, Duration::from_millis(120));
                engine
                    .cursor_clash
                    .observe(&ball("opponent"), now, Duration::from_millis(120));
            }
            match case {
                2 => incoming.from = Some("third".into()),
                3 => incoming.target = Some("third".into()),
                4 => opponent = Some(8.1),
                5 => incoming.distance = Some(30.1),
                6 => incoming.snapshot_consistent = false,
                7 => incoming.local_alive = false,
                8 => incoming.ball_id = Some("replacement".into()),
                9 => incoming.observation_age_ms = Some(101.0),
                10 => incoming.pulse_active = true,
                11 => settings.auto_spam.tuning.contact_rescue_window_ms = 0,
                12 => settings.auto_spam.tuning.clash_latch_ms = 0,
                13 => settings.auto_spam.tuning.contact_rescue_distance = 0.3,
                14 => activity.auto_spam = false,
                15 => opponent = None,
                _ => {}
            }
            let decision = engine.spam_decision(
                1,
                &mut incoming,
                opponent,
                &settings,
                activity,
                CombatGuards::default(),
                false,
                now,
            );
            assert_eq!(
                decision.ready,
                case == 0,
                "case {case}: {}",
                decision.reason
            );
            if case == 0 {
                assert!(
                    !engine
                        .cursor_spam(
                            &mut incoming,
                            opponent,
                            &settings,
                            now + Duration::from_millis(49)
                        )
                        .ready
                );
            }
        }
    }

    #[test]
    fn close_preparry_keeps_spam_running_at_the_configured_rate() {
        let now = Instant::now();
        for rate in [20, 100] {
            let calls = std::sync::Arc::new(std::sync::Mutex::new(
                super::super::tests::FakeCalls::default(),
            ));
            let mut engine = CombatEngine::default();
            engine.input = InputDispatcher::with_sink(
                Box::new(super::super::tests::FakeInput {
                    calls: calls.clone(),
                }),
                now,
            );
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            settings.auto_spam.rps = rate;
            settings.auto_spam.parry_type = ParryType::Keyboard;
            settings.auto_spam.min_spam_distance = 30.0;
            settings.auto_spam.max_spam_distance = 30.0;
            let activity = FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            };
            let opponent = Some(7.658869);
            engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
            for elapsed in 0..=181 {
                let at = now + Duration::from_millis(elapsed);
                let mut current = ball(if elapsed < 60 { "opponent" } else { "local" });
                current.from = Some(if elapsed < 60 { "local" } else { "opponent" }.into());
                current.distance = Some(2.7880116);
                current.command_speed = Some(425.29922);
                current.command_velocity_valid = true;
                current.required_lead_ms = Some(71.0);
                current.pass_phase = "outbound_proof".into();
                current.outbound_motion_seen = true;
                let decision = engine.cursor_spam(&mut current, opponent, &settings, at);
                assert_eq!(
                    decision.ready,
                    elapsed <= 180,
                    "rate {rate}, at {elapsed}: {}",
                    decision.reason
                );
                if decision.ready {
                    engine.dispatch_cps_spam(
                        current,
                        &settings,
                        activity,
                        at,
                        Duration::from_millis(500),
                    );
                }
                let expected = 1 + (elapsed.min(180) * u64::from(rate)) / 1000;
                assert_eq!(
                    calls.lock().unwrap().external2_spam.len() as u64,
                    expected,
                    "rate {rate}, at {elapsed}"
                );
            }
            let calls = calls.lock().unwrap();
            assert!(calls.external2_spam.iter().all(|pulses| *pulses == 1));
            assert!(
                calls
                    .external2_spam_types
                    .iter()
                    .all(|kind| *kind == ParryType::Keyboard)
            );
            assert!(calls.external2_spam_alternating.iter().all(|value| !value));
            assert!(calls.external2_spam_holds.iter().all(|hold| *hold == 0));
        }
    }

    #[test]
    fn touching_pair_counts_down_from_the_target_switch() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let opponent = Some(2.1036425);
        engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(2.1544185);
        outgoing.command_speed = Some(72.864174);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(71.0);
        engine
            .cursor_clash
            .observe(&ball("opponent"), now, Duration::from_millis(120));
        for elapsed in [0, 5, 9, 10] {
            let at = now + Duration::from_millis(elapsed);
            let decision = engine.cursor_spam(&mut outgoing, opponent, &settings, at);
            assert_eq!(
                decision.ready,
                elapsed == 10,
                "at {elapsed}: {}",
                decision.reason
            );
        }
        engine
            .cursor_clash
            .record_input(now + Duration::from_millis(10), true);
        assert!(
            engine
                .cursor_spam(
                    &mut outgoing,
                    opponent,
                    &settings,
                    now + Duration::from_millis(11)
                )
                .ready
        );
        assert!(!engine.cursor_clash.preparry_pending());
        engine.cursor_spam(
            &mut ball("local"),
            opponent,
            &settings,
            now + Duration::from_millis(20),
        );
        engine.cursor_clash.observe(
            &ball("opponent"),
            now + Duration::from_millis(21),
            Duration::from_millis(120),
        );
        assert!(
            !engine
                .cursor_spam(
                    &mut outgoing,
                    opponent,
                    &settings,
                    now + Duration::from_millis(21)
                )
                .ready
        );
        assert!(
            engine
                .cursor_spam(
                    &mut outgoing,
                    opponent,
                    &settings,
                    now + Duration::from_millis(31)
                )
                .ready
        );
    }

    #[test]
    fn touching_pair_preclick_uses_the_fresh_target_switch() {
        let now = Instant::now();
        for case in 0..8 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            settings.auto_spam.min_spam_distance = 30.0;
            settings.auto_spam.max_spam_distance = 30.0;
            let mut outgoing = ball("opponent");
            outgoing.from = Some("local".into());
            outgoing.distance = Some(19.880959);
            outgoing.command_speed = Some(72.99664);
            outgoing.command_velocity_valid = true;
            outgoing.required_lead_ms = Some(71.6325);
            let mut opponent_distance = Some(0.48021206);
            match case {
                1 => settings.auto_spam.max_spam_distance = 19.0,
                2 => opponent_distance = Some(9.0),
                3 => settings.auto_spam.tuning.contact_rescue_distance = 0.4,
                4 => settings.auto_spam.tuning.contact_rescue_window_ms = 10,
                5 => outgoing.from = Some("unrelated".into()),
                _ => {}
            }
            if case != 6 {
                engine.cursor_spam(&mut ball("local"), opponent_distance, &settings, now);
            }
            if case == 7 {
                let mut unread_speed = outgoing.clone();
                unread_speed.from = None;
                unread_speed.command_velocity_valid = false;
                unread_speed.reported_velocity_valid = false;
                engine.cursor_spam(&mut unread_speed, opponent_distance, &settings, now);
            }
            engine
                .cursor_clash
                .observe(&ball("opponent"), now, Duration::from_millis(120));
            let at = now + Duration::from_millis(if case == 7 { 49 } else { 1 });
            let decision = engine.cursor_spam(&mut outgoing, opponent_distance, &settings, at);
            assert_eq!(
                decision.ready,
                case == 0,
                "case {case}: {}",
                decision.reason
            );
            if case == 0 {
                let calls = std::sync::Arc::new(std::sync::Mutex::new(
                    super::super::tests::FakeCalls::default(),
                ));
                engine.input = InputDispatcher::with_sink(
                    Box::new(super::super::tests::FakeInput {
                        calls: calls.clone(),
                    }),
                    now,
                );
                settings.auto_spam.rps = 100;
                settings.auto_spam.parry_type = ParryType::Keyboard;
                engine.auto_spam.rate = 100;
                engine.auto_spam.last_tick = Some(now);
                let activity = FeatureActivity {
                    input_allowed: true,
                    external2_mode: true,
                    ..Default::default()
                };
                let sent = engine.dispatch_cps_spam(
                    outgoing.clone(),
                    &settings,
                    activity,
                    at,
                    Duration::from_millis(500),
                );
                assert_eq!(sent.decision, "cursor_preparry");
                assert_eq!(calls.lock().unwrap().external2_spam, [1]);
                assert_eq!(
                    calls.lock().unwrap().external2_spam_types,
                    [ParryType::Keyboard]
                );
                assert!(
                    engine
                        .cursor_spam(&mut outgoing, opponent_distance, &settings, at)
                        .ready
                );
                assert!(!engine.cursor_clash.preparry_pending());
                engine.dispatch_cps_spam(
                    outgoing.clone(),
                    &settings,
                    activity,
                    at,
                    Duration::from_millis(500),
                );
                assert_eq!(calls.lock().unwrap().external2_spam, [1]);
                engine.cursor_spam(&mut ball("local"), opponent_distance, &settings, at);
                outgoing.pass_generation += 1;
                let next = at + Duration::from_millis(2);
                assert!(
                    engine
                        .cursor_spam(&mut outgoing, opponent_distance, &settings, next)
                        .ready
                );
                engine.dispatch_cps_spam(
                    outgoing,
                    &settings,
                    activity,
                    next,
                    Duration::from_millis(500),
                );
                assert_eq!(calls.lock().unwrap().external2_spam, [1, 1]);
            }
        }
    }

    #[test]
    fn close_preclick_uses_travel_time_inside_the_configured_ball_window() {
        let now = Instant::now();
        for case in 0..10 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            settings.auto_spam.min_spam_distance = 33.0;
            settings.auto_spam.max_spam_distance = 30.0;
            settings.auto_spam.spam_threshold = 1.5;
            let activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let guards = CombatGuards::default();
            let mut outgoing = ball("opponent");
            outgoing.from = Some("local".into());
            outgoing.distance = Some(19.880959);
            outgoing.command_speed = Some(429.92285);
            outgoing.command_velocity_valid = true;
            outgoing.required_lead_ms = Some(111.1444);
            let mut opponent_distance = Some(0.48021206);
            match case {
                1 => {
                    outgoing.distance = Some(5.597216);
                    outgoing.command_speed = Some(478.43683);
                    opponent_distance = Some(8.416839);
                }
                2 => settings.auto_spam.max_spam_distance = 19.0,
                3 => settings.auto_spam.tuning.clash_player_distance = 0.4,
                4 => settings.auto_spam.tuning.contact_rescue_window_ms = 1,
                5 => {
                    outgoing.command_speed = Some(300.0);
                    opponent_distance = Some(14.0);
                }
                6 => opponent_distance = None,
                7 => opponent_distance = Some(16.0),
                8 => outgoing.target = Some("unrelated".into()),
                9 => outgoing.required_lead_ms = Some(1.0),
                _ => {}
            }
            engine.spam_decision(
                1,
                &mut ball("local"),
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            // the target edge arrived before its origin, so use the motion fallback.
            engine
                .cursor_clash
                .observe(&ball("opponent"), now, Duration::from_millis(120));
            let decision = engine.spam_decision(
                1,
                &mut outgoing,
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            assert_eq!(decision.ready, case < 2, "case {case}: {}", decision.reason);
            if case < 2 {
                assert!(engine.cursor_clash.preclick_pending());
                engine.cursor_clash.record_input(now, true);
                let repeated = engine.spam_decision(
                    1,
                    &mut outgoing,
                    opponent_distance,
                    &settings,
                    activity,
                    guards,
                    false,
                    now + Duration::from_millis(1),
                );
                assert_eq!(repeated.ready, case == 0);
                assert!(!engine.cursor_clash.preparry_pending());
            }
        }
    }

    #[test]
    fn close_cursor_return_waits_for_physical_departure() {
        let now = Instant::now();
        for case in 0..7 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            let mut incoming = ball("local");
            incoming.from = Some("opponent".into());
            incoming.distance = Some(6.635668);
            incoming.relative_position = Some(crate::shared::math::Vec3 {
                x: 1.2069855,
                y: -2.3012714,
                z: 6.105688,
            });
            incoming.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: -39.98701,
                y: -31.584438,
                z: -123.75679,
            });
            incoming.command_velocity = Some(crate::shared::math::Vec3 {
                x: -99.932884,
                y: 32.013023,
                z: 383.8175,
            });
            incoming.command_velocity_valid = true;
            incoming.reported_velocity_valid = true;
            incoming.reported_velocity_trusted = true;
            incoming.conservative_tti_ms = Some(9.139582);
            incoming.pass_phase = "outbound_proof".into();
            match case {
                1 => incoming.outbound_motion_seen = true,
                2 => incoming.from = Some("local".into()),
                3 => incoming.reported_velocity_trusted = false,
                4 => incoming.observed_ball_velocity.as_mut().unwrap().z = 123.75679,
                5 => incoming.distance = Some(30.0),
                6 => incoming.player_velocity = incoming.observed_ball_velocity,
                _ => {}
            }
            let activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let guards = CombatGuards::default();
            for target in ["local", "opponent"] {
                engine.spam_decision(
                    1,
                    &mut ball(target),
                    Some(0.7021751),
                    &settings,
                    activity,
                    guards,
                    false,
                    now,
                );
            }
            // no origin on the target edge: proximity alone cannot arm the pair.
            engine
                .cursor_clash
                .observe(&ball("local"), now, Duration::from_millis(120));
            let decision = engine.spam_decision(
                1,
                &mut incoming,
                Some(0.7021751),
                &settings,
                activity,
                guards,
                false,
                now,
            );
            assert_eq!(
                decision.ready,
                case == 0,
                "case {case}: {}",
                decision.reason
            );
        }
    }

    #[test]
    fn close_cursor_return_uses_the_configured_contact_window() {
        let now = Instant::now();
        for case in 0..12 {
            let mut engine = CombatEngine::default();
            engine.set_cursor_target(1, 11, Some(selected()));
            let mut settings = AppSettings::default();
            settings.combat_logic_mode = CombatLogicMode::External2;
            settings.auto_spam.max_spam_distance = 30.0;
            let mut incoming = ball("local");
            incoming.from = Some("opponent".into());
            incoming.distance = Some(7.2316117);
            incoming.stable_speed = Some(27.54696);
            incoming.speed = Some(239.4573);
            incoming.command_speed = Some(239.4573);
            incoming.command_velocity_valid = true;
            incoming.command_velocity = Some(crate::shared::math::Vec3 {
                x: 51.443577,
                y: -14.179768,
                z: -233.43585,
            });
            incoming.relative_position = Some(crate::shared::math::Vec3 {
                x: 0.27119446,
                y: -1.824358,
                z: 6.9924517,
            });
            incoming.closing_speed = Some(220.20938);
            incoming.approach_dot = Some(0.22814526);
            incoming.conservative_tti_ms = Some(12.975712);
            incoming.pass_phase = "committed".into();
            let mut opponent_distance = Some(4.6118045);
            match case {
                1 => settings.auto_spam.tuning.contact_rescue_distance = 6.0,
                2 => settings.auto_spam.tuning.contact_rescue_window_ms = 10,
                3 => settings.auto_spam.tuning.clash_player_distance = 4.0,
                4 => settings.auto_spam.max_spam_distance = 6.0,
                5 => opponent_distance = None,
                6 => incoming.closing_speed = Some(-220.0),
                7 => incoming.pulse_active = true,
                8 => opponent_distance = Some(60.0),
                9 => {
                    incoming.distance = Some(20.0);
                    incoming.command_speed = Some(300.0);
                }
                10 => incoming.conservative_tti_ms = Some(-1.0),
                11 => incoming.conservative_tti_ms = Some(f32::NAN),
                _ => {}
            }
            let activity = CombatActivity {
                auto_spam: true,
                ..Default::default()
            };
            let guards = CombatGuards::default();
            for target in ["local", "opponent"] {
                engine.spam_decision(
                    1,
                    &mut ball(target),
                    opponent_distance,
                    &settings,
                    activity,
                    guards,
                    false,
                    now,
                );
            }
            // no origin on the target edge: proximity alone cannot arm the pair.
            engine
                .cursor_clash
                .observe(&ball("local"), now, Duration::from_millis(120));
            let decision = engine.spam_decision(
                1,
                &mut incoming,
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            assert_eq!(
                decision.ready,
                matches!(case, 0 | 9),
                "case {case}: {}",
                decision.reason
            );
            if case == 0 {
                engine.auto_parry.queue_intent(incoming.clone());
                let decision = engine.spam_decision(
                    1,
                    &mut incoming,
                    opponent_distance,
                    &settings,
                    activity,
                    guards,
                    false,
                    now,
                );
                assert!(!decision.ready);
                assert_eq!(decision.reason, "primary_parry_ready");
                assert!(engine.auto_parry.has_intent());
            }
        }
    }

    #[test]
    fn cursor_spam_respects_distance_settings_on_every_return() {
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.min_spam_distance = 0.0;
        settings.auto_spam.max_spam_distance = 40.0;
        settings.auto_spam.spam_threshold = 1.0;
        let activity = CombatActivity {
            auto_spam: true,
            ..Default::default()
        };
        let guards = CombatGuards::default();
        let now = Instant::now();
        let mut incoming = ball("local");
        incoming.stable_speed = Some(1000.0);
        incoming.closing_speed = Some(1000.0);
        incoming.distance = Some(10.0);
        incoming.time_to_impact_ms = Some(15.0);
        incoming.pass_phase = "armed".into();
        engine.spam_decision(
            1,
            &mut incoming,
            Some(8.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );
        engine.spam_decision(
            1,
            &mut ball("opponent"),
            Some(8.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );

        for distance in [None, Some(90.0), Some(f32::NAN), Some(-1.0)] {
            let decision = engine.spam_decision(
                1,
                &mut incoming,
                distance,
                &settings,
                activity,
                guards,
                true,
                now,
            );
            assert!(!decision.ready, "unexpected spam at {distance:?}");
        }
        assert!(
            engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
        settings.auto_spam.spam_threshold = 0.1;
        assert!(
            !engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
        settings.auto_spam.spam_threshold = 1.0;
        settings.auto_spam.max_spam_distance = 5.0;
        assert!(
            !engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
        settings.auto_spam.max_spam_distance = 40.0;
        settings.auto_spam.min_spam_distance_speed_divisor = 100.0;
        assert!(
            !engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
        settings.auto_spam.min_spam_distance_speed_divisor = 5.0;
        settings.auto_spam.max_speed_divisor = 100.0;
        assert!(
            !engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
        settings.auto_spam.min_spam_distance = 12.0;
        assert!(
            engine
                .spam_decision(
                    1,
                    &mut incoming,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
                .ready
        );
    }

    #[test]
    fn predicted_return_cannot_bypass_the_spam_distance_limit() {
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.max_spam_distance = 30.0;
        let activity = CombatActivity {
            auto_spam: true,
            ..Default::default()
        };
        let guards = CombatGuards::default();
        let now = Instant::now();
        engine.spam_decision(
            1,
            &mut ball("local"),
            Some(8.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );
        let mut returning = ball("opponent");
        returning.from = Some("local".into());
        returning.distance = Some(20.0);
        returning.reported_velocity_valid = true;
        returning.relative_position = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        returning.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 300.0,
            y: 0.0,
            z: 0.0,
        });
        engine.spam_decision(
            1,
            &mut returning,
            Some(8.0),
            &settings,
            activity,
            guards,
            false,
            now,
        );
        returning.observed_ball_velocity.as_mut().unwrap().x = -1000.0;
        returning.approach_dot = Some(1.0);
        returning.swept_contact = true;
        returning.conservative_tti_ms = Some(24.0);
        returning.required_lead_ms = Some(36.0);
        for distance in [None, Some(90.0)] {
            let decision = engine.spam_decision(
                1,
                &mut returning,
                distance,
                &settings,
                activity,
                guards,
                false,
                now,
            );
            assert!(decision.predictive_return);
            assert!(!decision.ready);
            assert_eq!(decision.reason, "spam_out_of_range");
        }
        assert!(
            engine
                .spam_decision(
                    1,
                    &mut returning,
                    Some(8.0),
                    &settings,
                    activity,
                    guards,
                    false,
                    now
                )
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
