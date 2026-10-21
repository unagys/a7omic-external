use super::super::{NotificationKind, parse_test_notification};
use super::*;

#[test]
fn bounded_payload_submission_has_one_backend_token() {

    let notice = parse_test_notification(br#"{"title":"Universal Aimbot","description":"Enabled"}"#)
        .expect("valid notification");
    assert_eq!(notice.title, "Universal Aimbot");
    assert_eq!(notice.description, "Enabled");
    assert_eq!(notice.kind, NotificationKind::Info);
    assert_eq!(notice.duration_ms, Some(4_500));

    let timed = parse_test_notification(br#"{"title":"LuaVM","description":"Script notice","duration_ms":1250}"#)
        .expect("valid timed notification");
    assert_eq!(timed.duration_ms, Some(1_250));
    assert!(
        parse_test_notification(
            br#"{"title":"LuaVM","description":"Script notice","duration_ms":0}"#,
        )
        .is_none()
    );

    let mut owner = NotificationOwner::default();
    let (notification_id, submitted) = reserve_notice(&mut owner, None).unwrap();
    assert_eq!(submitted.status, NotificationReceiptStatus::Submitted);
    assert_eq!(submitted.notification_id, Some(notification_id));
    assert!(matches!(
        reserve_notice(&mut owner, None),
        Err(NotificationReceiptDto {
            status: NotificationReceiptStatus::Unavailable,
            reason: Some(NotificationReceiptReason::Busy),
            ..
        })
    ));

}

#[test]
fn stale_id_does_not_mutate_the_active_token() {

    let mut owner = NotificationOwner::default();
    let (notification_id, _) = reserve_notice(&mut owner, None).unwrap();

    let rejected = mismatch_receipt(&owner, notification_id + 1);

    assert_eq!(rejected.reason, Some(NotificationReceiptReason::WrongToken));
    assert_eq!(
        owner.active.as_ref().map(|active| active.id),
        Some(notification_id)
    );

}

fn request() -> GameNotificationRequest {

    GameNotificationRequest {
        title: " Generator completed ",
        description: " A generator reached 100% repair progress ",
        kind: NotificationKind::Success,
        source_key: GameNotificationSourceKey { address: 0x1000, generation: 2 },
        source_sequence: 7,
        observed_at_ms: 1_000,
    }

}

#[test]
fn busy_surface_preserves_the_game_event_until_a_slot_is_reserved() {

    let mut owner = NotificationOwner::default();
    let (active, _) = reserve_notice(&mut owner, None).unwrap();
    let mut pending = Some(request());
    let blocked = reserve_game_notice(&mut owner, true, || pending.take()).unwrap_err();
    assert_eq!(blocked.reason, Some(NotificationReceiptReason::Busy));
    assert!(pending.is_some());
    assert_eq!(owner.active.as_ref().unwrap().id, active);
    owner.active = None;
    let (notice, id, receipt) = reserve_game_notice(&mut owner, true, || pending.take()).unwrap().unwrap();
    assert!(pending.is_none());
    assert!(id > active);
    assert_eq!(notice.title, "Generator completed");
    assert_eq!(receipt.observed_at_ms, Some(1_000));
    assert_eq!(owner.active.as_ref().unwrap().source.unwrap().sequence, 7);
    assert_eq!(receipt.status, NotificationReceiptStatus::Submitted);

}

#[test]
fn absent_or_invalid_events_do_not_claim_a_notification_slot() {

    let mut owner = NotificationOwner::default();
    assert!(
        reserve_game_notice(&mut owner, true, || None)
            .unwrap()
            .is_none()
    );
    assert_eq!(owner.next_id, 0);
    let invalid = GameNotificationRequest { title: " ", ..request() };
    let failed = reserve_game_notice(&mut owner, true, || Some(invalid)).unwrap_err();
    assert_eq!(
        failed.reason,
        Some(NotificationReceiptReason::InvalidPayload)
    );
    assert_eq!(failed.observed_at_ms, Some(1_000));
    assert!(owner.active.is_none());
    owner.next_id = max_notification_id;
    let mut pending = Some(request());
    assert!(reserve_game_notice(&mut owner, true, || pending.take()).is_err());
    assert!(pending.is_some());

}

#[test]
fn muted_game_events_are_consumed_without_replacing_the_active_notice() {

    let mut owner = NotificationOwner::default();
    let (active, _) = reserve_notice(&mut owner, None).unwrap();
    let mut pending = Some(request());
    let disabled = reserve_game_notice(&mut owner, false, || pending.take()).unwrap_err();
    assert_eq!(disabled.reason, Some(NotificationReceiptReason::Disabled));
    assert!(pending.is_none());
    assert_eq!(owner.active.as_ref().unwrap().id, active);
    owner.active = None;
    assert!(
        reserve_game_notice(&mut owner, true, || pending.take())
            .unwrap()
            .is_none()
    );

}
