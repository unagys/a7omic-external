#![allow(non_upper_case_globals)]

use std::collections::VecDeque;

use super::{CombatOwner, SingleDispatchOutcome};
use crate::games::bladeball::auto_parry::BallTelemetryDto;

use super::rally::{PrimaryThreatToken, RallySnapshot};

const max_records: usize = 64;
pub(in crate::games::bladeball) const max_not_inserted_retries: u8 = 1;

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
    rescue: bool,
    deadline_retry: bool,
    owner: CombatOwner,
    state: PrimaryState,
    sequence: Option<u64>,
    not_inserted_retries: u8,
    reason: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::games::bladeball) struct PrimaryReservation {
    action_id: u64,
    token: PrimaryThreatToken,
    speculative: bool,
    rescue: bool,
    deadline_retry: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::games::bladeball) enum PermitDenied {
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
pub(in crate::games::bladeball) struct ActionLedger {
    next_action_id: u64,
    policy_epoch: u64,
    records: VecDeque<PrimaryRecord>,
    last_state: &'static str,
    last_reason: &'static str,
    last_action_id: Option<u64>,
    last_owner: Option<CombatOwner>,
}

mod completion;
mod reservation;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/action_ledger/inline_tests.rs"]
mod tests;
