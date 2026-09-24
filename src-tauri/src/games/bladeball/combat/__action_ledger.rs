use std::collections::VecDeque;

use super::{CombatOwner, SingleDispatchOutcome};
use crate::games::bladeball::auto_parry::BallTelemetryDto;

use super::__rally::{PrimaryThreatToken, RallySnapshot};

const __MAX_RECORDS: usize = 64;
const __MAX_NOT_INSERTED_RETRIES: u8 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PrimaryState {
    Reserved,
    CancelledBeforeSend,
    NotInserted,
    Submitted,
    SubmissionUnknown,
}

impl PrimaryState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::CancelledBeforeSend => "cancelled_before_send",
            Self::NotInserted => "not_inserted",
            Self::Submitted => "submitted",
            Self::SubmissionUnknown => "submission_unknown",
        }
    }
}

#[derive(Clone, Debug)]
struct PrimaryRecord {
    action_id: u64,
    token: PrimaryThreatToken,
    speculative: bool,
    owner: CombatOwner,
    state: PrimaryState,
    sequence: Option<u64>,
    not_inserted_retries: u8,
    reason: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct PrimaryReservation {
    action_id: u64,
    token: PrimaryThreatToken,
    speculative: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PermitDenied {
    ThreatUnavailable,
    AlreadyReserved,
    AlreadySubmitted,
    SubmissionUnknown,
    RetryExhausted,
}

impl PermitDenied {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::ThreatUnavailable => "target_unresolved",
            Self::AlreadyReserved => "primary_reserved",
            Self::AlreadySubmitted => "primary_already_submitted",
            Self::SubmissionUnknown => "submission_unknown",
            Self::RetryExhausted => "input_not_inserted_retry_exhausted",
        }
    }
}

#[derive(Default)]
pub(super) struct ActionLedger {
    next_action_id: u64,
    policy_epoch: u64,
    records: VecDeque<PrimaryRecord>,
    last_state: &'static str,
    last_reason: &'static str,
    last_action_id: Option<u64>,
    last_owner: Option<CombatOwner>,
}

impl ActionLedger {
    pub(super) fn reserve_primary(
        &mut self,
        rally: &RallySnapshot,
        owner: CombatOwner,
    ) -> Result<PrimaryReservation, PermitDenied> {
        let Some(token) = rally.primary_token() else {
            self.publish(
                None,
                None,
                "available",
                PermitDenied::ThreatUnavailable.as_str(),
            );
            return Err(PermitDenied::ThreatUnavailable);
        };
        self.reserve_token(token, owner, false)
    }

    pub(super) fn reserve_preparry(
        &mut self,
        rally: &RallySnapshot,
        encounter: u64,
    ) -> Result<PrimaryReservation, PermitDenied> {
        self.reserve_token(
            PrimaryThreatToken {
                session_epoch: rally.session_epoch,
                ball_lifecycle: rally.ball_lifecycle,
                character_epoch: rally.character_epoch,
                threat_id: encounter,
            },
            CombatOwner::AutoParry,
            true,
        )
    }

    fn reserve_token(
        &mut self,
        token: PrimaryThreatToken,
        owner: CombatOwner,
        speculative: bool,
    ) -> Result<PrimaryReservation, PermitDenied> {
        if let Some(record) = self
            .records
            .iter()
            .rev()
            .find(|record| record.token == token && record.speculative == speculative)
        {
            let denied = match record.state {
                PrimaryState::Reserved => Some(PermitDenied::AlreadyReserved),
                PrimaryState::Submitted => Some(PermitDenied::AlreadySubmitted),
                PrimaryState::SubmissionUnknown => Some(PermitDenied::SubmissionUnknown),
                PrimaryState::NotInserted
                    if record.not_inserted_retries > __MAX_NOT_INSERTED_RETRIES =>
                {
                    Some(PermitDenied::RetryExhausted)
                }
                PrimaryState::CancelledBeforeSend | PrimaryState::NotInserted => None,
            };
            if let Some(denied) = denied {
                self.publish(
                    Some(record.action_id),
                    Some(record.owner),
                    record.state.as_str(),
                    denied.as_str(),
                );
                return Err(denied);
            }
        }

        self.next_action_id = self.next_action_id.wrapping_add(1).max(1);
        let retries = self
            .records
            .iter()
            .rev()
            .find(|record| record.token == token && record.speculative == speculative)
            .map_or(0, |record| record.not_inserted_retries);
        let reservation = PrimaryReservation {
            action_id: self.next_action_id,
            token: token.clone(),
            speculative,
        };
        // a deferred tick is still the same unsent attempt.
        if self.records.back().is_some_and(|record| {
            record.token == token
                && record.speculative == speculative
                && record.state == PrimaryState::CancelledBeforeSend
        }) {
            self.records.pop_back();
        }
        self.records.push_back(PrimaryRecord {
            action_id: reservation.action_id,
            token,
            speculative,
            owner,
            state: PrimaryState::Reserved,
            sequence: None,
            not_inserted_retries: retries,
            reason: "reserved",
        });
        self.trim(reservation.token.ball_lifecycle);
        self.publish(
            Some(reservation.action_id),
            Some(owner),
            "reserved",
            "reserved",
        );
        Ok(reservation)
    }

    pub(super) fn bind_preparry(
        &mut self,
        reservation: &PrimaryReservation,
        rally: &RallySnapshot,
    ) {
        let Some(token) = rally.primary_token() else {
            return;
        };
        if self
            .records
            .iter()
            .any(|record| !record.speculative && record.token == token)
        {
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

    pub(super) fn finish_preparry(
        &mut self,
        reservation: PrimaryReservation,
        outcome: &SingleDispatchOutcome,
    ) {
        if matches!(outcome, SingleDispatchOutcome::Rejected(_)) {
            // an opaque error is not proof that no key went down.
            self.finish(
                reservation,
                PrimaryState::SubmissionUnknown,
                None,
                "preparry_submission_unknown",
            );
        } else {
            self.finish_single(reservation, outcome);
        }
    }

    pub(super) fn finish_single(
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

    pub(super) fn finish_auto_parry(
        &mut self,
        reservation: PrimaryReservation,
        ball: &BallTelemetryDto,
        previous_sequence: Option<u64>,
    ) {
        if let Some(receipt) = ball
            .input_receipt
            .filter(|receipt| Some(receipt.sequence) != previous_sequence)
        {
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
            self.finish(
                reservation,
                PrimaryState::SubmissionUnknown,
                None,
                "input_outcome_unknown",
            );
        } else {
            self.finish(
                reservation,
                PrimaryState::CancelledBeforeSend,
                None,
                "dispatch_deferred",
            );
        }
    }

    pub(super) fn revoke_policy(&mut self, reason: &'static str) {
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

    pub(super) fn status(
        &self,
    ) -> (
        &'static str,
        &'static str,
        Option<u64>,
        Option<CombatOwner>,
        u64,
    ) {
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

    fn finish(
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
            }) else {
                self.publish(
                    None,
                    None,
                    "submission_unknown",
                    "ledger_reservation_missing",
                );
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

    fn trim(&mut self, current_ball_lifecycle: u64) {
        while self.records.len() > __MAX_RECORDS {
            let removable = self.records.front().is_some_and(|record| {
                record.token.ball_lifecycle != current_ball_lifecycle
                    && record.state != PrimaryState::Reserved
            });
            if !removable {
                break;
            }
            self.records.pop_front();
        }
    }

    fn publish(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::bladeball::auto_parry::InputReceipt;
    use crate::games::bladeball::combat::__rally::{RallySnapshot, SampleQuality};

    fn rally(threat_id: u64) -> RallySnapshot {
        RallySnapshot {
            session_epoch: 1,
            round_epoch: None,
            ball_lifecycle: 2,
            character_epoch: 3,
            observation_revision: 4,
            observation_quality: SampleQuality::Verified,
            exchange_id: 5,
            motion_epoch: 6,
            threat_id: Some(threat_id),
            reason: "local_threat",
            multi_ball_status: "single_ball_adapter",
        }
    }

    fn submitted(sequence: u64) -> SingleDispatchOutcome {
        SingleDispatchOutcome::Submitted(InputReceipt {
            sequence,
            requested: 1,
            sent: 1,
            started_at_ms: 0,
            completed_at_ms: 0,
            completed_at: None,
            dispatch_ms: 0.0,
            permit_us: 0,
            ownership_us: 0,
            send_us: 0,
            partial: false,
        })
    }

    #[test]
    fn busy_receipts_remain_eligible_but_partial_submission_does_not() {
        let mut ledger = ActionLedger::default();
        let SingleDispatchOutcome::Submitted(mut receipt) = submitted(11) else {
            unreachable!();
        };
        receipt.sent = 0;
        receipt.partial = true;
        let mut ball = BallTelemetryDto {
            decision: "input_busy".to_string(),
            input_receipt: Some(receipt),
            ..Default::default()
        };
        for sequence in 11..15 {
            ball.input_receipt.as_mut().unwrap().sequence = sequence;
            let reservation = ledger
                .reserve_primary(&rally(8), CombatOwner::AutoParry)
                .unwrap();
            ledger.finish_auto_parry(reservation, &ball, Some(sequence - 1));
        }
        assert_eq!(ledger.records.len(), 1);
        ball.input_receipt.as_mut().unwrap().sent = 1;
        ball.input_receipt.as_mut().unwrap().sequence = 15;
        let reservation = ledger
            .reserve_primary(&rally(8), CombatOwner::AutoParry)
            .unwrap();
        ledger.finish_auto_parry(reservation, &ball, Some(14));
        assert_eq!(
            ledger.reserve_primary(&rally(8), CombatOwner::AutoParry),
            Err(PermitDenied::SubmissionUnknown)
        );
    }

    #[test]
    fn cooldown_wait_does_not_submit_the_previous_receipt_again() {
        let mut ledger = ActionLedger::default();
        let SingleDispatchOutcome::Submitted(receipt) = submitted(11) else {
            unreachable!();
        };
        let ball = BallTelemetryDto {
            decision: "cooldown_wait".to_string(),
            input_receipt: Some(receipt),
            ..Default::default()
        };
        for _ in 0..4 {
            let reservation = ledger
                .reserve_primary(&rally(8), CombatOwner::AutoParry)
                .unwrap();
            ledger.finish_auto_parry(reservation, &ball, Some(receipt.sequence));
        }
        assert!(
            ledger
                .reserve_primary(&rally(8), CombatOwner::AutoParry)
                .is_ok()
        );
    }

    #[test]
    fn owners_share_one_primary_token() {
        let mut ledger = ActionLedger::default();
        let first = ledger
            .reserve_primary(&rally(7), CombatOwner::AutoParry)
            .unwrap();
        ledger.finish_single(first, &submitted(11));

        assert_eq!(
            ledger.reserve_primary(&rally(7), CombatOwner::Triggerbot),
            Err(PermitDenied::AlreadySubmitted)
        );
        assert!(
            ledger
                .reserve_primary(&rally(8), CombatOwner::Triggerbot)
                .is_ok()
        );
    }

    #[test]
    fn cancellation_before_send_can_be_reconsidered() {
        let mut ledger = ActionLedger::default();
        let first = ledger
            .reserve_primary(&rally(7), CombatOwner::AutoParry)
            .unwrap();
        ledger.finish_single(first, &SingleDispatchOutcome::Cancelled);

        assert!(
            ledger
                .reserve_primary(&rally(7), CombatOwner::Triggerbot)
                .is_ok()
        );
    }

    #[test]
    fn a_zero_insertion_retry_is_bounded() {
        let mut ledger = ActionLedger::default();
        let first = ledger
            .reserve_primary(&rally(7), CombatOwner::Triggerbot)
            .unwrap();
        ledger.finish_single(
            first,
            &SingleDispatchOutcome::Rejected("zero events".to_string()),
        );

        let retry = ledger
            .reserve_primary(&rally(7), CombatOwner::AutoParry)
            .unwrap();
        ledger.finish_single(
            retry,
            &SingleDispatchOutcome::Rejected("zero events".to_string()),
        );
        assert_eq!(
            ledger.reserve_primary(&rally(7), CombatOwner::AutoParry),
            Err(PermitDenied::RetryExhausted)
        );
    }

    #[test]
    fn policy_revocation_does_not_clear_a_submitted_token() {
        let mut ledger = ActionLedger::default();
        let first = ledger
            .reserve_primary(&rally(7), CombatOwner::AutoParry)
            .unwrap();
        ledger.finish_single(first, &submitted(11));
        ledger.revoke_policy("policy_revoked");

        assert_eq!(
            ledger.reserve_primary(&rally(7), CombatOwner::KillPreParry),
            Err(PermitDenied::AlreadySubmitted)
        );
    }
}
