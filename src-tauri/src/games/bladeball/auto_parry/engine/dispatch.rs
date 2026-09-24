impl AutoParryEngine {
    pub fn dispatch_ready(
        &mut self,
        mut telemetry: BallTelemetryDto,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        input: &mut dyn InputSink,
        now: Instant,
    ) -> BallTelemetryDto {
        self.intent_ready = false;
        if self.input_ack_state == InputAckState::PendingRescue {
            telemetry.decision = "cooldown_q_wait".to_string();
            return telemetry;
        }
        let rapid_return_rescue = (telemetry.predictive_return || telemetry.return_confirmed)
            && self.cooldown_rescue_allowed
            && self.last_action_at.is_some_and(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed < __OUTBOUND_OVERLAP_WINDOW)
            });
        if activity.external2_mode
            && activity.cooldown_protection
            && (self.block_cooldown_active || rapid_return_rescue)
        {
            if !self.cooldown_rescue_allowed {
                telemetry.decision = "cooldown_wait".to_string();
                telemetry.cooldown_rescue_available = false;
                return telemetry;
            }
            let Some(rescue_key) = self.cooldown_rescue_key else {
                telemetry.decision = "cooldown_wait".to_string();
                telemetry.cooldown_rescue_available = false;
                return telemetry;
            };
            if self.cooldown_rescue_generation == Some(self.pass_generation) {
                telemetry.decision = "cooldown_q_wait".to_string();
                telemetry.cooldown_rescue_sent = true;
                return telemetry;
            }
            self.last_input_key = Some(rescue_key);
            let action = input.send_input(InputRequest::Parry {
                press: InputPress::NoHold,
                mode: InputMode::External2,
                parry_type: ParryType::Keyboard,
                key: rescue_key,
            });
            if matches!(action, Ok(InputDispatchReceipt::Cancelled)) {
                return self.cancel_dispatch(telemetry);
            }
            let action = action.and_then(|receipt| match receipt {
                InputDispatchReceipt::Parry(receipt) => Ok(receipt),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),
            });
            return self.record_cooldown_rescue(telemetry, action, now);
        }
        if self.fired_generation == Some(self.pass_generation) {
            telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
            telemetry.input_retry_count = self.unaccepted_retries;
            telemetry.decision = "duplicate_generation".to_string();
            return telemetry;
        }
        if !activity.external2_mode
            && activity.cooldown_protection
            && self.last_action_at.is_some_and(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed < __COOLDOWN_GUARD)
            })
        {
            telemetry.decision = "cooldown_hold".to_string();
            return telemetry;
        }
        if !activity.external2_mode
            && self.last_action_at.is_some_and(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed < __DUPLICATE_GUARD)
            })
        {
            telemetry.decision = "duplicate_guard".to_string();
            return telemetry;
        }
        if activity.auto_curve {
            let (x, y) = self.curve_delta(settings);
            if x != 0 || y != 0 {
                match input.send_input(InputRequest::MoveMouse { x, y }) {
                    Ok(InputDispatchReceipt::Cancelled) => return self.cancel_dispatch(telemetry),
                    Err(error) => return self.fail_generation(telemetry, error),
                    _ => {}
                }
                self.pending_restore = Some(PendingRestore {
                    at: now + __RESTORE_DELAY,
                    x: -x,
                    y: -y,
                });
            }
        }
        self.last_input_key = Some(settings.game_parry_key);
        let action = input.send_input(InputRequest::Parry {
            press: InputPress::NoHold,
            mode: if activity.external2_mode {
                InputMode::External2
            } else {
                InputMode::Normal
            },
            parry_type: settings.parry_type,
            key: settings.game_parry_key,
        });
        if matches!(action, Ok(InputDispatchReceipt::Cancelled)) {
            return self.cancel_dispatch(telemetry);
        }
        let action = action.and_then(|receipt| match receipt {
            InputDispatchReceipt::Parry(receipt) => Ok(receipt),
            _ => Err("input dispatcher returned the wrong receipt".to_string()),
        });
        self.record_dispatch(telemetry, action, now, activity.external2_mode)
    }

    pub(crate) fn record_dispatch(
        &mut self,
        mut telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
        external2_mode: bool,
    ) -> BallTelemetryDto {
        match action {
            Ok(receipt) => {
                self.last_input_receipt = Some(receipt);
                telemetry.input_receipt = Some(receipt);
                telemetry.input_key = self.last_input_key;
                let receipt_window_ms = receipt
                    .completed_at_ms
                    .saturating_sub(receipt.started_at_ms)
                    as f32;
                self.latency
                    .observe_input(receipt.dispatch_ms.max(receipt_window_ms));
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
                self.predictive_generation =
                    telemetry.predictive_return.then_some(self.pass_generation);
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
                self.last_input_result = Some(result);
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.action_sequence = self.last_action_sequence;
                telemetry.pass_phase = self.pass_phase.as_str().to_string();
                telemetry.block_cooldown_known = self.block_cooldown_known;
                telemetry.block_cooldown_active = self.block_cooldown_active;
                telemetry.cooldown_rescue_sent =
                    self.cooldown_rescue_generation == Some(self.pass_generation);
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

    pub(crate) fn record_cooldown_rescue(
        &mut self,
        mut telemetry: BallTelemetryDto,
        action: Result<InputReceipt, String>,
        now: Instant,
    ) -> BallTelemetryDto {
        match action {
            Ok(receipt) => {
                telemetry = self.record_dispatch(telemetry, Ok(receipt), now, true);
                let result = format!(
                    "cooldown q sent {}/{}{}",
                    receipt.sent,
                    receipt.requested,
                    if receipt.partial { " partial" } else { "" }
                );
                if receipt.sent == 0 {
                    self.last_input_result = Some(result);
                    telemetry.last_input_result = self.last_input_result.clone();
                    telemetry.decision = "cooldown_q_busy".to_string();
                    return telemetry;
                }
                self.cooldown_rescue_generation = Some(self.pass_generation);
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
use super::*;
