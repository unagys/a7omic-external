use super::*;

fn observation(now: Instant, ball_x: f32, target: &'static str, active: bool) -> DribbleObservation<'static> {

    DribbleObservation {
        scope: DribbleScope {
            local_model: 0x1000,
            ball_address: 0x2000,
            ball_generation: 1,
        },
        observed_at: now,
        ball_position: Vec3 { x: ball_x, y: 0.0, z: 0.0 },
        measured_velocity: None,
        local_position: Vec3::default(),
        target: Some(target),
        local_target: target == "local",
        snapshot_consistent: true,
        partial_read: false,
        discontinuity: false,
        input_allowed: true,
        ability_key_down: false,
        ability_state_known: true,
        ability_ready: !active,
        ability_active: active,
        ability_name: Some("Fracture"),
    }

}

fn config() -> DribbleConfig {

    DribbleConfig {
        support_mode: DribbleSupportMode::HeuristicOnly,
        ..Default::default()
    }

}

#[test]
fn fracture_holds_through_target_handoff_and_return() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let mut pressed = observation(start, 10.0, "local", false);
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, config()).hold_parry);
    assert!(reducer.update(observation(start + Duration::from_millis(10), 10.1, "local", true), config()).hold_parry);

    for (millis, ball_x, target) in [(20, 12.0, "opponent"), (30, 14.0, "opponent"), (40, 10.0, "local")] {

        let mut sample = observation(start + Duration::from_millis(millis), ball_x, target, true);
        sample.scope.ball_generation = 2;
        let assessment = reducer.update(sample, config());
        assert!(assessment.hold_parry, "fracture released at {millis} ms");
        assert!(!assessment.return_ready);

        let mut telemetry = BallTelemetryDto::default();
        assessment.apply(&mut telemetry);
        assert!(telemetry.ability_takeover_active);

    }

    let released = reducer.update(observation(start + Duration::from_millis(50), 9.0, "local", false), config());
    assert!(!released.hold_parry);

}

#[test]
fn fracture_does_not_release_on_a_local_threat_during_activation() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let mut pressed = observation(start, 20.0, "local", false);
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, config()).hold_parry);
    assert!(reducer.update(observation(start + Duration::from_millis(10), 19.0, "local", true), config()).hold_parry);

    for millis in [100, 200, 300] {

        let assessment = reducer.update(
            observation(start + Duration::from_millis(millis), 20.0 - millis as f32 * 0.05, "local", true),
            config(),
        );
        assert!(assessment.hold_parry, "fracture released at {millis} ms");
        assert!(!assessment.return_ready);

    }

}

#[test]
fn fracture_hold_keeps_lifecycle_and_timeout_release() {

    for release in 0..4 {

        let mut reducer = DribbleReducer::default();
        let start = Instant::now();
        let mut pressed = observation(start, 10.0, "local", false);
        pressed.ability_key_down = true;
        assert!(reducer.update(pressed, config()).hold_parry);
        assert!(reducer.update(observation(start + Duration::from_millis(10), 10.1, "local", true), config()).hold_parry);

        let mut sample = observation(start + Duration::from_millis(20), 10.2, "local", true);
        match release {

            0 => sample.input_allowed = false,
            1 => sample.scope.local_model = 0x3000,
            2 => sample.ability_name = Some("Dash"),
            _ => sample.observed_at = start + Duration::from_secs(4),

        }
        assert!(!reducer.update(sample, config()).hold_parry, "stale fracture hold: {release}");

    }

}

#[test]
fn other_self_deflect_abilities_still_release_on_handoff() {

    for name in ["Raging Deflection", "Rapture", "Ninja Dash", "Flash Counter"] {

        let mut reducer = DribbleReducer::default();
        let start = Instant::now();
        let mut pressed = observation(start, 10.0, "local", false);
        pressed.ability_name = Some(name);
        pressed.ability_key_down = true;
        assert!(reducer.update(pressed, config()).hold_parry);

        let mut accepted = observation(start + Duration::from_millis(10), 10.1, "local", true);
        accepted.ability_name = Some(name);
        assert!(reducer.update(accepted, config()).hold_parry);

        let mut outbound = observation(start + Duration::from_millis(20), 12.0, "opponent", true);
        outbound.ability_name = Some(name);
        assert!(!reducer.update(outbound, config()).hold_parry, "{name}");

    }

}
