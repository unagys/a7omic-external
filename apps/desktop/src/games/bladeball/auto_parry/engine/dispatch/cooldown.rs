use super::*;

impl AutoParryEngine {
    pub(crate) fn refresh_cooldown_rescue(&self, ball: &mut BallTelemetryDto, now: Instant) {

        let sample = self.parry_input_sample(now);
        ball.block_input_active = sample.and_then(|sample| sample.parrying);
        ball.block_input_age_ms = sample.map(|sample| {
            now.duration_since(sample.started).as_secs_f32() * 1_000.0
        });
        ball.block_cooldown_remaining_ms = self.cooldown.block_remaining_ms(now);
        ball.block_cooldown_progress_age_ms = self.cooldown.block_progress_age_ms(now);
        let frame_ms = ball
            .game_fps
            .filter(|fps| fps.is_finite() && *fps > 0.0)
            .map(|fps| 1_000.0 / fps)
            .unwrap_or(1_000.0 / 60.0);
        let ready_before_contact = ball
            .block_cooldown_remaining_ms
            .zip(ball.conservative_tti_ms.or(ball.time_to_impact_ms))
            .zip(ball.required_lead_ms)
            .is_some_and(|((remaining, tti), lead)| {
                tti.is_finite() && lead.is_finite() && lead >= 0.0 && remaining + lead + frame_ms < tti
            });
        // read-time permission expires if dispatch outlives the cooldown motion evidence.
        let available = self.cooldown_rescue_allowed
            && ball.block_cooldown_progress_age_ms.is_some()
            && ball.block_input_active == Some(false);
        ball.cooldown_rescue_deferred =
            available && self.block_cooldown_active && self.block_cooldown_known && ready_before_contact;
        ball.cooldown_rescue_available = available && !ball.cooldown_rescue_deferred;

    }

    pub(crate) fn cooldown_retry(&self, ball: &BallTelemetryDto, now: Instant) -> bool {

        self.cooldown_wait_generation == Some(self.pass_generation)
            && self.fired_generation == Some(self.pass_generation)
            && ball.pass_generation == self.pass_generation
            && self.input_ack_state == InputAckState::PendingPrimary
            && self.cooldown_rescue_generation != Some(self.pass_generation)
            && self.cooldown_rescue_key.is_some()
            && self.block_cooldown_known
            && self.block_cooldown_active
            && ball.cooldown_rescue_available
            && self.last_action_sequence.is_some_and(|sequence| {
                self.parry_accepted_sequence != Some(sequence)
                    && self.last_input_receipt.is_some_and(|receipt| {
                        receipt.sequence == sequence && receipt.sent > 0
                    })
            })
            && self.parry_input_sample(now).is_some_and(|sample| {
                sample.parrying == Some(false) && self.last_action_at.is_some_and(|action| sample.started > action)
            })
            && ball
                .ball_id
                .as_deref()
                .and_then(|id| usize::from_str_radix(id, 16).ok())
                .is_some_and(|id| self.tracked_ball == Some(id))
            && ball.real_ball
            && ball.local_alive
            && ball.local_target
            && ball.snapshot_consistent
            && !ball.predictive_return
            && !ball.ability_takeover_active
            && !ball.slashes_fury_active
            && !ball.slashes_fury_triggered
            && (!ball.curve_rejected || ball.curve_override)
            && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
            && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
            && ball.conservative_tti_ms.or(ball.time_to_impact_ms).is_some_and(|tti| tti.is_finite() && tti >= 0.0)

    }

    pub(crate) fn record_cooldown_rescue(
        &mut self,
        telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
    ) -> BallTelemetryDto {

        self.record_cooldown_rescue_with_sample(telemetry, action, now, self.parry_sample)

    }

    pub(super) fn record_cooldown_rescue_with_sample(
        &mut self,
        mut telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
        baseline: Option<ParrySample>,
    ) -> BallTelemetryDto {

        match action {

            Ok(receipt) => {

                let result = format!(
                    "cooldown q sent {}/{}{}",
                    receipt.sent,
                    receipt.requested,
                    if receipt.partial { " partial" } else { "" }
                );
                if receipt.sent == 0 {

                    // an unsent rescue must not erase the primary used by ongoing spam.
                    telemetry.input_receipt = Some(receipt);
                    self.last_input_result = Some(result);
                    telemetry.last_input_result = self.last_input_result.clone();
                    telemetry.decision = "cooldown_q_busy".to_string();
                    return telemetry;

                }
                telemetry = self.record_dispatch_with_sample(telemetry, Ok(receipt), now, true, baseline);
                self.cooldown_rescue_generation = Some(self.pass_generation);
                self.cooldown_wait_generation = None;
                if self.cooldown.ability_name.as_deref().is_some_and(slashes_fury_ability) {
                    self.cache.clear_slashes_fury_counter();
                }
                self.input_ack_state = InputAckState::PendingRescue;
                self.input_ack_reason = "awaiting_physical_evidence";
                self.input_ack_latency_ms = None;
                self.last_action_sequence = Some(receipt.sequence);
                self.last_input_result = Some(result);
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.action_sequence = self.last_action_sequence;
                telemetry.block_cooldown_known = self.block_cooldown_known;
                telemetry.block_cooldown_active = self.block_cooldown_active;
                telemetry.cooldown_rescue_sent = true;
                telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
                telemetry.input_ack_reason = self.input_ack_reason.to_string();
                telemetry.input_ack_latency_ms = None;
                telemetry.decision = "cooldown_q_sent".to_string();

            }
            Err(error) => {

                self.last_input_result = Some(format!("cooldown q failed: {error}"));
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.decision = "cooldown_q_failed".to_string();

            }

        }
        telemetry

    }
}
