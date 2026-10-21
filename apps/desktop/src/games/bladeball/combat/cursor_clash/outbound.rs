use super::*;

impl CursorClash {
    pub(super) fn physical_closing(&self, ball: &BallTelemetryDto) -> Option<(f32, f32)> {

        let relative = ball.relative_position?;
        let observed = ball.observed_ball_velocity?;
        let player = ball.player_velocity.unwrap_or_default();
        let x = observed.x - player.x;
        let y = observed.y - player.y;
        let z = observed.z - player.z;
        let distance = (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let speed = (x * x + y * y + z * z).sqrt();
        if !distance.is_finite() || distance <= f32::EPSILON || !speed.is_finite() || speed < 5.0 {
            return None;
        }
        let closing = -(relative.x * x + relative.y * y + relative.z * z) / distance;
        closing.is_finite().then_some((closing, speed))

    }

    pub(super) fn physical_outbound(&self, ball: &BallTelemetryDto) -> bool {

        ball.reported_velocity_valid
            && ball.from.as_deref() == ball.local_player.as_deref()
            && self.physical_closing(ball).is_some_and(|(closing, speed)| closing <= -(speed * 0.08).max(12.0))

    }

    pub(super) fn outbound_position(
        &self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        now: Instant,
    ) -> Option<Vec3> {

        let target = self.selected.as_ref()?;
        let window = f32::from(tuning.clash_latch_ms);
        let delayed_target = ball.local_target
            && ball.target.is_some()
            && ball.target == ball.local_player
            && ball.from.as_deref() == Some(target.name.as_str())
            && ball.pass_phase == "outbound_proof"
            && ball.outbound_motion_seen
            && ball.input_ack_state == "input_acknowledged"
            && ball
                .input_receipt
                .is_some_and(|receipt| {
                receipt.sent > 0 && ball.action_sequence == Some(receipt.sequence)
            })
            && self.physical_closing(ball).is_some_and(|(closing, speed)| {
                closing <= -(speed * 0.65).max(40.0)
            });
        if !matches!(self.stage, CursorStage::Opponent | CursorStage::Predicted | CursorStage::Prepared | CursorStage::Clash) || ball.slashes_fury_active
            || ball.ability_takeover_active
            || (!delayed_target
                && (ball.local_target
                    || ball.from.as_deref() != ball.local_player.as_deref()
                    || ball.target.as_deref() != Some(target.name.as_str())
                    || !self.fresh_turn(now, window)))
            || !ball.command_velocity_valid
            || !ball.reported_velocity_valid
            || self.preclick_speed(ball, tuning).is_none()
            || !ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age))
            || !unix_ms().checked_sub(target.sampled_at_ms).is_some_and(|age| age <= 100)
            || !ball.command_speed.is_some_and(|speed| speed.is_finite() && speed >= tuning.clash_minimum_speed)
        {
            return None;
        }
        let position = target.position?;
        let opponent_distance = opponent_distance?;
        if opponent_distance <= 2.0 + ball.ball_radius? {
            return None;
        }
        let observed = crate::games::bladeball::auto_parry::preclick_time_ms(
            ball.position?,
            position,
            ball.observed_ball_velocity?,
            opponent_distance,
        )?;
        let commanded = crate::games::bladeball::auto_parry::preclick_time_ms(
            ball.position?,
            position,
            ball.command_velocity?,
            opponent_distance,
        )?;
        let lead = ball.required_lead_ms.or(ball.send_deadline_ms)?;
        (lead.is_finite() && lead > 0.0 && observed.max(commanded) <= lead.min(window)).then_some(position)

    }

    pub(super) fn prepare_outbound(
        &mut self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        now: Instant,
    ) -> Option<Vec3> {

        let position = self.outbound_position(ball, opponent_distance, tuning, now)?;
        if matches!(self.stage, CursorStage::Opponent | CursorStage::Clash) && !self.preparry_sent {

            self.stage = CursorStage::Predicted;
            self.close_preclick = true;
            self.preclick_position = Some(position);
            self.predicted_at = Some(now);
            self.return_deadline_at = Some(now);

        }
        self.preclick_position.map(|_| position)

    }

    pub(in crate::games::bladeball::combat) fn outbound_preclick_position(
        &self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        now: Instant,
    ) -> Option<Vec3> {

        self.preclick_position?;
        self.outbound_position(ball, opponent_distance, tuning, now)

    }

    pub(super) fn preclick(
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
        let Some(physical_speed) = self.preclick_speed(ball, tuning) else {
            return false;
        };
        if ball.curve_rejected && self.outbound_position(ball, opponent_distance, tuning, now).is_none() {
            return false;
        }
        let Some((distance, opponent)) = ball.distance.zip(opponent_distance).filter(|(d, o)| {
            d.is_finite() && o.is_finite() && *d >= 0.0 && (0.0..=tuning.clash_player_distance).contains(o)
        }) else {
            return false;
        };
        if distance <= tuning.contact_rescue_distance
            && self.close_spam(ball, opponent_distance, tuning, tuning.contact_rescue_distance, now)
        {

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
        let Some(speed) = speed.map(|speed| speed.min(physical_speed)) else {
            return false;
        };
        let window = f32::from(tuning.contact_rescue_window_ms.min(tuning.clash_latch_ms));
        if window <= 0.0 || !self.fresh_turn(now, window) {
            return false;
        }
        let lead = ball
            .send_deadline_ms
            .or(ball.required_lead_ms)
            .filter(|lead| lead.is_finite() && *lead > 0.0)
            .unwrap_or(window);
        let pair_preclick = opponent <= tuning.contact_rescue_distance && self.fresh_turn(now, lead.min(window));
        // only unobserved travel can be removed from a distance measured in the past.
        let unobserved_ms = if pair_preclick && !ball.lag_ball_compensated {
            ball.observation_age_ms
                .filter(|age| age.is_finite() && *age >= 0.0)
                .map(|age| age.min(self.turn_age_ms(now).unwrap_or(0.0)))
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let remaining_ms = ((distance + opponent) / speed * 1_000.0 - unobserved_ms).max(0.0);
        if remaining_ms > lead.min(window) {
            return false;
        }
        self.stage = CursorStage::Predicted;
        self.close_preclick = true;
        self.predicted_at = Some(now);
        self.return_deadline_at = Some(now);
        true

    }

    pub(super) fn preclick_speed(&self, ball: &BallTelemetryDto, tuning: &AutoSpamTuningSettings) -> Option<f32> {

        if !ball.reported_velocity_valid || !ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age)) {
            return None;
        }
        let velocity = ball.observed_ball_velocity?;
        let speed = (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
        let command = ball
            .command_speed
            .filter(|_| ball.command_velocity_valid)
            .or(ball.speed.filter(|_| ball.reported_velocity_valid))?;
        let minimum = tuning.clash_minimum_speed.max(5.0);
        (speed.is_finite() && command.is_finite() && speed >= minimum && command >= minimum)
            .then_some(speed.min(command))

    }
}
