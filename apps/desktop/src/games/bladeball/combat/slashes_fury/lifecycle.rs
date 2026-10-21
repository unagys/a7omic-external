use super::*;

impl SlashesFurySpam {
    pub(super) fn ball_changed(&self, ball: &BallTelemetryDto) -> bool {

        self.ball_id.as_deref().is_some_and(|current| ball.ball_id.as_deref() != Some(current))

    }

    pub(super) fn expired(&self, now: Instant) -> bool {

        let Some(started_at) = self.phase_started_at else {
            return false;
        };
        let limit = match self.phase {

            SlashesFuryPhase::Idle => return false,
            SlashesFuryPhase::Armed => slashes_fury_arm_limit,
            SlashesFuryPhase::Charging => slashes_fury_charge_limit,
            SlashesFuryPhase::Handoff if self.handoff_returned => slashes_fury_handoff_limit,
            // elapsed time is not evidence that the released ball came back.
            SlashesFuryPhase::Handoff => return false,

        };
        now.saturating_duration_since(started_at) > limit

    }

    pub(super) fn finish(&mut self, ball: &BallTelemetryDto, now: Instant, departed: bool) {

        self.phase = SlashesFuryPhase::Handoff;
        self.phase_started_at = Some(now);
        self.trigger_grace_until = None;
        self.handoff_departed = departed || slashes_fury_departed(ball);
        self.handoff_returned = false;
        self.handoff_min_distance = ball.snapshot_consistent.then(|| finite_distance(ball)).flatten();
        self.start_burst_remaining = 0;

    }

    pub(super) fn observe_handoff(&mut self, ball: &BallTelemetryDto) {

        let contact_return = self.handoff_departed
            && self.counter == Some(slashes_fury_terminal_count)
            && ball.slashes_fury_counter == Some(slashes_fury_terminal_count)
            && ball.snapshot_consistent
            && ball.local_target
            && ball.return_confirmed
            && ball.pass_phase == "armed"
            && ball.current_contact
            && ball
                .from
                .as_deref()
                .zip(ball.local_player.as_deref())
                .is_some_and(|(from, local)| !from.is_empty() && from != local)
            && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
            && ball
                .conservative_tti_ms
                .zip(ball.required_lead_ms)
                .is_some_and(|(tti, lead)| {
                    tti.is_finite() && lead.is_finite() && tti >= 0.0 && tti <= lead
                });
        // the parry engine already validated this return; do not lose its one-frame evidence.
        if contact_return || (ball.dribble_rearmed && ball.local_target && ball.pass_phase == "armed") {

            self.handoff_departed = true;
            self.handoff_returned = true;
            return;

        }
        let was_departed = self.handoff_departed;
        self.handoff_departed |= slashes_fury_departed(ball)
            || self.handoff_min_distance.is_some_and(|minimum| {
                finite_distance(ball).is_some_and(|distance| distance > minimum + 0.75) && slashes_fury_outward(ball)
            });
        if ball.snapshot_consistent
            && let Some(distance) = finite_distance(ball)
        {
            self.handoff_min_distance =
                Some(self.handoff_min_distance.map_or(distance, |minimum| minimum.min(distance)));
        }
        if was_departed && slashes_fury_returned(ball) {
            self.handoff_returned = true;
        }

    }

    pub(super) fn start_armed(&mut self, ball: &BallTelemetryDto, now: Instant, triggered: bool) {

        self.pending_counter = None;
        self.input_counter = None;
        self.input_at = None;
        self.tail_input_at = None;
        self.phase = SlashesFuryPhase::Armed;
        self.ball_id = ball.ball_id.clone();
        self.phase_started_at = Some(now);
        self.catch_samples = 0;
        self.counter = ball.slashes_fury_counter;
        self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
        self.trigger_grace_until = triggered.then_some(now + slashes_fury_trigger_grace);
        self.captured = false;
        self.armed_confirmed = slashes_fury_confirmed(ball);

    }

    pub(super) fn start_charging(&mut self, ball: &BallTelemetryDto, now: Instant) {

        self.pending_counter = None;
        self.input_counter = None;
        self.input_at = None;
        self.tail_input_at = None;
        self.phase = SlashesFuryPhase::Charging;
        self.ball_id = ball.ball_id.clone();
        self.phase_started_at = Some(now);
        self.catch_samples = 0;
        self.counter = ball.slashes_fury_counter;
        self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
        self.trigger_grace_until = None;
        self.captured = slashes_fury_counter_active(ball) || slashes_fury_caught(ball);
        self.start_burst_remaining = slashes_fury_start_burst;

    }

    pub(super) fn observe_counter(&mut self, counter: Option<u8>, now: Instant) {

        let Some(counter) = counter else {
            return;
        };
        // animation progress cannot acknowledge a new tail click.
        if self.counter.is_none_or(|previous| counter >= previous) {

            self.counter = Some(counter);
            self.counter_observed_at = Some(now);

        }

    }
}
