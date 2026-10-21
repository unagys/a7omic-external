use super::*;

#[test]
fn sof_payload_keeps_target_identity_and_nullable_counter() {

    let cases = [
        (
            BallTelemetryDto { updated_at_ms: 0, ..Default::default() },
            0,
            "",
            0,
            r#"{"target_pid":0,"target_generation":"","active":false,"counter":null,"updated_at_ms":0,"input_pause_remaining_ms":0}"#,
        ),
        (
            BallTelemetryDto {
                slashes_fury_active: true,
                slashes_fury_counter: Some(4),
                updated_at_ms: 42,
                ..Default::default()
            },
            700,
            "current-generation",
            1500,
            r#"{"target_pid":700,"target_generation":"current-generation","active":true,"counter":4,"updated_at_ms":42,"input_pause_remaining_ms":1500}"#,
        ),
    ];
    for (ball, pid, generation, pause, expected) in cases {

        let expected: serde_json::Value = serde_json::from_str(expected).unwrap();
        let samples = std::cell::Cell::new(0);
        assert_eq!(sof(&ball, pid, generation, || { samples.set(samples.get() + 1); pause }), expected);
        assert_eq!(samples.get(), 1);

    }

}

#[test]
fn input_pause_requires_the_verified_active_profile_with_a_closed_menu() {

    let connections = [
        ConnectionStatus::Searching,
        ConnectionStatus::Attached,
        ConnectionStatus::Error,
        ConnectionStatus::Stopped,
    ];
    let statuses = [
        ProfileStatus::Idle,
        ProfileStatus::Switching,
        ProfileStatus::Active,
        ProfileStatus::Error,
    ];
    let profiles = [
        None,
        Some(GameProfile::BladeBall),
        Some(GameProfile::Universal),
        Some(GameProfile::ViolenceDistrict),
        Some(GameProfile::Hypershoot),
    ];
    let mut accepted = Vec::new();
    for (connection_index, connection) in connections.iter().enumerate() {
        for (status_index, status) in statuses.iter().enumerate() {
            for (profile_index, profile) in profiles.iter().enumerate() {
                for verified in [false, true] {
                    for menu in [false, true] {
                        if input_pause_allowed(connection, verified, status, *profile, menu) {
                            accepted.push((connection_index, status_index, profile_index, verified, menu));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(accepted, vec![(1, 2, 1, true, false)]);

}
