use super::*;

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
        self.preclick_position = None;
        self.deadline_advanced = false;
        self.spacing_sample = None;
        self.separation_speed = 0.0;
        self.separating = false;

    }

    pub(super) fn sample_spacing(&mut self, distance: Option<f32>, now: Instant) {

        let Some(distance) = distance.filter(|distance| distance.is_finite() && *distance >= 0.0) else {

            self.spacing_sample = None;
            self.separation_speed = 0.0;
            return;

        };

        if let Some((previous, at)) = self.spacing_sample {

            let Some(elapsed) = now.checked_duration_since(at) else {

                self.spacing_sample = None;
                self.separation_speed = 0.0;
                return;

            };
            if elapsed.is_zero() {
                return;
            }
            if distance != previous {
                self.separating = distance > previous;
            }
            if elapsed > Duration::from_millis(100) {
                self.separation_speed = 0.0;
            } else if distance == previous {
                // duplicate snapshots must not erase movement or amplify its derivative.
                return;
            } else {
                self.separation_speed = (distance - previous) / elapsed.as_secs_f32();
            }

        }

        self.spacing_sample = Some((distance, now));

    }

    pub(in crate::games::bladeball::combat) fn spacing_ready(
        &self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        target_window: f32,
        now: Instant,
    ) -> bool {

        let Some(distance) = opponent_distance.filter(|distance| {
            distance.is_finite() && target_window.is_finite() && (0.0..=target_window).contains(distance)
        }) else {
            return false;
        };
        let horizon_ms = ball
            .required_lead_ms
            .filter(|lead| lead.is_finite() && *lead >= 0.0)
            .unwrap_or(tuning.clash_maximum_tti_ms)
            .max(tuning.clash_maximum_tti_ms)
            .min(f32::from(tuning.clash_latch_ms));
        if !horizon_ms.is_finite() || horizon_ms <= 0.0 {
            return false;
        }
        // an actual incoming deadline survives separation; idle repeated clicks do not.
        let fresh_motion =
            ball.reported_velocity_valid && ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age));
        if fresh_motion
            && ((ball.local_target && ball.current_contact)
                || self.physical_return(ball, Duration::from_secs_f32(horizon_ms / 1_000.0)))
        {
            return true;
        }
        let separating = self
            .spacing_sample
            .and_then(|(_, at)| now.checked_duration_since(at))
            .filter(|age| *age <= Duration::from_millis(100))
            .map_or(0.0, |_| self.separation_speed.max(0.0));
        let projected = distance + separating * horizon_ms / 1_000.0;
        let contact = tuning.contact_rescue_distance.min(tuning.clash_player_distance);
        let Some(ball_distance) = ball.distance.filter(|distance| distance.is_finite() && *distance >= 0.0) else {
            return false;
        };
        let speed = ball
            .observed_ball_velocity
            .map(|velocity| {
                (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt()
            })
            .or(ball.speed)
            .filter(|speed| speed.is_finite() && *speed >= 5.0);
        let trip = if ball.from == ball.local_player && !ball.local_target {
            (projected - ball_distance).abs() + projected
        } else {
            2.0 * projected
        };
        let overlap =
            (2.0 + ball.ball_radius.filter(|radius| radius.is_finite() && *radius >= 0.0).unwrap_or(0.0)).min(contact);
        // fast outward travel must not keep pressing after the players separate.
        if self.separating && distance > overlap {
            return false;
        }
        if projected <= contact
            && (projected <= overlap
                || (fresh_motion && speed.is_some_and(|speed| trip / speed * 1_000.0 <= horizon_ms)))
        {
            return true;
        }
        if !fresh_motion || projected > target_window {
            return false;
        }
        let outbound_due = self.outbound_position(ball, opponent_distance, tuning, now).is_some();
        let curve_hold = ball.curve_rejected && !ball.curve_override && !outbound_due;
        let Some(speed) = speed else {
            return false;
        };
        if ball.from == ball.local_player
            && !ball.local_target
            && let Some(target) = self.selected.as_ref()
            && let Some(opponent_position) = target.position
        {

            // a submitted trip follows fresh physical travel, not a lagging command.
            if curve_hold
                && (!self.preparry_sent
                    || self.preclick_position.is_none()
                    || !self.continuing(ball, tuning, now)
                    || ball.slashes_fury_active
                    || ball.ability_takeover_active)
            {
                return false;
            }
            if !unix_ms().checked_sub(target.sampled_at_ms).is_some_and(|age| age <= 100) {
                return false;
            }
            return ball.position.zip(ball.observed_ball_velocity).is_some_and(|(position, velocity)| {
                crate::games::bladeball::auto_parry::preclick_time_ms(position, opponent_position, velocity, projected)
                    .is_some_and(|trip| trip <= horizon_ms)
            });

        }
        // command speed can stay high while a curve physically stalls the ball.
        !curve_hold && (outbound_due || trip / speed * 1_000.0 <= horizon_ms)

    }

    pub(super) fn select(&mut self, workspace: usize, local_root: usize, selected: Option<CursorTarget>) -> bool {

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

    pub(super) fn observe(&mut self, ball: &BallTelemetryDto, now: Instant, return_window: Duration) -> &'static str {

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
        if ball.observation_age_ms.is_some_and(|age| !age.is_finite() || age > 100.0) {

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
            )
                && ball.from.as_deref() == Some(selected.name.as_str())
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

        } else if opponent && (self.stage != CursorStage::Waiting || self.physical_outbound(ball) || selected_return) {

            if matches!(
                self.stage,
                CursorStage::Waiting | CursorStage::Local | CursorStage::Clash
            ) {

                self.turn_generation = self.turn_generation.saturating_add(1);
                self.opponent_at = Some(now);
                self.handoff_at = (ball.from.as_deref() == ball.local_player.as_deref()).then_some(now);
                self.predicted_at = None;
                self.return_deadline_at = None;
                self.outbound_seen = false;
                self.preparry_sent = false;
                self.close_preclick = false;
                self.preclick_position = None;
                self.deadline_advanced = false;
                self.stage = CursorStage::Opponent;

            }
            if self.physical_outbound(ball) {
                self.outbound_seen = true;
            }
            if selected_return || (self.outbound_seen && self.physical_return(ball, return_window)) {

                if self.stage != CursorStage::Prepared {
                    self.stage = CursorStage::Predicted;
                }
                self.predicted_at.get_or_insert(now);
                let deadline = ball.conservative_tti_ms.or(ball.time_to_impact_ms).zip(ball.required_lead_ms).and_then(
                    |(tti, lead)| {

                        let remaining = (tti - lead).max(0.0);
                        now.checked_add(Duration::from_secs_f32(remaining / 1_000.0))

                    },
                );
                if let Some(deadline) = deadline {
                    self.return_deadline_at =
                        Some(self.return_deadline_at.map_or(deadline, |current| current.min(deadline)));
                }
                "cursor_predictive_return"

            } else if self.stage == CursorStage::Predicted
                && self.predicted_at.is_some_and(|started| {
                    now.checked_duration_since(started).is_some_and(|elapsed| elapsed > return_window)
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

    pub(in crate::games::bladeball::combat) fn stage(&self) -> &'static str {

        self.stage.as_str()

    }

    pub(in crate::games::bladeball::combat) fn pair(&self) -> Option<String> {

        self.local_name
            .as_ref()
            .zip(self.selected.as_ref())
            .map(|(local, selected)| format!("{local}->{}", selected.name))

    }

    pub(in crate::games::bladeball::combat) fn turn_generation(&self) -> Option<u64> {

        (self.turn_generation > 0).then_some(self.turn_generation)

    }

    pub(in crate::games::bladeball::combat) fn return_deadline_ms(&self, now: Instant) -> Option<f32> {

        self.return_deadline_at
            .map(|deadline| {
            deadline
                .checked_duration_since(now)
                .unwrap_or_default()
                .as_secs_f32()
                * 1_000.0
        })

    }

    pub(in crate::games::bladeball::combat) fn last_input_ms(&self, now: Instant) -> Option<f32> {

        self.last_input_at
            .and_then(|last| now.checked_duration_since(last))
            .map(|elapsed| elapsed.as_secs_f32() * 1_000.0)

    }

    pub(in crate::games::bladeball::combat) fn preparry_sent(&self) -> bool {

        self.preparry_sent

    }

    pub(in crate::games::bladeball::combat) fn deadline_advanced(&self) -> bool {

        self.deadline_advanced

    }
}
