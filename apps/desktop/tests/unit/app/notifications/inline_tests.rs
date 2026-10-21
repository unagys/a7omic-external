use super::*;

#[test]
fn trims_valid_notification_text() {

    let notice = parse_test_notification(br#"{"title":"  Auto Parry  ","description":" Enabled "}"#)
        .expect("valid notification");

    assert_eq!(notice.title, "Auto Parry");
    assert_eq!(notice.description, "Enabled");

}

#[test]
fn rejects_notification_with_empty_text() {

    assert!(parse_test_notification(br#"{"title":" ","description":"Enabled"}"#).is_none());
    assert!(parse_test_notification(br#"{"title":"Auto Parry","description":" "}"#).is_none());

}

#[test]
fn rejects_malformed_notification_payload() {

    assert!(parse_test_notification(b"not-json").is_none());

}

#[test]
fn enforces_notification_character_limits() {

    let at_limits =
        serde_json::to_vec(&TestNotificationDto { title: "é".repeat(80), description: "é".repeat(160) }).unwrap();
    let long_title =
        serde_json::to_vec(&TestNotificationDto { title: "é".repeat(81), description: "Enabled".to_string() }).unwrap();
    let long_description = serde_json::to_vec(&TestNotificationDto {
        title: "Auto Parry".to_string(),
        description: "é".repeat(161),
    })
    .unwrap();

    assert!(parse_test_notification(&at_limits).is_some());
    assert!(parse_test_notification(&long_title).is_none());
    assert!(parse_test_notification(&long_description).is_none());

}

#[test]
fn receipts_keep_the_frontend_token_contract() {

    let owner = NotificationOwner { next_id: 42, active_id: Some(42) };
    let presented = serde_json::to_value(receipt(42, "presented", None, true)).unwrap();
    let stale = serde_json::to_value(stale_receipt(&owner, 41)).unwrap();

    assert_eq!(presented["notification_id"], 42);
    assert_eq!(presented["status"], "presented");
    assert_eq!(presented["visible"], true);
    assert_eq!(presented["source_key"], serde_json::Value::Null);
    assert_eq!(stale["notification_id"], 41);
    assert_eq!(stale["status"], "unavailable");
    assert_eq!(stale["reason"], "wrong_token");

}
