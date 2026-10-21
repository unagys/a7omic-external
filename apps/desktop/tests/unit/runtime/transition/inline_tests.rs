use super::*;

#[test]
fn connection_loss_does_not_turn_completed_cleanup_into_a_failure() {

    let transition = PendingTransition {
        action: TransitionAction::Detach(false, None),
        deadline: None,
        error: Some("Roblox game connection ended or is still loading".into()),
        cleanup_error: None,
        terminal_cleanup_error: None,
    };
    let mut receipt = CleanupReceiptDto {
        status: CleanupStatus::Succeeded,
        pending: Vec::new(),
        errors: Vec::new(),
        ..Default::default()
    };
    transition.finish_receipt(&mut receipt);
    assert_eq!(receipt.status, CleanupStatus::Succeeded);
    assert!(receipt.errors.is_empty());
    assert!(
        transition.error.is_some(),
        "the connection cause must remain available"
    );

}

#[test]
fn a_real_cleanup_failure_is_reported_separately_from_connection_loss() {

    let mut transition = PendingTransition {
        action: TransitionAction::Detach(false, None),
        deadline: None,
        error: Some("Roblox game connection ended or is still loading".into()),
        cleanup_error: None,
        terminal_cleanup_error: None,
    };
    transition.restoration_failed("Input: release pending".into());
    let mut receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut receipt);
    assert_eq!(receipt.status, CleanupStatus::Failed);
    assert_eq!(receipt.errors, vec!["Input: release pending"]);
    assert_eq!(
        transition.error.as_deref(),
        Some("Roblox game connection ended or is still loading")
    );

}

#[test]
fn successful_retry_clears_the_previous_restoration_failure() {

    let mut transition = PendingTransition {
        action: TransitionAction::Detach(false, None),
        deadline: None,
        error: None,
        cleanup_error: None,
        terminal_cleanup_error: None,
    };
    let denied = Err("Modifiers: privileged memory write denied".into());
    transition.record_restoration_result(&denied);
    let mut failed_receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut failed_receipt);
    assert_eq!(failed_receipt.status, CleanupStatus::Failed);

    transition.record_restoration_result(&Ok(true));
    let mut restored_receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut restored_receipt);

    assert_eq!(restored_receipt.status, CleanupStatus::Succeeded);
    assert!(restored_receipt.errors.is_empty());
    assert_eq!(
        transition.error.as_deref(),
        Some("Modifiers: privileged memory write denied")
    );

    let denied_again = Err("Profile: privileged memory write denied".into());
    transition.record_restoration_result(&denied_again);
    let mut failed_again_receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut failed_again_receipt);
    assert_eq!(failed_again_receipt.status, CleanupStatus::Failed);
    assert_eq!(
        failed_again_receipt.errors,
        vec!["Profile: privileged memory write denied"]
    );

}

#[test]
fn cancellation_remains_a_cleanup_failure_after_restoration_succeeds() {

    let mut transition = PendingTransition {
        action: TransitionAction::Detach(false, None),
        deadline: None,
        error: None,
        cleanup_error: None,
        terminal_cleanup_error: None,
    };
    transition.fail("game transition was cancelled".into());
    transition.record_restoration_result(&Ok(true));
    let mut receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut receipt);

    assert_eq!(receipt.status, CleanupStatus::Failed);
    assert_eq!(receipt.errors, vec!["game transition was cancelled"]);

}

#[test]
fn pending_overlay_does_not_finalize_the_cleanup_receipt() {

    let mut transition = PendingTransition {
        action: TransitionAction::Detach(false, None),
        deadline: None,
        error: None,
        cleanup_error: Some("Overlay: clear pending".into()),
        terminal_cleanup_error: None,
    };
    let receipt = CleanupReceiptDto {
        status: CleanupStatus::Pending,
        pending: vec!["Overlay".into()],
        errors: Vec::new(),
        ..Default::default()
    };

    transition.record_restoration_result(&Ok(false));

    assert!(transition.cleanup_error.is_none());
    assert_eq!(receipt.status, CleanupStatus::Pending);
    assert_eq!(receipt.pending, vec!["Overlay"]);

}

#[test]
fn timed_out_profile_switch_cannot_activate_later() {

    let now = Instant::now();
    let (reply, response) = mpsc::channel();
    let mut transition = PendingTransition {
        action: TransitionAction::Select(Some(crate::games::registry::default_profile()), Some(reply)),
        deadline: Some(now),
        error: None,
        cleanup_error: None,
        terminal_cleanup_error: None,
    };
    transition.expire(now);

    transition.record_restoration_result(&Ok(true));
    let mut receipt = CleanupReceiptDto::default();
    transition.finish_receipt(&mut receipt);

    assert!(matches!(transition.action, TransitionAction::Failed));
    assert_eq!(
        response.try_recv().unwrap().unwrap_err(),
        "game input release timed out"
    );
    assert!(transition.deadline.is_none());
    assert_eq!(receipt.status, CleanupStatus::Failed);
    assert_eq!(receipt.errors, vec!["game input release timed out"]);

}

#[test]
fn panic_reply_waits_for_cleanup_result() {

    let (reply, response) = mpsc::channel();
    let mut transition = PendingTransition {
        action: TransitionAction::Panic(Some(reply)),
        deadline: None,
        error: None,
        cleanup_error: None,
        terminal_cleanup_error: None,
    };

    transition.fail("game input cleanup failed".to_string());

    assert_eq!(
        response.try_recv().unwrap().unwrap_err(),
        "game input cleanup failed"
    );
    assert!(matches!(transition.action, TransitionAction::Panic(None)));
    assert_eq!(
        transition.error.as_deref(),
        Some("game input cleanup failed")
    );

}
