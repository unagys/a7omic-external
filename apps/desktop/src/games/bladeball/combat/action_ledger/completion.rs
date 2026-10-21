use super::*;

impl ActionLedger {
    pub(in crate::games::bladeball::combat) fn bind_preparry(
        &mut self,
        reservation: &PrimaryReservation,
        rally: &RallySnapshot,
    ) {

        let Some(token) = rally.primary_token() else {
            return;
        };
        if self.records.iter().any(|record| !record.speculative && !record.rescue && record.token == token) {
            return;
        }
        let Some(mut record) = self
            .records
            .iter()
            .find(|record| {
                record.action_id == reservation.action_id
                    && record.speculative
                    && matches!(
                        record.state,
                        PrimaryState::Submitted | PrimaryState::SubmissionUnknown
                    )
            })
            .cloned()
        else {
            return;
        };
        record.token = token;
        record.speculative = false;
        self.records.push_back(record);

    }

    pub(in crate::games::bladeball::combat) fn finish_preparry(
        &mut self,
        reservation: PrimaryReservation,
        outcome: &SingleDispatchOutcome,
    ) {

        if matches!(outcome, SingleDispatchOutcome::Rejected(_)) {
            // an opaque error is not proof that no key went down.
            self.finish(reservation, PrimaryState::SubmissionUnknown, None, "preparry_submission_unknown");
        } else {
            self.finish_single(reservation, outcome);
        }

    }

    pub(in crate::games::bladeball::combat) fn finish_single(
        &mut self,
        reservation: PrimaryReservation,
        outcome: &SingleDispatchOutcome,
    ) {

        match outcome {

            SingleDispatchOutcome::Submitted(receipt) if receipt.partial => self.finish(
                reservation,
                PrimaryState::SubmissionUnknown,
                Some(receipt.sequence),
                "input_partial",
            ),
            SingleDispatchOutcome::Submitted(receipt) => self.finish(
                reservation,
                PrimaryState::Submitted,
                Some(receipt.sequence),
                "input_submitted",
            ),
            SingleDispatchOutcome::Busy => self.finish(
                reservation,
                PrimaryState::CancelledBeforeSend,
                None,
                "input_busy",
            ),
            SingleDispatchOutcome::Rejected(_) => self.finish(
                reservation,
                PrimaryState::NotInserted,
                None,
                "input_not_inserted",
            ),
            SingleDispatchOutcome::Cancelled => self.finish(
                reservation,
                PrimaryState::CancelledBeforeSend,
                None,
                "cancelled_context_changed",
            ),

        }

    }

    pub(in crate::games::bladeball::combat) fn finish_pending(
        &mut self,
        reservation: PrimaryReservation,
        outcome: Option<&SingleDispatchOutcome>,
        attempted: bool,
    ) {

        match outcome {

            Some(outcome)
                if !attempted
                    || matches!(outcome, SingleDispatchOutcome::Submitted(_) | SingleDispatchOutcome::Busy) =>
            {
                self.finish_single(reservation, outcome);
            }
            _ => self.finish(reservation, PrimaryState::SubmissionUnknown, None, "admitted_input_unresolved"),

        }

    }

    pub(in crate::games::bladeball::combat) fn finish_auto_parry(
        &mut self,
        reservation: PrimaryReservation,
        ball: &BallTelemetryDto,
        previous_sequence: Option<u64>,
    ) {

        if let Some(receipt) = ball.input_receipt.filter(|receipt| Some(receipt.sequence) != previous_sequence) {

            let state = if receipt.sent == 0 {
                PrimaryState::CancelledBeforeSend
            } else if receipt.partial {
                PrimaryState::SubmissionUnknown
            } else {
                PrimaryState::Submitted
            };
            let reason = match state {

                PrimaryState::SubmissionUnknown => "input_partial",
                PrimaryState::Submitted => "input_submitted",
                PrimaryState::CancelledBeforeSend => "input_busy",
                PrimaryState::NotInserted => "input_not_inserted",
                _ => "outcome_unresolved",

            };
            self.finish(reservation, state, Some(receipt.sequence), reason);

        } else if matches!(ball.decision.as_str(), "input_error" | "cooldown_q_failed") {
            self.finish(reservation, PrimaryState::SubmissionUnknown, None, "input_outcome_unknown");
        } else {
            self.finish(reservation, PrimaryState::CancelledBeforeSend, None, "dispatch_deferred");
        }

    }

    pub(in crate::games::bladeball::combat) fn revoke_policy(&mut self, reason: &'static str) {

        self.policy_epoch = self.policy_epoch.wrapping_add(1).max(1);
        for record in &mut self.records {
            if record.state == PrimaryState::Reserved {

                record.state = PrimaryState::CancelledBeforeSend;
                record.reason = reason;

            }
        }
        self.last_state = "cancelled_before_send";
        self.last_reason = reason;

    }

    pub(in crate::games::bladeball::combat) fn status(
        &self,
    ) -> (&'static str, &'static str, Option<u64>, Option<CombatOwner>, u64) {

        (
            if self.last_state.is_empty() {
                "available"
            } else {
                self.last_state
            },
            if self.last_reason.is_empty() {
                "none"
            } else {
                self.last_reason
            },
            self.last_action_id,
            self.last_owner,
            self.policy_epoch,
        )

    }

    pub(super) fn finish(
        &mut self,
        reservation: PrimaryReservation,
        state: PrimaryState,
        sequence: Option<u64>,
        reason: &'static str,
    ) {

        let action_id = {

            let Some(record) = self.records.iter_mut().rev().find(|record| {
                record.action_id == reservation.action_id
                    && record.token == reservation.token
                    && record.speculative == reservation.speculative
                    && record.rescue == reservation.rescue
                    && record.deadline_retry == reservation.deadline_retry
            }) else {

                self.publish(None, None, "submission_unknown", "ledger_reservation_missing");
                return;

            };
            record.state = state;
            record.sequence = sequence;
            record.reason = reason;
            if state == PrimaryState::NotInserted {
                record.not_inserted_retries = record.not_inserted_retries.saturating_add(1);
            }
            (record.action_id, record.owner)

        };
        self.publish(Some(action_id.0), Some(action_id.1), state.as_str(), reason);

    }

    pub(super) fn trim(&mut self, current_ball_lifecycle: u64) {

        while self.records.len() > max_records {

            let removable = self.records.front().is_some_and(|record| {
                record.token.ball_lifecycle != current_ball_lifecycle && record.state != PrimaryState::Reserved
            });
            if !removable {
                break;
            }
            self.records.pop_front();

        }

    }

    pub(super) fn publish(
        &mut self,
        action_id: Option<u64>,
        owner: Option<CombatOwner>,
        state: &'static str,
        reason: &'static str,
    ) {

        self.last_action_id = action_id;
        self.last_owner = owner;
        self.last_state = state;
        self.last_reason = reason;

    }
}
