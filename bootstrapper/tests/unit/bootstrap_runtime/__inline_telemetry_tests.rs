use super::*;

#[test]
fn failure_codes_encode_as_canonical_telemetry_tokens() {

    for (event_name, error_code) in [
        ("download_failed", __network_error),
        ("verify_failed", __hash_mismatch),
        ("verify_failed", __signature_mismatch),
        ("install_failed", __install_failed),
        ("launch_failed", __launch_failed),
        ("rollback_failed", __rollback_failed),
    ] {

        let event = TelemetryEvent {
            event_id: Uuid::new_v4(),
            attempt_id: Uuid::new_v4(),
            event_name,
            deployment_id: Uuid::new_v4(),
            release_id: Uuid::new_v4(),
            error_code: Some(error_code),
            bytes: 0,
            duration_ms: 1,
        };
        let body = telemetry_request(&event, &[1; 32]).unwrap();
        let fields: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(fields[3], event_name);
        assert_eq!(fields[6], error_code);

    }

}
