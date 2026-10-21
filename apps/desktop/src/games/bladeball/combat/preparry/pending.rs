use super::*;

pub(in crate::games::bladeball::combat) struct PendingPreparry {
    context: Option<PreparryContext>,
    reservation: Option<PrimaryReservation>,
    ball_id: String,
    ball: Option<usize>,
    model: usize,
    scene: (u64, u64, u64),
    revision: Option<u64>,
    policy_epoch: u64,
    key: u16,
    deadline: Instant,
    ticket: Option<InputTicket>,
    outcome: Option<SingleDispatchOutcome>,
    active: bool,
    revoked: bool,
}

impl PendingPreparry {
    fn current(&self, engine: &CombatEngine) -> bool {

        engine.auto_parry.tracked_player_model == Some(self.model)
            && self.ball.is_some_and(|ball| engine.auto_parry.tracked_ball == Some(ball))
            && self.scene
                == (
                    engine.state.rally_session_epoch,
                    engine.state.rally_ball_lifecycle,
                    engine.state.rally_character_epoch,
                )
            && self.revision == engine.input.revision
            && self.policy_epoch == engine.action_ledger.status().4

    }
}

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn start_preparry(
        &mut self,
        ball: &mut BallTelemetryDto,
        context: PreparryContext,
        reservation: PrimaryReservation,
        settings: &AppSettings,
        external2: bool,
    ) {

        debug_assert!(!self.pending_input());
        let key = settings.auto_parry.game_parry_key;
        let deadline = context.deadline;
        self.input.sync_config(settings.auto_parry.parry_type, key);
        let result = match self.input.submit_guarded(
            InputRequest::Parry {
                press: InputPress::NoHold,
                mode: input_mode(external2),
                parry_type: settings.auto_parry.parry_type,
                key,
            },
            Some(std::sync::Arc::new(move || Instant::now() <= deadline)),
        ) {

            Ok(InputSubmission::Pending(ticket)) => {

                self.pending_preparry = Some(PendingPreparry {
                    ball_id: context.ball_id.clone(),
                    ball: usize::from_str_radix(&context.ball_id, 16).ok(),
                    model: context.local_model,
                    deadline: context.deadline,
                    context: Some(context),
                    reservation: Some(reservation),
                    scene: (
                        self.state.rally_session_epoch,
                        self.state.rally_ball_lifecycle,
                        self.state.rally_character_epoch,
                    ),
                    revision: self.input.revision,
                    policy_epoch: self.action_ledger.status().4,
                    key,
                    ticket: Some(ticket),
                    outcome: None,
                    active: false,
                    revoked: false,
                });
                self.preparry.reason = "input_pending";
                ball.decision = "preparry_input_pending".into();
                return;

            }
            Ok(InputSubmission::Ready(receipt)) => Ok(receipt),
            Err(error) => Err(error),

        };
        let outcome = self.single_result(Some(CombatOwner::AutoParry), result);
        self.action_ledger.finish_preparry(reservation.clone(), &outcome);
        self.preparry.finish(context, reservation, &outcome);
        self.publish_preparry(ball, key, &outcome);

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn poll_preparry_receipt(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        settings: &AppSettings,
        activity: CombatActivity,
        input_allowed: bool,
        now: Instant,
    ) -> u64 {

        let Some(mut pending) = self.pending_preparry.take() else {
            return 0;
        };
        let started = Instant::now();
        let permitted = activity.auto_parry
            && settings.auto_parry.preparry_enabled
            && input_allowed
            && pending.current(self)
            && self.input.guard.as_ref().is_none_or(|guard| guard());
        let Some(ticket) = &mut pending.ticket else {

            self.pending_preparry = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        let Some(completion) = ticket.poll() else {

            if !permitted || now > pending.deadline {

                pending.revoked = true;
                ticket.cancel();

            }
            self.pending_preparry = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        let live = pending.current(self)
            && self
                .auto_parry
                .live_snapshot(process, workspace, local_player, pending.model)
                .is_some_and(|(ball, _)| {
                    Some(ball.address) == pending.ball && ball.snapshot_consistent
                });
        self.complete_preparry(pending, completion, live, permitted);
        started.elapsed().as_micros() as u64

    }

    fn complete_preparry(
        &mut self,
        mut pending: PendingPreparry,
        completion: InputCompletion,
        live: bool,
        permitted: bool,
    ) {

        if let Err(error) = &completion.result {

            self.input.now = self.input.now.max(completion.completed_at);
            self.input.fail(error.clone());

        }
        let outcome = self.ticket_result(None, completion.result, completion.attempted);
        let reservation = pending.reservation.take().expect("pending preparry lost its reservation");
        self.finish_preparry_ticket(reservation.clone(), &outcome, completion.attempted);
        let unknown = completion.attempted
            && matches!(outcome, SingleDispatchOutcome::Cancelled | SingleDispatchOutcome::Rejected(_));
        let outcome = if unknown {
            SingleDispatchOutcome::Rejected(
                self.state.last_input_result.clone().unwrap_or_else(|| "admitted preparry outcome unknown".into()),
            )
        } else {
            outcome
        };
        if live && pending.current(self) {

            let context = pending.context.take().expect("pending preparry lost its context");
            // retain sent or uncertain speculation even when its consumer was disabled.
            self.preparry.finish(context, reservation, &outcome);

        }
        pending.active = live && permitted && pending.current(self) && !pending.revoked && !completion.revoked;
        pending.outcome = Some(outcome);
        pending.ticket = None;
        self.pending_preparry = Some(pending);

    }

    pub(in crate::games::bladeball::combat) fn observe_pending_preparry(
        &mut self,
        ball: &mut BallTelemetryDto,
        eligible: bool,
    ) -> u64 {

        let Some(mut pending) = self.pending_preparry.take() else {
            return 0;
        };
        let started = Instant::now();
        let Some(outcome) = pending.outcome.take() else {

            if !eligible || !pending.current(self) || !ball.local_alive {

                pending.revoked = true;
                if let Some(ticket) = &mut pending.ticket {
                    ticket.cancel();
                }

            }
            self.pending_preparry = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        if pending.current(self) && ball.ball_id.as_deref() == Some(pending.ball_id.as_str()) {
            if pending.active && eligible && ball.local_alive && ball.snapshot_consistent {

                self.publish_preparry(ball, pending.key, &outcome);
                if matches!(outcome, SingleDispatchOutcome::Submitted(_)) {
                    self.state.last_action_source = Some(CombatOwner::AutoParry);
                }

            } else {

                ball.decision = "retired_input_completion".into();
                ball.last_input_result = self.state.last_input_result.clone();

            }
        }
        started.elapsed().as_micros() as u64

    }

    pub(in crate::games::bladeball::combat) fn retire_pending_preparry(&mut self) {

        let Some(mut pending) = self.pending_preparry.take() else {
            return;
        };
        if let Some(ticket) = &mut pending.ticket {
            ticket.cancel();
        }
        let Some(reservation) = pending.reservation.take() else {
            return;
        };
        let outcome = if let Some(completion) = pending.ticket.as_mut().and_then(InputTicket::poll) {

            let outcome = self.ticket_result(None, completion.result, completion.attempted);
            self.finish_preparry_ticket(reservation.clone(), &outcome, completion.attempted);
            if completion.attempted
                && matches!(outcome, SingleDispatchOutcome::Cancelled | SingleDispatchOutcome::Rejected(_))
            {
                SingleDispatchOutcome::Rejected("admitted preparry outcome unknown".into())
            } else {
                outcome
            }

        } else {

            self.action_ledger.finish_pending(reservation.clone(), None, true);
            self.state.last_input_result = Some("admitted preparry outcome unknown".into());
            SingleDispatchOutcome::Rejected("admitted preparry outcome unknown".into())

        };
        if pending.current(self) {

            let context = pending.context.take().expect("retired preparry lost its context");
            self.preparry.finish(context, reservation, &outcome);

        }

    }

    fn publish_preparry(&mut self, ball: &mut BallTelemetryDto, key: u16, outcome: &SingleDispatchOutcome) {

        if let SingleDispatchOutcome::Submitted(receipt) = outcome {

            ball.input_receipt = Some(*receipt);
            ball.action_sequence = Some(receipt.sequence);
            ball.input_key = Some(key);
            self.auto_parry.latency.observe_input(receipt.dispatch_ms);

        }
        ball.decision = format!("preparry_{}", self.preparry.reason);
        ball.last_input_result = self.state.last_input_result.clone();

    }

    fn finish_preparry_ticket(
        &mut self,
        reservation: PrimaryReservation,
        outcome: &SingleDispatchOutcome,
        attempted: bool,
    ) {

        if attempted && matches!(outcome, SingleDispatchOutcome::Cancelled) {
            self.action_ledger.finish_pending(reservation, Some(outcome), true);
        } else {
            self.action_ledger.finish_preparry(reservation, outcome);
        }

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/combat/tests/pending_preparry.rs"]
mod tests;
