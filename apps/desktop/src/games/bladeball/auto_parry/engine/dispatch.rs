pub(crate) struct ParryDispatch {
    pub(crate) request: InputRequest,
    pub(crate) generation: u64,
    pub(crate) ball_generation: u64,
    pub(crate) model: Option<usize>,
    started: Instant,
    ball: Option<usize>,
    baseline: Option<ParrySample>,
    rescue_key: Option<u16>,
    curve_prepared: bool,
    activity: FeatureActivity,
}

impl ParryDispatch {
    pub(crate) fn current(&self, engine: &AutoParryEngine) -> bool {

        self.generation == engine.pass_generation
            && self.model == engine.tracked_player_model
            && self.ball == engine.tracked_ball
            && self.ball_generation == engine.ball_generation

    }
}

impl AutoParryEngine {
    pub fn dispatch_ready(
        &mut self,
        mut telemetry: BallTelemetryDto,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        input: &mut dyn InputSink,
        now: Instant,
    ) -> BallTelemetryDto {

        let Some(dispatch) = self.prepare_dispatch(&mut telemetry, settings, activity, now) else {
            return telemetry;
        };
        let action = input.send_input(dispatch.request);
        self.finish_dispatch(telemetry, dispatch, action, now)

    }

    pub(crate) fn prepare_dispatch(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        settings: &AutoParrySettings,
        activity: FeatureActivity,
        now: Instant,
    ) -> Option<ParryDispatch> {

        let next_turn = self.intent_ready
            && telemetry.would_fire
            && telemetry.pass_generation == self.pass_generation
            && telemetry.active_ball_count > 1
            && telemetry.real_ball
            && telemetry.local_alive
            && telemetry.local_target
            && telemetry.snapshot_consistent
            && self.tracked_ball.zip(self.last_primary_ball).is_some_and(|(current, previous)| {
                current != previous
                    || (self.pass_phase == PassPhase::Armed && self.fired_generation != Some(self.pass_generation))
            });
        let previous_block_pending = telemetry
            .hard_deadline_ms
            .filter(|lead| lead.is_finite() && *lead > 0.0)
            .zip(self.last_dispatch_at)
            .is_none_or(|(lead, last)| {
                now.checked_duration_since(last).is_none_or(|age| {
                    age < Duration::from_secs_f32(lead / 1_000.0).max(primary_hold)
                })
            });
        let early_shared_block = telemetry.active_ball_count > 1
            && telemetry.deadline_remaining_ms.is_some_and(|remaining| remaining.is_finite() && remaining > 0.0)
            && (!next_turn || previous_block_pending);
        self.intent_ready = false;
        let dispatch_at = Instant::now().max(now);
        self.refresh_cooldown_rescue(telemetry, dispatch_at);
        let rescue_retry = activity.external2_mode
            && activity.cooldown_protection
            && telemetry.cooldown_rescue_retry
            && self.cooldown_retry(telemetry, dispatch_at);
        if self.input_ack_state == InputAckState::PendingRescue {

            self.cancel_curve(now);
            telemetry.decision = "cooldown_q_wait".to_string();
            return None;

        }
        // a dark cooldown after our own press does not prove that block failed.
        let deadline_retry = activity.external2_mode
            && activity.input_allowed
            && telemetry.deadline_retry
            && self.deadline_retry(telemetry, dispatch_at);
        if self.fired_generation == Some(self.pass_generation) && !rescue_retry && !deadline_retry {

            self.cancel_curve(now);
            telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
            telemetry.input_retry_count = self.unaccepted_retries;
            telemetry.decision = "duplicate_generation".to_string();
            return None;

        }
        if activity.external2_mode
            && telemetry.block_input_active == Some(true)
            && !telemetry.deadline_forced
            && (early_shared_block || (!telemetry.return_confirmed && !telemetry.predictive_return && !next_turn))
        {

            // shared feedback cannot hold a fresh turn past the previous input's acceptance budget.
            self.cancel_curve(now);
            telemetry.decision = "block_already_active".to_string();
            return None;

        }
        if activity.external2_mode
            && activity.cooldown_protection
            && self.block_cooldown_known
            && self.block_cooldown_active
            && telemetry.cooldown_rescue_available
            && self.cooldown_rescue_generation != Some(self.pass_generation)
            && let Some(rescue_key) = self.cooldown_rescue_key
        {

            self.cancel_curve(now);
            return Some(ParryDispatch {
                request: InputRequest::Parry {
                    press: InputPress::NoHold,
                    mode: InputMode::External2,
                    parry_type: ParryType::Keyboard,
                    key: rescue_key,
                },
                rescue_key: Some(rescue_key),
                generation: self.pass_generation,
                ball_generation: self.ball_generation,
                model: self.tracked_player_model,
                started: dispatch_at,
                ball: self.tracked_ball,
                baseline: self.parry_sample,
                curve_prepared: false,
                activity,
            });

        }
        if !activity.external2_mode
            && activity.cooldown_protection
            && self
                .last_dispatch_at
                .max(self.last_action_at)
                .is_some_and(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed < cooldown_guard)
            })
        {

            self.cancel_curve(now);
            telemetry.decision = "cooldown_hold".to_string();
            return None;

        }
        if !activity.external2_mode
            && self
                .last_dispatch_at
                .max(self.last_action_at)
                .is_some_and(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed < duplicate_guard)
            })
        {

            self.cancel_curve(now);
            telemetry.decision = "duplicate_guard".to_string();
            return None;

        }
        self.last_input_key = Some(settings.game_parry_key);
        let mode = if activity.external2_mode {
            InputMode::External2
        } else {
            InputMode::Normal
        };
        if !activity.auto_curve || self.pending_curve.is_some_and(|curve| curve.generation != self.pass_generation) {
            self.cancel_curve(now);
        }
        let curve_prepared = self.pending_curve.is_some_and(|curve| curve.generation == self.pass_generation);
        let hold = if activity.humanizer
            && telemetry.active_ball_count <= 1
            && !telemetry.deadline_forced
            && telemetry.deadline_remaining_ms.is_some_and(|slack| slack.is_finite() && slack > 40.0)
        {

            let low = settings.humanizer_distance_min.min(settings.humanizer_distance_max) as f32;
            let high = settings.humanizer_distance_min.max(settings.humanizer_distance_max) as f32;
            let spread = high - low;
            let choice = if spread > 0.0 {
                (self.humanizer_distance - low) / spread
            } else {
                0.5
            };
            primary_hold + Duration::from_millis((choice.clamp(0.0, 1.0) * 16.0).round() as u64)

        } else {
            primary_hold
        };
        Some(ParryDispatch {
            request: InputRequest::Parry {
                press: InputPress::Hold(hold),
                mode,
                parry_type: settings.parry_type,
                key: settings.game_parry_key,
            },
            rescue_key: None,
            generation: self.pass_generation,
            ball_generation: self.ball_generation,
            model: self.tracked_player_model,
            started: dispatch_at,
            ball: self.tracked_ball,
            baseline: self.parry_sample,
            curve_prepared,
            activity,
        })

    }

    pub(crate) fn finish_dispatch(
        &mut self,
        mut telemetry: BallTelemetryDto,
        dispatch: ParryDispatch,
        action: Result<InputDispatchReceipt, String>,
        now: Instant,
    ) -> BallTelemetryDto {

        if let Ok(InputDispatchReceipt::Parry(receipt)) = &action
            && receipt.sent > 0
        {
            self.last_dispatch_at = self.last_dispatch_at.max(Some(receipt.completed_at.unwrap_or(now)));
        }
        if !dispatch.current(self) {

            if let Ok(InputDispatchReceipt::Parry(receipt)) = action {
                telemetry.input_receipt = Some(receipt);
            }
            telemetry.decision = "retired_input_completion".into();
            return telemetry;

        }
        let submitted = action
            .as_ref()
            .is_ok_and(|receipt| matches!(receipt, InputDispatchReceipt::Parry(receipt) if receipt.sent > 0));
        let deadline_action_at = match &action {

            Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sent > 0 => {
                Some(receipt.completed_at.unwrap_or(now).max(dispatch.started))
            }
            _ => None,

        };
        if dispatch.rescue_key.is_none()
            && action.as_ref().is_ok_and(|receipt| {
                matches!(receipt, InputDispatchReceipt::Parry(receipt) if receipt.sent > 0 && !receipt.partial)
            })
        {
            self.last_primary_ball = dispatch.ball;
        }
        let ParryDispatch { request, rescue_key, curve_prepared, activity, baseline, .. } = dispatch;
        if let Some(rescue_key) = rescue_key {

            if matches!(action, Ok(InputDispatchReceipt::Cancelled)) {
                return self.cancel_dispatch(telemetry);
            }
            if matches!(action, Ok(InputDispatchReceipt::Busy)) {

                self.defer_intent();
                telemetry.decision = "input_busy".into();
                return telemetry;

            }
            let action = action.and_then(|receipt| match receipt {

                InputDispatchReceipt::Parry(receipt) => Ok(receipt),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),

            });
            if action.as_ref().is_ok_and(|receipt| receipt.sent > 0) {
                self.last_input_key = Some(rescue_key);
            }
            telemetry = self.record_cooldown_rescue_with_sample(telemetry, action, now, baseline);
            if submitted {
                self.replay_parry_sample(&mut telemetry);
            }
            return telemetry;

        }
        if matches!(action, Ok(InputDispatchReceipt::Cancelled)) {

            self.cancel_curve(now);
            return self.cancel_dispatch(telemetry);

        }
        if matches!(action, Ok(InputDispatchReceipt::Busy)) {

            self.defer_intent();
            telemetry.decision = "input_busy".into();
            return telemetry;

        }
        let action = match action {

            Ok(InputDispatchReceipt::Parry(receipt)) => Ok(receipt),
            Ok(_) => Err("input dispatcher returned the wrong receipt".to_string()),
            Err(error) => Err(error),

        };
        if let InputRequest::Parry { key, .. } = request {
            self.last_input_key = Some(key);
        }
        telemetry = self.record_dispatch_with_sample(telemetry, action, now, activity.external2_mode, baseline);
        if submitted {
            self.deadline_action_at = deadline_action_at;
        }
        if self.fired_generation == Some(self.pass_generation)
            && matches!(self.input_ack_state, InputAckState::PendingPrimary)
            && activity.external2_mode
            && activity.cooldown_protection
            && (telemetry.cooldown_rescue_deferred
                || (telemetry.return_confirmed
                    && telemetry.block_input_active == Some(true)
                    && self.block_cooldown_known
                    && self.block_cooldown_active))
        {
            // a confirmed return can precede the end of the previous block animation.
            self.cooldown_wait_generation = Some(self.pass_generation);
        }
        if curve_prepared {

            let submitted = telemetry.input_receipt.is_some_and(|receipt| receipt.sent > 0);
            if let Some((x, y)) = self.finish_curve(submitted, now) {

                telemetry.auto_curve_delta = Some([x, y]);
                telemetry.auto_curve_result = Some("camera_prepared_before_parry".to_string());

            } else {
                telemetry.auto_curve_result = Some("camera_prepare_incomplete".to_string());
            }

        } else if activity.auto_curve {
            telemetry.auto_curve_result = Some("camera_skipped_for_parry".to_string());
        }
        if submitted {
            self.replay_parry_sample(&mut telemetry);
        }
        telemetry

    }
}
use super::*;

mod cooldown;

mod receipt;
