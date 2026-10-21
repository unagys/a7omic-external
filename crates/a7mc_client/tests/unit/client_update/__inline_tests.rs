use super::*;

fn id(value: &str) -> Uuid {

    Uuid::parse_str(value).unwrap()

}

#[test]
fn resolve_v2_separates_app_and_bootstrapper_watermarks() {

    let app = PurposeState::new(
        Some(id("11111111-1111-4111-8111-111111111111")),
        7,
        9,
        Some(id("22222222-2222-4222-8222-222222222222")),
        None,
        None,
    )
    .unwrap();
    let bootstrapper = PurposeState::default();

    let raw = resolve_request("1.0.0", &app, &bootstrapper, &[3; 32]).unwrap();
    let value: Value = serde_json::from_slice(&raw).unwrap();

    assert_eq!(value.as_array().unwrap().len(), 8);
    assert_eq!(value[5][1], "7");
    assert_eq!(value[5][2], "9");
    assert_eq!(value[6][1], "0");
    assert_eq!(serde_json::to_vec(&value).unwrap(), raw);

}

#[test]
fn purpose_state_rejects_partial_identity_and_rollback() {

    let deployment = id("11111111-1111-4111-8111-111111111111");
    let release = id("22222222-2222-4222-8222-222222222222");

    assert!(PurposeState::new(Some(deployment), 0, 0, Some(release), None, None).is_err());
    assert!(PurposeState::new(Some(deployment), 8, 7, Some(release), None, None).is_err());
    assert!(PurposeState::new(None, 0, 0, None, Some(deployment), None).is_err());

}

#[test]
fn telemetry_has_only_the_frozen_redacted_fields() {

    let event = TelemetryEvent {
        event_id: id("11111111-1111-4111-8111-111111111111"),
        attempt_id: id("22222222-2222-4222-8222-222222222222"),
        event_name: "verify_ok",
        deployment_id: id("33333333-3333-4333-8333-333333333333"),
        release_id: id("44444444-4444-4444-8444-444444444444"),
        error_code: None,
        bytes: 123,
        duration_ms: 45,
    };
    let raw = telemetry_request(&event, &[5; 32]).unwrap();
    let value: Value = serde_json::from_slice(&raw).unwrap();

    assert_eq!(value.as_array().unwrap().len(), 10);
    assert_eq!(value[3], "verify_ok");
    assert_eq!(value[6], "");

}
