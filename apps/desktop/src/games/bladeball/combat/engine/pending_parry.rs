use super::*;
use action_ledger::PrimaryReservation;

struct ParryContext {
    generation: u64,
    ball_generation: u64,
    model: Option<usize>,
    ball: Option<usize>,
    ball_id: Option<String>,
    revision: Option<u64>,
    policy_epoch: u64,
    session_epoch: u64,
    ball_lifecycle: u64,
    character_epoch: u64,
    source_window: Duration,
    clash_seed: bool,
}

impl ParryContext {
    fn current(&self, engine: &CombatEngine) -> bool {

        self.generation == engine.auto_parry.pass_generation
            && self.ball_generation == engine.auto_parry.ball_generation
            && self.model == engine.auto_parry.tracked_player_model
            && self.ball == engine.auto_parry.tracked_ball
            && self.revision == engine.input.revision
            && self.policy_epoch == engine.action_ledger.status().4
            && self.session_epoch == engine.state.rally_session_epoch
            && self.ball_lifecycle == engine.state.rally_ball_lifecycle
            && self.character_epoch == engine.state.rally_character_epoch

    }
}

pub(in crate::games::bladeball::combat) struct PendingParry {
    context: ParryContext,
    reservation: Option<PrimaryReservation>,
    dispatch: Option<ParryDispatch>,
    telemetry: Option<BallTelemetryDto>,
    ticket: Option<InputTicket>,
    completed_at: Option<Instant>,
    active: bool,
    pub(in crate::games::bladeball::combat) revoked: bool,
}

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn pending_input(&self) -> bool {

        self.pending_single.is_some()
            || self.pending_parry.is_some()
            || self.pending_preparry.is_some()
            || self.pending_camera.is_some()

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn start_parry(
        &mut self,
        mut ball: BallTelemetryDto,
        reservation: PrimaryReservation,
        settings: &AppSettings,
        activity: FeatureActivity,
        source_window: Duration,
        closest_player_distance: Option<f32>,
        now: Instant,
    ) -> BallTelemetryDto {

        debug_assert!(!self.pending_input());
        self.input.sync_config(settings.auto_parry.parry_type, settings.auto_parry.game_parry_key);
        let previous = ball.input_receipt.map(|receipt| receipt.sequence);
        let Some(dispatch) = self.auto_parry.prepare_dispatch(&mut ball, &settings.auto_parry, activity, now) else {

            self.action_ledger.finish_auto_parry(reservation, &ball, previous);
            return ball;

        };
        match self.input.submit_guarded(dispatch.request, None) {

            Ok(InputSubmission::Pending(ticket)) => {

                let context = ParryContext {
                    generation: dispatch.generation,
                    ball_generation: dispatch.ball_generation,
                    model: dispatch.model,
                    ball: self.auto_parry.tracked_ball,
                    ball_id: ball.ball_id.clone(),
                    revision: self.input.revision,
                    policy_epoch: self.action_ledger.status().4,
                    session_epoch: self.state.rally_session_epoch,
                    ball_lifecycle: self.state.rally_ball_lifecycle,
                    character_epoch: self.state.rally_character_epoch,
                    source_window,
                    clash_seed: clash_rescue_seed_with_tuning(
                        &ball,
                        closest_player_distance,
                        &settings.auto_spam.tuning,
                    ),
                };
                let seed = BallTelemetryDto {
                    pass_generation: ball.pass_generation,
                    distance: ball.distance,
                    predictive_return: ball.predictive_return,
                    cooldown_rescue_deferred: ball.cooldown_rescue_deferred,
                    return_confirmed: ball.return_confirmed,
                    block_input_active: ball.block_input_active,
                    input_receipt: ball.input_receipt,
                    deadline_forced: ball.deadline_forced,
                    deadline_retry: ball.deadline_retry,
                    hard_deadline_ms: ball.hard_deadline_ms,
                    deadline_remaining_ms: ball.deadline_remaining_ms,
                    ..Default::default()
                };
                self.pending_parry = Some(PendingParry {
                    context,
                    reservation: Some(reservation),
                    dispatch: Some(dispatch),
                    telemetry: Some(seed),
                    ticket: Some(ticket),
                    completed_at: None,
                    active: false,
                    revoked: false,
                });
                ball.decision = "auto_parry_input_pending".into();

            }
            immediate => {

                let result = match immediate {

                    Ok(InputSubmission::Ready(receipt)) => Ok(receipt),
                    Err(error) => Err(error),
                    Ok(InputSubmission::Pending(_)) => unreachable!(),

                };
                ball = self.auto_parry.finish_dispatch(ball, dispatch, result, now);
                self.action_ledger.finish_auto_parry(reservation, &ball, previous);
                self.state.last_input_result = ball.last_input_result.clone();
                let seed = clash_rescue_seed_with_tuning(&ball, closest_player_distance, &settings.auto_spam.tuning);
                self.record_parry_action(&ball, source_window, seed, now);

            }

        }
        ball

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn poll_parry_receipt(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        activity: CombatActivity,
        input_allowed: bool,
        now: Instant,
    ) -> u64 {

        let Some(mut pending) = self.pending_parry.take() else {
            return 0;
        };
        let started = Instant::now();
        let permitted = activity.auto_parry
            && input_allowed
            && pending.context.current(self)
            && self.input.guard.as_ref().is_none_or(|guard| guard());
        let Some(ticket) = &mut pending.ticket else {

            self.pending_parry = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        if !permitted {

            pending.revoked = true;
            ticket.cancel();

        }
        let Some(completion) = ticket.poll() else {

            self.pending_parry = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        let live = permitted
            && pending.context.model.is_some_and(|model| {
                self.auto_parry
                    .live_snapshot(process, workspace, local_player, model)
                    .is_some_and(|(ball, _)| Some(ball.address) == pending.context.ball && ball.snapshot_consistent)
            });
        self.complete_parry(pending, completion, live, now);
        started.elapsed().as_micros() as u64

    }

    fn complete_parry(&mut self, mut pending: PendingParry, completion: InputCompletion, live: bool, now: Instant) {

        let active = live && !pending.revoked && !completion.revoked && pending.context.current(self);
        let outcome = self.ticket_result(None, completion.result.clone(), completion.attempted);
        if let Some(reservation) = pending.reservation.take() {
            self.action_ledger.finish_pending(reservation, Some(&outcome), completion.attempted);
        }
        let unknown = completion.attempted
            && matches!(outcome, SingleDispatchOutcome::Cancelled | SingleDispatchOutcome::Rejected(_));
        if let Err(error) = &completion.result {

            self.input.now = self.input.now.max(completion.completed_at);
            self.input.fail(error.clone());

        }
        let mut seed = pending.telemetry.take().expect("pending parry lost its receipt seed");
        let dispatch = pending.dispatch.take().expect("pending parry lost its prepared dispatch");
        if active && !unknown {
            seed = self.auto_parry.finish_dispatch(seed, dispatch, completion.result, completion.completed_at);
        } else {

            seed.decision = if unknown {
                "input_submission_unknown"
            } else {
                "retired_input_completion"
            }
            .into();
            seed.last_input_result = self.state.last_input_result.clone();
            if pending.context.current(self) {

                self.auto_parry.cancel_pending();
                self.auto_parry.cancel_curve(now);

            }

        }
        pending.active = active && !unknown && matches!(outcome, SingleDispatchOutcome::Submitted(_));
        pending.telemetry = Some(seed);
        pending.ticket = None;
        pending.completed_at = Some(completion.completed_at);
        self.pending_parry = Some(pending);

    }

    pub(in crate::games::bladeball::combat) fn observe_pending_parry(
        &mut self,
        ball: &mut BallTelemetryDto,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        input_allowed: bool,
    ) -> u64 {

        let Some(mut pending) = self.pending_parry.take() else {
            return 0;
        };
        let started = Instant::now();
        let current = pending.context.current(self)
            && ball.ball_id == pending.context.ball_id
            && ball.pass_generation == pending.context.generation
            && ball.local_alive
            && input_allowed
            && activity.auto_parry
            && self.input.guard.as_ref().is_none_or(|guard| guard());
        if let Some(completed_at) = pending.completed_at {

            if current {

                let receipt = pending.telemetry.take().expect("completed parry lost its receipt state");
                ball.decision = receipt.decision;
                ball.last_input_result = receipt.last_input_result;
                if pending.active && receipt.input_receipt.is_some_and(|receipt| receipt.sent > 0) {

                    ball.input_receipt = receipt.input_receipt;
                    ball.action_sequence = receipt.action_sequence;
                    ball.input_key = receipt.input_key;
                    ball.auto_curve_delta = receipt.auto_curve_delta;
                    ball.auto_curve_result = receipt.auto_curve_result;
                    self.state.last_input_result = ball.last_input_result.clone();
                    self.record_parry_action(
                        ball,
                        pending.context.source_window,
                        pending.context.clash_seed,
                        completed_at,
                    );

                }

            }
            return started.elapsed().as_micros() as u64;

        }
        let valid = current
            && ball.snapshot_consistent
            && auto_parry_target_guard(ball).is_none()
            && auto_parry_guard(ball, guards.auto_parry).is_none()
            && !(slashes_fury_enabled(settings, activity) && ball.slashes_fury_active);
        if !valid {

            pending.revoked = true;
            if let Some(ticket) = &mut pending.ticket {
                ticket.cancel();
            }

        }
        ball.decision = if pending.revoked {
            "input_cancellation_pending"
        } else {
            "auto_parry_input_pending"
        }
        .into();
        self.pending_parry = Some(pending);
        started.elapsed().as_micros() as u64

    }

    pub(in crate::games::bladeball::combat) fn retire_pending_input(&mut self) {

        self.phantom_camera = None;
        self.retire_pending_camera();
        self.retire_pending_actions();

    }

    pub(in crate::games::bladeball::combat) fn retire_pending_actions(&mut self) {

        self.retire_pending_single();
        self.retire_pending_preparry();
        let Some(mut pending) = self.pending_parry.take() else {
            return;
        };
        if let Some(ticket) = &mut pending.ticket {
            ticket.cancel();
        }
        if let Some(reservation) = pending.reservation {
            if let Some(completion) = pending.ticket.as_mut().and_then(InputTicket::poll) {

                let outcome = self.ticket_result(None, completion.result, completion.attempted);
                self.action_ledger.finish_pending(reservation, Some(&outcome), completion.attempted);

            } else {

                self.action_ledger.finish_pending(reservation, None, true);
                self.state.last_input_result = Some("admitted input outcome unknown".into());

            }
        }

    }

    fn record_parry_action(&mut self, ball: &BallTelemetryDto, source_window: Duration, seed: bool, at: Instant) {

        if matches!(ball.decision.as_str(), "fired" | "input_unconfirmed" | "input_retry_fired") {

            self.kill_pre_parry.consume("normal_parry_won");
            self.record_recent_parries(at, 1, source_window);
            self.clash_rescue = ClashRescue {
                generation: Some(ball.pass_generation),
                action_at: Some(at),
                seeded: seed,
                completed_generation: None,
            };
            self.state.last_action_source = Some(CombatOwner::AutoParry);

        }

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/combat/tests/pending_parry.rs"]
mod tests;
