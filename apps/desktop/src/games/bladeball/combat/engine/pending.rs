use super::*;
use action_ledger::PrimaryReservation;
use rally::PrimaryThreatToken;

struct SingleContext {
    owner: CombatOwner,
    generation: u64,
    ball_id: Option<String>,
    target: Option<String>,
    model: Option<usize>,
    threat: Option<PrimaryThreatToken>,
    scene: (u64, u64, u64),
    revision: Option<u64>,
    policy_epoch: u64,
    source_window: Duration,
}

pub(in crate::games::bladeball::combat) struct PendingSingle {
    pub(in crate::games::bladeball::combat) owner: CombatOwner,
    context: SingleContext,
    reservation: Option<PrimaryReservation>,
    ticket: InputTicket,
    revoked: bool,
}

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn start_single(
        &mut self,
        ball: &mut BallTelemetryDto,
        owner: CombatOwner,
        parry_type: ParryType,
        key: u16,
        external2: bool,
        reservation: Option<PrimaryReservation>,
        source_window: Duration,
        now: Instant,
    ) {

        debug_assert!(!self.pending_input());
        let rally = self.observe_rally(ball, now);
        let context = SingleContext {
            owner,
            generation: ball.pass_generation,
            ball_id: ball.ball_id.clone(),
            target: ball.target.clone(),
            model: self.auto_parry.tracked_player_model,
            threat: rally.primary_token(),
            scene: (rally.session_epoch, rally.ball_lifecycle, rally.character_epoch),
            revision: self.input.revision,
            policy_epoch: self.action_ledger.status().4,
            source_window,
        };
        self.input.sync_config(parry_type, key);
        let submitted = self.input.submit_guarded(
            InputRequest::Parry {
                press: InputPress::NoHold,
                mode: input_mode(external2),
                parry_type,
                key,
            },
            None,
        );
        let result = match submitted {

            Ok(InputSubmission::Pending(ticket)) => {

                self.pending_single = Some(PendingSingle { owner, context, reservation, ticket, revoked: false });
                ball.decision = match owner {

                    CombatOwner::Triggerbot => "triggerbot_input_pending",
                    CombatOwner::AbilityTriggerbot => "ability_trigger_input_pending",
                    CombatOwner::KillPreParry => "kill_pre_parry_input_pending",
                    CombatOwner::AutoParry => "phantom_q_input_pending",
                    _ => unreachable!("unsupported single-input owner"),

                }
                .into();
                return;

            }
            Ok(InputSubmission::Ready(receipt)) => Ok(receipt),
            Err(error) => Err(error),

        };
        let outcome = self.single_result(Some(owner), result);
        if let Some(reservation) = reservation {
            self.action_ledger.finish_single(reservation, &outcome);
        }
        self.finish_single_action(ball, &context, outcome, now);

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn poll_pending_single(
        &mut self,
        ball: &mut BallTelemetryDto,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        input_allowed: bool,
        now: Instant,
    ) {

        let rally = self.observe_rally(ball, now);
        let Some(pending) = &mut self.pending_single else {
            return;
        };
        let context = &pending.context;
        let enabled = match context.owner {

            CombatOwner::Triggerbot => activity.triggerbot && trigger_guard(ball, guards.triggerbot).is_none(),
            CombatOwner::AbilityTriggerbot => {
                activity.ability_triggerbot && trigger_guard(ball, guards.ability_triggerbot).is_none()
            }
            CombatOwner::KillPreParry => {
                activity.auto_parry
                    && settings.auto_parry.kill_pre_parry
                    && auto_parry_guard(ball, guards.auto_parry).is_none()
            }
            CombatOwner::AutoParry => {
                guards.auto_parry.anti_phantom
                    && settings.auto_parry.anti_phantom_mode == AntiPhantomMode::UseAbility
                    && ball.phantom_active
            }
            _ => false,

        };
        let valid = enabled
            && input_allowed
            && ball.local_alive
            && ball.pass_generation == context.generation
            && ball.ball_id == context.ball_id
            && self.auto_parry.tracked_player_model == context.model
            && ((context.owner == CombatOwner::AutoParry
                && context.scene == (rally.session_epoch, rally.ball_lifecycle, rally.character_epoch))
                || (context.owner != CombatOwner::AutoParry
                    && ball.local_target
                    && ball.snapshot_consistent
                    && ball.target == context.target
                    && rally.primary_token() == context.threat))
            && self.input.revision == context.revision
            && self.action_ledger.status().4 == context.policy_epoch
            && self.input.guard.as_ref().is_none_or(|guard| guard());
        if !valid {

            pending.revoked = true;
            pending.ticket.cancel();

        }
        let Some(completion) = pending.ticket.poll() else {

            ball.decision = if pending.revoked {
                "input_cancellation_pending"
            } else {
                "single_input_pending"
            }
            .into();
            return;

        };
        let pending = self.pending_single.take().expect("polled single ticket lost its context");
        let active = valid && !pending.revoked && !completion.revoked;
        if let Err(error) = &completion.result {

            self.input.now = self.input.now.max(completion.completed_at);
            self.input.fail(error.clone());

        }
        let outcome = self.ticket_result(active.then_some(pending.owner), completion.result, completion.attempted);
        if let Some(reservation) = pending.reservation {
            self.action_ledger.finish_pending(reservation, Some(&outcome), completion.attempted);
        }
        let unknown = completion.attempted
            && matches!(outcome, SingleDispatchOutcome::Cancelled | SingleDispatchOutcome::Rejected(_));
        if unknown {

            ball.decision = "input_submission_unknown".into();
            ball.last_input_result = self.state.last_input_result.clone();
            return;

        }
        if !active {

            ball.decision = "retired_input_completion".into();
            return;

        }
        self.finish_single_action(ball, &pending.context, outcome, completion.completed_at);

    }

    pub(in crate::games::bladeball::combat) fn retire_pending_single(&mut self) {

        let Some(mut pending) = self.pending_single.take() else {
            return;
        };
        pending.ticket.cancel();
        if let Some(reservation) = pending.reservation {
            match pending.ticket.poll() {

                Some(InputCompletion { result, attempted, .. }) => {

                    let outcome = self.ticket_result(None, result, attempted);
                    self.action_ledger.finish_pending(reservation, Some(&outcome), attempted);

                }
                None => {

                    self.action_ledger.finish_pending(reservation, None, true);
                    self.state.last_input_result = Some("admitted input outcome unknown".into());

                }

            }
        }

    }

    pub(in crate::games::bladeball::combat) fn ticket_result(
        &mut self,
        owner: Option<CombatOwner>,
        result: Result<InputDispatchReceipt, String>,
        attempted: bool,
    ) -> SingleDispatchOutcome {

        let outcome = self.single_result(owner, result);
        if attempted {
            match &outcome {

                SingleDispatchOutcome::Cancelled => {
                    self.state.last_input_result = Some("admitted input outcome unknown".into());
                }
                SingleDispatchOutcome::Rejected(error) => {
                    self.state.last_input_result = Some(format!("admitted input outcome unknown: {error}"));
                }
                _ => {}

            }
        }
        outcome

    }

    fn finish_single_action(
        &mut self,
        ball: &mut BallTelemetryDto,
        context: &SingleContext,
        outcome: SingleDispatchOutcome,
        completed_at: Instant,
    ) {

        if context.owner == CombatOwner::AutoParry {

            self.finish_anti_phantom(ball, outcome);
            return;

        }
        match outcome {

            SingleDispatchOutcome::Submitted(receipt) => {

                ball.action_sequence = Some(receipt.sequence);
                if context.owner != CombatOwner::AbilityTriggerbot {
                    self.auto_parry.commit_external_parry(context.generation, completed_at);
                }
                if context.owner == CombatOwner::KillPreParry {

                    self.kill_pre_parry.consume("fired");
                    self.record_recent_parries(completed_at, 1, context.source_window);
                    ball.decision = "kill_pre_parry_fired".into();
                    ball.last_input_result = self.state.last_input_result.clone();

                } else {
                    self.kill_pre_parry.consume("other_input_won");
                }

            }
            SingleDispatchOutcome::Busy => {

                match context.owner {

                    CombatOwner::Triggerbot => self.triggerbot.retry_unsent(completed_at),
                    CombatOwner::AbilityTriggerbot => self.ability_triggerbot.retry_unsent(completed_at),
                    CombatOwner::KillPreParry => ball.decision = "kill_pre_parry_input_busy".into(),
                    _ => {}

                }

            }
            SingleDispatchOutcome::Rejected(error) => {

                ball.last_input_result = Some(error);
                match context.owner {

                    CombatOwner::Triggerbot => self.triggerbot.retry_unsent(completed_at),
                    CombatOwner::AbilityTriggerbot => self.ability_triggerbot.retry_unsent(completed_at),
                    CombatOwner::KillPreParry => ball.decision = "kill_pre_parry_input_failed".into(),
                    _ => {}

                }

            }
            SingleDispatchOutcome::Cancelled => {
                if context.owner == CombatOwner::KillPreParry {
                    ball.decision = "kill_pre_parry_cancelled".into();
                }
            }

        }

    }
}
