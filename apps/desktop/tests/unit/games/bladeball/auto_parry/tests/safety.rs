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
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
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
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let mut input = FakeInput { sent: Some(0), ..Default::default() };

    let busy =
        engine.dispatch_ready(BallTelemetryDto::default(), &settings, FeatureActivity::default(), &mut input, now);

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
        from: None,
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
        false,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(0x3000),
        &player,
        &ball,
        false,
    ));
    assert!(!dispatch_context_matches(
        Some("0000000000003000"),
        Some(player.model),
        &player,
        &ball,
        false,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &BallState {
            target: "other".to_string(),
            ..ball
        },
        false,
    ));

}

#[test]
fn close_preclick_revalidation_accepts_departure_but_rejects_changed_context() {

    let player = PlayerState {
        name: "local".into(),
        model: 0x1000,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: None,
        collider_rotation: None,
        fallback_radius: 6.0,
    };
    let ball = BallState {
        address: 0x2000,
        name: "realBall".into(),
        target: "opponent".into(),
        from: Some("local".into()),
        position: Vec3 { x: 2.8777099, y: 0.0, z: 0.0 },
        reported_velocity: Vec3 { x: 500.0, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 300.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let ball_id = format!("{:016x}", ball.address);
    let mut outgoing = ball.clone();
    outgoing.position.x = 12.0;
    outgoing.command_velocity.as_mut().unwrap().x = 500.0;
    let outbound = PreclickContext {
        target: "opponent",
        opponent_position: Some(Vec3 { x: 25.0, y: 0.0, z: 0.0 }),
        minimum_speed: 250.0,
        max_distance: 30.0,
        max_opponent_distance: 30.0,
        opponent_distance: 25.0,
        window_ms: 90.0,
        pair_preclick: false,
        turn_age_ms: 22.0,
        repeat: false,
    };
    assert!(preclick_dispatch_context_matches(
        Some(&ball_id), Some(player.model), &player, &outgoing, outbound,
    ));
    outgoing.target = player.name.clone();
    outgoing.from = Some("opponent".into());
    assert!(preclick_dispatch_context_matches(
        Some(&ball_id), Some(player.model), &player, &outgoing, outbound,
    ));
    outgoing.from = None;
    assert!(!preclick_dispatch_context_matches(
        Some(&ball_id), Some(player.model), &player, &outgoing, outbound,
    ));
    outgoing.target = "opponent".into();
    outgoing.from = Some(player.name.clone());
    outgoing.position.x = 1.0;
    assert!(!preclick_dispatch_context_matches(
        Some(&ball_id), Some(player.model), &player, &outgoing, outbound,
    ));
    outgoing.position.x = 12.0;
    outgoing.command_velocity.as_mut().unwrap().x = -500.0;
    assert!(!preclick_dispatch_context_matches(
        Some(&ball_id), Some(player.model), &player, &outgoing, outbound,
    ));
    for case in 0..38 {

        let mut current_ball = ball.clone();
        let mut current_player = player.clone();
        let mut context = PreclickContext {
            target: "opponent",
            opponent_position: None,
            minimum_speed: 250.0,
            max_distance: 8.0,
            max_opponent_distance: 8.0,
            opponent_distance: 2.0,
            window_ms: 48.0,
            pair_preclick: false,
            turn_age_ms: 0.0,
            repeat: false,
        };
        match case {

            1 => current_ball.target = "unrelated".into(),
            2 => current_ball.from = Some("unrelated".into()),
            3 => current_ball.address = 0x3000,
            4 => current_player.model = 0x4000,
            5 => current_player.alive = false,
            6 => current_ball.snapshot_consistent = false,
            7 => current_ball.position.x = 20.0,
            8 => context.max_distance = 1.0,
            9 => {
                current_ball.command_velocity = Some(Vec3 {
                    x: 5.0,
                    y: 0.0,
                    z: 0.0,
                })
            }
            10 => context.window_ms = 0.0,
            11 => context.opponent_distance = f32::NAN,
            12 => {

                current_ball.target = "local".into();
                current_ball.from = Some("opponent".into());

            }
            13 => context.max_opponent_distance = 1.0,
            14..=16 => {

                current_ball.position.x = 19.880959;
                current_ball.command_velocity.as_mut().unwrap().x = 429.92285;
                context.max_distance = 30.0;
                context.max_opponent_distance = 15.0;
                context.opponent_distance = 0.48021206;
                if case == 15 {
                    current_ball.position.x = 21.0;
                } else if case == 16 {
                    context.max_distance = 19.0;
                }

            }
            17..=20 => {

                current_ball.position.x = 19.880959;
                current_ball.command_velocity.as_mut().unwrap().x = 72.99664;
                context.max_distance = 30.0;
                context.max_opponent_distance = 8.0;
                context.opponent_distance = 0.48021206;
                context.pair_preclick = true;
                match case {

                    18 => context.pair_preclick = false,
                    19 => context.opponent_distance = 9.0,
                    20 => context.max_distance = 19.0,
                    _ => {}

                }

            }
            21..=25 => {

                current_ball.position.x = 2.1544185;
                current_ball.command_velocity.as_mut().unwrap().x = 72.864174;
                current_ball.reported_velocity.x = 72.864174;
                context.opponent_distance = 2.1036425;
                context.pair_preclick = true;
                context.turn_age_ms = 11.0;
                match case {

                    22 => context.turn_age_ms = 0.0,
                    23 => context.turn_age_ms = f32::NAN,
                    24 => context.turn_age_ms = 49.0,
                    25 => context.pair_preclick = false,
                    _ => {}

                }

            }
            26..=35 => {

                context.repeat = true;
                context.window_ms = 120.0;
                context.turn_age_ms = 35.0;
                current_ball.command_velocity = None;
                current_ball.reported_velocity_valid = false;
                match case {

                    27 => {

                        current_ball.target = "local".into();
                        current_ball.from = Some("opponent".into());

                    }
                    28 => {

                        current_ball.target = "local".into();
                        current_ball.from = Some("unrelated".into());

                    }
                    29 => current_ball.position.x = 9.0,
                    30 => context.opponent_distance = 9.0,
                    31 => context.turn_age_ms = 121.0,
                    32 => current_ball.snapshot_consistent = false,
                    33 => context.turn_age_ms = f32::NAN,
                    34 => current_player.alive = false,
                    35 => current_ball.address = 0x3000,
                    _ => {}

                }

            }
            36 => current_ball.reported_velocity.x = 20.0,
            37 => {

                current_ball.position.x = 0.1;
                current_ball.command_velocity.as_mut().unwrap().x = 86.26907;
                current_ball.reported_velocity.x = 278.0;

            }
            _ => {}

        }
        assert_eq!(
            preclick_dispatch_context_matches(
                Some(&ball_id),
                Some(player.model),
                &current_player,
                &current_ball,
                context,
            ),
            matches!(case, 0 | 12 | 14 | 26 | 27),
            "case {case}"
        );

    }

}

#[test]
fn predictive_dispatch_still_requires_fresh_inbound_contact_geometry() {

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
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: Vec3 { x: 4.0, y: 0.0, z: 0.0 },
        reported_velocity: Vec3 { x: -100.0, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 100.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let ball_id = format!("{:016x}", ball.address);
    assert!(dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        true,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        false,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &BallState {
            position: Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            },
            reported_velocity: Vec3 {
                x: 100.0,
                y: 0.0,
                z: 0.0,
            },
            ..ball
        },
        true,
    ));

}

#[test]
fn captured_outbound_contact_waits_for_fresh_inbound_revalidation() {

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
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: Vec3 { x: 1.426_452_6, y: -0.211_210_25, z: -1.047_202 },
        reported_velocity: Vec3 { x: 51.538_63, y: 1.844_508_8, z: -18.496_479 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: -3.094_928_5, y: -5.382_665_6, z: 1.134_377_7 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let ball_id = format!("{:016x}", ball.address);

    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        true,
    ));
    let inbound = BallState {
        position: Vec3 { x: 2.718_444_8, y: -0.287_158_97, z: -1.481_353_2 },
        reported_velocity: Vec3 { x: -11.659_374, y: -1.536_865_2, z: 6.538_605_7 },
        ..ball
    };
    assert!(dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &inbound,
        true,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &inbound,
        false,
    ));
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &BallState {
            reported_velocity_valid: false,
            ..inbound
        },
        true,
    ));

}

#[test]
fn predictive_revalidation_uses_fresh_observed_motion_when_reported_turn_lags() {

    let relative = Vec3 { x: 23.89064, y: -2.0402794, z: 7.626938 };
    let observed = Vec3 { x: -349.4891, y: 27.689993, z: -114.303734 };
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
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: relative,
        reported_velocity: Vec3 { x: -26.566116, y: -88.92827, z: -65.59125 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 386.25748, y: -12.65694, z: 137.18253 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let ball_id = format!("{:016x}", ball.address);
    let mut motion = external2_state::estimate(observed, 367.0, -9.5, 0.020);
    motion.relative = relative;
    assert!(!dispatch_context_matches(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        true,
    ));
    assert!(dispatch_context_matches_with_observed(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        true,
        Some(motion),
    ));
    motion.observation_age_ms = 81.0;
    assert!(!dispatch_context_matches_with_observed(
        Some(&ball_id),
        Some(player.model),
        &player,
        &ball,
        true,
        Some(motion),
    ));

}

#[test]
fn primitive_rotation_offset_reads_a_matrix() {

    let process = FakeProcess::default();
    let part = 0x1000;
    let primitive = 0x2000;
    let rotation = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
    process.set(part + offsets::base_part::primitive(), primitive);
    process.set(primitive + offsets::primitive::rotation(), rotation);
    assert_eq!(
        Instance::new(&process, part).rotation().unwrap(),
        Some(rotation)
    );

}

#[test]
fn reads_zoomies_vector_velocity_from_the_current_layout() {

    let process = FakeProcess::default();
    let linear_velocity = 0x4000;
    let expected = Vec3 { x: -33.78, y: -327.69, z: 70.74 };
    process.set(linear_velocity + offsets::linear_velocity::vector_velocity(), expected);

    assert_eq!(
        read_command_velocity(&process, linear_velocity),
        Some(expected)
    );

}
use super::*;
