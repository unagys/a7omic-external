use super::*;
use crate::services::input::InputReceipt;
use crate::games::bladeball::combat::rally::{RallySnapshot, SampleQuality};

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

fn deadline_ball(sequence: u64) -> BallTelemetryDto {

    let SingleDispatchOutcome::Submitted(receipt) = submitted(sequence) else {
        unreachable!()
    };
    BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        deadline_forced: true,
        deadline_retry: true,
        input_receipt: Some(receipt),
        ..Default::default()
    }

}

#[test]
fn must_parry_ledger_allows_one_deadline_attempt_without_reopening_primary_or_rescue() {

    let mut ledger = ActionLedger::default();
    let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
    ledger.finish_single(first, &submitted(11));
    let mut committed = rally(7);
    committed.threat_id = None;
    let mut ball = deadline_ball(11);
    ball.block_input_active = Some(true);
    let retry = ledger.reserve_deadline(&committed, &ball).unwrap();
    assert!(retry.deadline_retry && !retry.rescue);
    ledger.finish_single(retry, &submitted(12));
    assert_eq!(ledger.reserve_deadline(&committed, &deadline_ball(11)), Err(PermitDenied::AlreadySubmitted));
    assert_eq!(ledger.reserve_primary(&rally(7), CombatOwner::AutoParry), Err(PermitDenied::AlreadySubmitted));
    assert!(ledger.reserve_rescue(&rally(7)).is_ok());

}

#[test]
fn must_parry_ledger_rejects_missing_receipts_and_changed_context() {

    for invalid in ["unsent", "partial", "sequence", "session", "character", "ack", "focus_state"] {

        let mut ledger = ActionLedger::default();
        let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
        ledger.finish_single(first, &submitted(11));
        let mut snapshot = rally(7);
        let mut ball = deadline_ball(11);
        match invalid {

            "unsent" => ball.input_receipt.as_mut().unwrap().sent = 0,
            "partial" => ball.input_receipt.as_mut().unwrap().partial = true,
            "sequence" => ball.input_receipt.as_mut().unwrap().sequence = 12,
            "session" => snapshot.session_epoch += 1,
            "character" => snapshot.character_epoch += 1,
            "ack" => ball.deadline_retry = false,
            "focus_state" => ball.snapshot_consistent = false,
            _ => unreachable!(),

        }
        assert_eq!(ledger.reserve_deadline(&snapshot, &ball), Err(PermitDenied::ThreatUnavailable), "{invalid}");

    }

}

#[test]
fn must_parry_ledger_keeps_both_ball_receipts_on_their_original_tokens() {

    let mut ledger = ActionLedger::default();
    let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
    ledger.finish_single(first, &submitted(11));
    let mut second = rally(8);
    second.ball_lifecycle = 3;
    let primary = ledger.reserve_primary(&second, CombatOwner::AutoParry).unwrap();
    ledger.finish_single(primary, &submitted(12));
    let retry = ledger.reserve_deadline(&second, &deadline_ball(11)).unwrap();
    assert_eq!(retry.token.ball_lifecycle, 2);
    ledger.finish_single(retry, &submitted(13));
    let retry = ledger.reserve_deadline(&second, &deadline_ball(12)).unwrap();
    assert_eq!(retry.token.ball_lifecycle, 3);

}

#[test]
fn singularity_pulse_completion_and_partial_submission_block_duplicate_input() {

    for complete in [true, false] {

        let mut ledger = ActionLedger::default();
        let reservation = ledger.reserve_primary(&rally(8), CombatOwner::AutoParry).unwrap();
        let receipt = crate::services::input::output::KeyPulseReceipt {
            sequence: 21,
            complete,
            key: crate::services::input::output::physical_key(0x46).unwrap(),
            target_hwnd: 1,
        };
        ledger.finish_assist_parry(reservation, &Ok(Some(receipt)));
        assert_eq!(ledger.records.back().unwrap().sequence, Some(21));
        assert_eq!(ledger.reserve_primary(&rally(8), CombatOwner::AutoParry), Err(if complete {
            PermitDenied::AlreadySubmitted
        } else { PermitDenied::SubmissionUnknown }));

    }
    let mut ledger = ActionLedger::default();
    let reservation = ledger.reserve_primary(&rally(8), CombatOwner::AutoParry).unwrap();
    ledger.finish_assist_parry(reservation, &Err("SendInput transferred 0/2 key pulse events".into()));
    assert_eq!(ledger.reserve_primary(&rally(8), CombatOwner::AutoParry), Err(PermitDenied::SubmissionUnknown));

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
        let reservation = ledger.reserve_primary(&rally(8), CombatOwner::AutoParry).unwrap();
        ledger.finish_auto_parry(reservation, &ball, Some(sequence - 1));

    }
    assert_eq!(ledger.records.len(), 1);
    ball.input_receipt.as_mut().unwrap().sent = 1;
    ball.input_receipt.as_mut().unwrap().sequence = 15;
    let reservation = ledger.reserve_primary(&rally(8), CombatOwner::AutoParry).unwrap();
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

        let reservation = ledger.reserve_primary(&rally(8), CombatOwner::AutoParry).unwrap();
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
    let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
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
fn a_submitted_primary_allows_one_separate_cooldown_rescue() {

    let mut ledger = ActionLedger::default();
    let primary = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
    ledger.finish_single(primary, &submitted(11));

    let mut duplicate = rally(7);
    duplicate.threat_id = None;
    duplicate.reason = "duplicate_observation";
    let rescue = ledger.reserve_rescue(&duplicate).unwrap();
    ledger.finish_single(rescue, &submitted(12));

    assert_eq!(
        ledger.reserve_rescue(&duplicate),
        Err(PermitDenied::AlreadySubmitted)
    );
    assert_eq!(
        ledger.reserve_primary(&rally(7), CombatOwner::Triggerbot),
        Err(PermitDenied::AlreadySubmitted)
    );
    duplicate.ball_lifecycle += 1;
    assert_eq!(
        ledger.reserve_rescue(&duplicate),
        Err(PermitDenied::ThreatUnavailable)
    );

}

#[test]
fn cancellation_before_send_can_be_reconsidered() {

    let mut ledger = ActionLedger::default();
    let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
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
    let first = ledger.reserve_primary(&rally(7), CombatOwner::Triggerbot).unwrap();
    ledger.finish_single(first, &SingleDispatchOutcome::Rejected("zero events".to_string()));

    let retry = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
    ledger.finish_single(retry, &SingleDispatchOutcome::Rejected("zero events".to_string()));
    assert_eq!(
        ledger.reserve_primary(&rally(7), CombatOwner::AutoParry),
        Err(PermitDenied::RetryExhausted)
    );

}

#[test]
fn policy_revocation_does_not_clear_a_submitted_token() {

    let mut ledger = ActionLedger::default();
    let first = ledger.reserve_primary(&rally(7), CombatOwner::AutoParry).unwrap();
    ledger.finish_single(first, &submitted(11));
    ledger.revoke_policy("policy_revoked");

    assert_eq!(
        ledger.reserve_primary(&rally(7), CombatOwner::KillPreParry),
        Err(PermitDenied::AlreadySubmitted)
    );

}
