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
        if activity.external2_mode && activity.cooldown_protection && self.block_cooldown_active {
            if self.cooldown_rescue_generation == Some(self.pass_generation) {
                telemetry.decision = "cooldown_q_wait".to_string();
                telemetry.cooldown_rescue_sent = true;
                return telemetry;
            }
            if !self.cooldown_rescue_allowed {
                telemetry.decision = "cooldown_no_deflect_ability".to_string();
                telemetry.last_input_result =
                    Some("cooldown: active ability cannot deflect".to_string());
                return telemetry;
            }
            let action = input
                .send_input(InputRequest::Parry {
                    mode: InputMode::External2,
                    parry_type: ParryType::Keyboard,
                    key: __EXTERNAL2_ABILITY_KEY,
                })
                .and_then(|receipt| match receipt {
                    InputDispatchReceipt::Parry(receipt) => Ok(receipt),
                    _ => Err("input dispatcher returned the wrong receipt".to_string()),
                });
            return self.record_cooldown_rescue(telemetry, action);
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
                if let Err(error) = input.send_input(InputRequest::MoveMouse { x, y }) {
                    return self.fail_generation(telemetry, error);
                }
                self.pending_restore = Some(PendingRestore {
                    at: now + __RESTORE_DELAY,
                    x: -x,
                    y: -y,
                });
            }
        }
        let action = input
            .send_input(InputRequest::Parry {
                mode: if activity.external2_mode {
                    InputMode::External2
                } else {
                    InputMode::Normal
                },
                parry_type: settings.parry_type,
                key: settings.game_parry_key,
            })
            .and_then(|receipt| match receipt {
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
                self.suppressed_generation = None;
                self.pass_phase = PassPhase::Committed;
                self.last_action_at = Some(now);
                self.committed_distance = telemetry.distance;
                self.last_action_sequence = Some(receipt.sequence);
                self.last_input_result = Some(result);
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.action_sequence = self.last_action_sequence;
                telemetry.pass_phase = self.pass_phase.as_str().to_string();
                telemetry.block_cooldown_known = self.block_cooldown_known;
                telemetry.block_cooldown_active = self.block_cooldown_active;
                telemetry.cooldown_rescue_sent =
                    self.cooldown_rescue_generation == Some(self.pass_generation);
                if external2_mode {
                    self.input_ack_state = if self.unaccepted_retries > 0 {
                        InputAckState::PendingRetry
                    } else {
                        InputAckState::PendingPrimary
                    };
                    self.ack_cooldown_seen_inactive =
                        self.block_cooldown_known && !self.block_cooldown_active;
                    telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
                    telemetry.input_retry_count = self.unaccepted_retries;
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
    ) -> BallTelemetryDto {
        match action {
            Ok(receipt) => {
                let receipt_window_ms = receipt
                    .completed_at_ms
                    .saturating_sub(receipt.started_at_ms)
                    as f32;
                self.latency
                    .observe_input(receipt.dispatch_ms.max(receipt_window_ms));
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
                self.last_action_sequence = Some(receipt.sequence);
                self.last_input_result = Some(result);
                telemetry.last_input_result = self.last_input_result.clone();
                telemetry.action_sequence = self.last_action_sequence;
                telemetry.block_cooldown_known = self.block_cooldown_known;
                telemetry.block_cooldown_active = self.block_cooldown_active;
                telemetry.cooldown_rescue_sent = true;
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
