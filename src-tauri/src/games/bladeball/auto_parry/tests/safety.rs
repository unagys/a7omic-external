#[test]
fn geometry_latch_requires_three_valid_and_two_invalid_reads() {
    let mut latch = GeometryLatch::default();
    latch.update(true);
    latch.update(true);
    assert!(!latch.obb_active);
    latch.update(true);
    assert!(latch.obb_active);
    latch.update(false);
    assert!(latch.obb_active);
    latch.update(false);
    assert!(!latch.obb_active);
}

#[test]
fn input_failure_locks_only_the_current_generation() {
    let mut engine = AutoParryEngine {
        pass_generation: 3,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let telemetry = engine.fail_generation(BallTelemetryDto::default(), "failed".to_string());
    assert_eq!(telemetry.decision, "input_error");
    assert_eq!(engine.fired_generation, Some(3));
    engine.pass_generation = 4;
    engine.reset_generation();
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn suppressed_intent_stays_consumed_without_claiming_an_input() {
    let mut engine = AutoParryEngine {
        pass_generation: 4,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto::default();
    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    let _ = engine.queue_intent(telemetry);
    engine.suppress_intent();

    let mut repeated = BallTelemetryDto::default();
    assert!(!engine.prepare_generation(&mut repeated, &settings, false));
    assert_eq!(repeated.decision, "suppressed");
    assert_eq!(engine.fired_generation, Some(4));
}

#[test]
fn deferred_intent_can_fire_after_focus_returns() {
    let mut engine = AutoParryEngine {
        pass_generation: 5,
        pass_phase: PassPhase::Armed,
        intent_ready: true,
        ..Default::default()
    };

    engine.defer_intent();

    assert!(!engine.has_intent());
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
}

#[test]
fn busy_key_does_not_consume_the_physical_generation() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 6,
        pass_phase: PassPhase::Armed,
        intent_ready: true,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let mut input = FakeInput {
        sent: Some(0),
        ..Default::default()
    };

    let busy = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &settings,
        FeatureActivity::default(),
        &mut input,
        now,
    );

    assert_eq!(busy.decision, "input_busy");
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn ball_loss_never_rearms_the_same_address_without_physical_proof() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        tracked_ball: Some(0x1234),
        pass_generation: 9,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(9),
        ball_missing_since: Some(now),
        ..Default::default()
    };
    engine.sync_ball(0x1234, now + Duration::from_millis(10));
    assert_eq!(engine.pass_generation, 9);
    assert_eq!(engine.fired_generation, Some(9));

    engine.ball_missing_since = Some(now);
    engine.sync_ball(0x1234, now + Duration::from_millis(81));
    assert_eq!(engine.pass_generation, 9);
    assert_eq!(engine.fired_generation, Some(9));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
}

#[test]
fn character_replacement_resets_the_committed_generation() {
    let mut engine = AutoParryEngine {
        tracked_player_model: Some(0x1000),
        tracked_ball: Some(0x2000),
        pass_generation: 9,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(9),
        ..Default::default()
    };

    engine.sync_player(0x3000);

    assert_eq!(engine.tracked_player_model, Some(0x3000));
    assert_eq!(engine.tracked_ball, None);
    assert_eq!(engine.pass_phase, PassPhase::Searching);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn dispatch_context_requires_the_same_character_ball_and_target() {
    let player = PlayerState {
        name: "local".to_string(),
        model: 0x1000,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: None,
        collider_rotation: None,
        fallback_radius: 6.0,
    };
    let ball = BallState {
        address: 0x2000,
        name: "realBall".to_string(),
        target: "local".to_string(),
        position: Vec3::default(),
        reported_velocity: Vec3::default(),
        reported_velocity_valid: false,
        command_velocity: None,
        radius: 1.5,
        snapshot_consistent: true,
    };
    let ball_id = format!("{:016x}", ball.address);

    assert!(dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(0x3000),
        &player,
        &ball,
    ));
    assert!(!dispatch_context_matches(
        Some("0000000000003000"),
        Some(player.model),
        &player,
        &ball,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &BallState {
            target: "other".to_string(),
            ..ball
        },
    ));
}

#[test]
fn primitive_rotation_offset_reads_a_matrix() {
    let process = FakeProcess::default();
    let part = 0x1000;
    let primitive = 0x2000;
    let rotation = Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    process.set(part + offsets::base_part::PRIMITIVE, primitive);
    process.set(primitive + offsets::primitive::ROTATION, rotation);
    assert_eq!(
        Instance::new(&process, part).rotation().unwrap(),
        Some(rotation)
    );
}

#[test]
fn reads_zoomies_vector_velocity_from_the_current_layout() {
    let process = FakeProcess::default();
    let linear_velocity = 0x4000;
    let expected = Vec3 {
        x: -33.78,
        y: -327.69,
        z: 70.74,
    };
    process.set(
        linear_velocity + offsets::linear_velocity::VECTOR_VELOCITY,
        expected,
    );

    assert_eq!(
        read_command_velocity(&process, linear_velocity),
        Some(expected)
    );
}
use super::*;
