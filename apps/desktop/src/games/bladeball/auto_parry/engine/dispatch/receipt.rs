use super::*;

impl AutoParryEngine {
    pub(crate) fn record_dispatch(
        &mut self,
        telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
        external2_mode: bool,
    ) -> BallTelemetryDto {

        self.record_dispatch_with_sample(telemetry, action, now, external2_mode, self.parry_sample)

    }

    pub(super) fn record_dispatch_with_sample(
        &mut self,
        mut telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
        external2_mode: bool,
        baseline: Option<ParrySample>,
    ) -> BallTelemetryDto {

        match action {

            Ok(receipt) => {

                if receipt.sent > 0 || !telemetry.deadline_retry {
                    self.last_input_receipt = Some(receipt);
                }
                telemetry.input_receipt = Some(receipt);
                telemetry.input_key = self.last_input_key;
                let receipt_window_ms = receipt.completed_at_ms.saturating_sub(receipt.started_at_ms) as f32;
                self.latency.observe_input(receipt.dispatch_ms.max(receipt_window_ms));
                let result = format!(
                    "sent {}/{}{}",
                    receipt.sent,
                    receipt.requested,
                    if receipt.partial { " partial" } else { "" }
                );
                if receipt.sent == 0 {

                    self.last_input_result = Some(result);
                    telemetry.last_input_result = self.last_input_result.clone();
                    telemetry.decision = "input_busy".to_string();
                    return telemetry;

                }
                self.fired_generation = Some(self.pass_generation);
                if telemetry.deadline_forced && telemetry.deadline_retry {

                    self.deadline_generation = Some(self.pass_generation);
                    self.unaccepted_retries = self.unaccepted_retries.saturating_add(1);

                }
                telemetry.predictive_return |= self.outbound_overlap_generation == Some(self.pass_generation)
                    && self.outbound_overlap_until.is_none();
                self.predictive_generation = telemetry.predictive_return.then_some(self.pass_generation);
                self.suppressed_generation = None;
                self.pass_phase = PassPhase::Committed;
                self.last_action_at = Some(receipt.completed_at.unwrap_or(now));
                self.committed_distance = telemetry.distance;
                self.pass_min_distance = telemetry.distance;
                self.outbound_peak_distance = None;
                self.outbound_velocity = None;
                self.departure_proven = false;
                self.outbound_motion_seen = false;
                self.origin_turn_seen = false;
                self.target_departed = false;
                self.departure_ready = self
                    .motion
                    .estimate(now)
                    .is_none_or(|motion| motion.latest.closing >= -self.tuning.pass_radial_minimum);
                self.last_action_sequence = Some(receipt.sequence);
                self.parry_baseline = baseline.filter(|sample| {
                    self.tracked_player_model == Some(sample.model)
                        && receipt
                            .completed_at
                            .unwrap_or(now)
                            .checked_duration_since(sample.observed)
                            .is_some_and(|age| age <= Duration::from_millis(50))
                });
                self.parry_accepted_sequence = None;
                self.last_input_result = Some(result);
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.action_sequence = self.last_action_sequence;
                telemetry.pass_phase = self.pass_phase.as_str().to_string();
                telemetry.block_cooldown_known = self.block_cooldown_known;
                telemetry.block_cooldown_active = self.block_cooldown_active;
                telemetry.cooldown_rescue_sent = self.cooldown_rescue_generation == Some(self.pass_generation);
                self.input_ack_state = if self.unaccepted_retries > 0 {
                    InputAckState::PendingRetry
                } else {
                    InputAckState::PendingPrimary
                };
                self.input_ack_reason = "awaiting_physical_evidence";
                self.input_ack_latency_ms = None;
                telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
                telemetry.input_ack_reason = self.input_ack_reason.to_string();
                telemetry.input_ack_latency_ms = None;
                telemetry.input_retry_count = self.unaccepted_retries;
                if external2_mode {
                    telemetry.decision = self.input_ack_state.as_str().to_string();
                } else {
                    telemetry.decision = "fired".to_string();
                }

            }
            Err(error) => return self.fail_generation(telemetry, error),

        }
        telemetry

    }

    pub(super) fn replay_parry_sample(&mut self, telemetry: &mut BallTelemetryDto) {

        if let Some(sample) = self.parry_sample {
            self.observe_parry_input(sample);
        }
        telemetry.input_ack_state = self.input_ack_state.as_str().into();
        telemetry.input_ack_reason = self.input_ack_reason.into();
        telemetry.input_ack_latency_ms = self.input_ack_latency_ms;

    }
}
