use super::*;

fn diagnostics(sequence: u64, sent: u32, scan: Option<u16>, flags: u32) -> InputDiagnostics {

    serde_json::from_value(serde_json::json!({
        "events": [{
            "sequence": sequence,
            "owner_sequence": sequence,
            "started_at_ms": 1_000,
            "completed_at_ms": 1_000,
            "elapsed_us": 0,
            "requested": 1,
            "sent": sent,
            "actions": [{ "scan": scan, "flags": flags }]
        }],
        "dropped": 0,
        "ownership_known": false,
        "keyboard_scan": null,
        "mouse_held": false
    }))
    .unwrap()

}

fn matrix() -> Mat4 {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.1;
    matrix.data[2] = 0.03;
    matrix.data[5] = 0.1;
    matrix.data[6] = 0.02;
    matrix.data[10] = 0.1;
    matrix.data[15] = 1.0;
    matrix

}

fn tracked_telemetry(distance: f32, tti_ms: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        snapshot_consistent: true,
        local_target: true,
        pass_phase: "armed".to_string(),
        distance: Some(distance),
        closing_speed: Some(100.0),
        conservative_tti_ms: Some(tti_ms),
        required_lead_ms: Some(50.0),
        send_deadline_ms: Some(100.0),
        hard_trigger_distance: Some(11.0),
        ..Default::default()
    }

}

#[test]
fn only_submitted_down_edges_create_a_pulse() {

    let mut visualizer = ParryVisualizer::default();
    let mut first = diagnostics(1, 0, Some(0x21), 0);
    first.events.extend(diagnostics(2, 1, Some(0x21), KEYEVENTF_KEYUP.0).events);
    visualizer.observe(&first);
    assert!(visualizer.pulse.is_none());
    visualizer.observe(&diagnostics(3, 1, Some(0x21), 0));
    assert_eq!(
        visualizer.pulse.map(|pulse| pulse.device),
        Some(InputDevice::Keyboard)
    );

}

#[test]
fn pulse_draws_at_the_local_player_and_expires() {

    let mut visualizer = ParryVisualizer::default();
    visualizer.observe(&diagnostics(1, 1, None, MOUSEEVENTF_LEFTDOWN.0));
    let mut commands = Vec::new();
    let bounds = WindowBounds { x: 0, y: 0, width: 1_920, height: 1_080 };
    visualizer.draw(&mut commands, Vec3::default(), matrix(), bounds, &BallTelemetryDto::default(), 1_050);
    assert_eq!(commands.len(), ring_segments * ring_planes.len() * 2);
    assert!(
        commands
            .iter()
            .all(|command| matches!(command, DrawCommand::Line { .. }))
    );
    commands.clear();
    visualizer.draw(&mut commands, Vec3::default(), matrix(), bounds, &BallTelemetryDto::default(), 2_000);
    assert!(commands.is_empty());
    assert!(visualizer.pulse.is_none());

}

#[test]
fn countdown_sphere_contracts_toward_the_send_deadline() {

    let telemetry = tracked_telemetry(30.0, 500.0);
    let far = countdown_progress(&telemetry).unwrap();
    let near_telemetry = tracked_telemetry(18.0, 120.0);
    let near = countdown_progress(&near_telemetry).unwrap();
    assert!(far < near);
    assert!((near - (1.0 - 20.0 / 900.0)).abs() < 0.01);
    assert_eq!(deadline_radius(&telemetry), Some(16.0));
    assert_eq!(
        countdown_radius(&telemetry, CountdownState::Waiting),
        Some(24.0)
    );
    assert_eq!(
        countdown_radius(&near_telemetry, CountdownState::Waiting),
        Some(16.0)
    );

}

#[test]
fn waiting_sphere_never_claims_the_ball_has_entered() {

    let telemetry = tracked_telemetry(12.0, 500.0);
    let radius = countdown_radius(&telemetry, CountdownState::Waiting).unwrap();
    assert!(radius < telemetry.distance.unwrap());
    assert_eq!(radius, 10.0);

}

#[test]
fn reached_deadline_only_turns_ready_after_the_engine_accepts_it() {

    let mut telemetry = tracked_telemetry(12.0, 80.0);
    telemetry.decision = "curve_hold".to_string();
    assert_eq!(countdown_state(&telemetry), Some(CountdownState::Held));
    assert!(
        countdown_radius(&telemetry, CountdownState::Held).unwrap() < telemetry.distance.unwrap()
    );

    telemetry.would_fire = true;
    telemetry.decision = "ready".to_string();
    assert_eq!(countdown_state(&telemetry), Some(CountdownState::Ready));
    assert!(
        countdown_radius(&telemetry, CountdownState::Ready).unwrap() >= telemetry.distance.unwrap()
    );

}

#[test]
fn inactive_or_ability_owned_parry_has_no_countdown() {

    let mut telemetry = tracked_telemetry(12.0, 80.0);
    telemetry.decision = "disabled".to_string();
    assert_eq!(countdown_state(&telemetry), None);

    telemetry.decision = "tracking".to_string();
    telemetry.ability_takeover_active = true;
    assert_eq!(countdown_state(&telemetry), None);

}

#[test]
fn countdown_renders_three_world_space_rings() {

    let bounds = WindowBounds { x: 0, y: 0, width: 1_920, height: 1_080 };
    let telemetry = tracked_telemetry(30.0, 500.0);
    let mut visualizer = ParryVisualizer::default();
    let mut commands = Vec::new();
    visualizer.draw(&mut commands, Vec3::default(), matrix(), bounds, &telemetry, 1_000);

    assert_eq!(commands.len(), ring_segments * ring_planes.len() * 2);
    assert!(
        commands
            .iter()
            .all(|command| matches!(command, DrawCommand::Line { .. }))
    );

}
