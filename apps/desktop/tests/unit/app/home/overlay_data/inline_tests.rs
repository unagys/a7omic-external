use super::*;

fn home() -> HomeSnapshot {

    HomeSnapshot {
        universe_id: Some(1),
        place_id: Some(1818),
        job_id: Some("abcdef12-3456-4789-abcd-ef1234567890".to_string()),
        server_region: Some("United States".to_string()),
        session_started_at_ms: 5,
        session_elapsed_ms: 10,
        user_id: Some(245),
        name: "nova".to_string(),
        display_name: "Nova".to_string(),
        player_count: 12,
        ping_ms: Some(24.0),
        local_player: None,
        player_roster: Default::default(),
        player_actions: Default::default(),
    }

}

#[test]
fn overlay_contract_uses_only_current_available_values() {

    let data = overlay_data(
        "test-session".to_string(),
        GameProfile::Universal,
        home(),
        RuntimePerfDto {
            roblox_fps: Some(237.5),
            present_fps: 239.5,
            refresh_hz: 240.0,
            updated_at_ms: 20,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(data.product, "A7OMIC");
    assert_eq!(data.target_generation, "test-session");
    assert_eq!(data.profile, "Universal");
    assert_eq!(data.username, "nova");
    assert_eq!(data.place_id, "1818");
    assert_eq!(data.player_count, 12);
    assert_eq!(data.ping_ms, Some(24.0));
    assert_eq!(data.roblox_fps, Some(237.5));
    assert_eq!(data.present_fps, Some(239.5));
    assert_eq!(data.refresh_hz, Some(240.0));

}

#[test]
fn overlay_contract_omits_unusable_metrics_and_requires_a_place() {

    let mut home = home();
    home.ping_ms = Some(f32::NAN);
    let data = overlay_data(
        "test-session".to_string(),
        GameProfile::Universal,
        home.clone(),
        RuntimePerfDto {
            roblox_fps: Some(-1.0),
            present_fps: f32::INFINITY,
            refresh_hz: 0.0,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(data.ping_ms, None);
    assert_eq!(data.roblox_fps, None);
    assert_eq!(data.present_fps, None);
    assert_eq!(data.refresh_hz, None);

    home.place_id = None;
    assert!(
        overlay_data(
            "test-session".to_string(),
            GameProfile::Universal,
            home,
            RuntimePerfDto::default(),
        )
        .is_err()
    );

}
