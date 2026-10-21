use super::*;

#[test]
fn slow_close_handoff_uses_the_new_command_before_visual_motion_turns() {

    check_slow_close_handoff(None, false);

}

#[test]
fn slow_close_first_target_uses_the_command_without_a_previous_input() {

    check_slow_close_handoff(Some(6), false);

}

#[test]
fn slow_close_handoff_uses_the_selected_window_before_contact() {

    check_slow_close_handoff(None, true);
    check_slow_close_handoff(Some(6), true);

}

#[test]
fn slow_close_handoff_keeps_unconfirmed_stale_and_outward_curves_held() {

    for before_contact in [false, true] {
        for invalid in 0..6 {
            check_slow_close_handoff(Some(invalid), before_contact);
        }
    }

}

fn check_slow_close_handoff(invalid: Option<u8>, before_contact: bool) {

    let now = Instant::now();
    let relative = Vec3 { x: -2.895_904_5, y: -5.566_471, z: 1.619_873 };
    let relative = if before_contact { scale(relative, 2.0) } else { relative };
    let reported = Vec3 { x: -94.104_45, y: -10.515_62, z: 38.716_763 };
    let command = Vec3 { x: 64.324_52, y: 7.610_291, z: -29.495_71 };
    let mut ball = BallState {
        address: 1,
        name: "ball".into(),
        target: "local".into(),
        from: Some("opponent".into()),
        position: relative,
        reported_velocity: reported,
        reported_velocity_valid: true,
        command_velocity: Some(command),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let player = PlayerState {
        name: "local".into(),
        model: 2,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: Some(Vec3 { x: 5.5, y: 5.5, z: 4.5 }),
        collider_rotation: Some(Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }),
        fallback_radius: 3.0,
    };
    let settings = AutoParrySettings { multiplier_timing: true, accuracy: 1.5, ..Default::default() };
    let mut activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        closest_player_distance: Some(12.921_792),
        ..Default::default()
    };
    let mut engine = AutoParryEngine {
        pass_phase: PassPhase::Armed,
        return_confirmed: true,
        last_action_at: Some(now - Duration::from_millis(100)),
        contact_armed: true,
        geometry_latch: GeometryLatch { obb_active: true, ..Default::default() },
        ..Default::default()
    };
    for age in [24, 16, 8, 0] {
        engine.motion.push(
            1,
            sub(relative, scale(reported, age as f32 / 1_000.0)),
            Vec3::default(),
            reported,
            now - Duration::from_millis(age),
        );
    }
    let mut estimate = engine.motion.estimate(now).unwrap();
    let mut curve = CurveResult {
        valid: true,
        rejected: true,
        dot: -0.957_735_3,
        velocity: Some(reported),
        ..Default::default()
    };
    let contact_ready = !before_contact;
    match invalid {

        Some(0) => engine.return_confirmed = false,
        Some(1) => ball.from = Some("local".into()),
        Some(2) => estimate.observation_age_ms = 40.0,
        Some(3) => curve.sample_age_ms = 30.0,
        Some(4) => ball.command_velocity = Some(scale(command, -1.0)),
        Some(5) => activity.closest_player_distance = Some(25.0),
        Some(6) => {

            engine.return_confirmed = false;
            engine.last_action_at = None;

        }
        _ => {}

    }
    let result = engine
        .tick_estimate(EstimateTickContext {
            telemetry: BallTelemetryDto {
                local_target: true,
                local_alive: true,
                real_ball: true,
                snapshot_consistent: true,
                curve_rejected: true,
                ..Default::default()
            },
            ball: &ball,
            player: &player,
            estimate,
            command_relative: relative,
            command_projected: false,
            current_distance: length(relative),
            source_distance_multiplier: 1.0,
            settings: &settings,
            activity,
            now,
            ping_ms: Some(15.0),
            game_fps: Some(320.0),
            contact_ready,
            source_curve: curve,
            source_ready: false,
            source_inbound: false,
            source_trigger_distance: 20.0,
            contact_radius: 12.1,
            command_speed: length(command),
        })
        .unwrap();
    if invalid.is_some_and(|invalid| invalid < 6) {

        assert!(!engine.has_intent(), "case={invalid:?}: {result:?}");
        assert_ne!(result.curve_override_reason.as_deref(), Some("close_target_command"));
        return;

    }
    assert!(engine.has_intent(), "{result:?}");
    if before_contact {
        assert!(!result.current_contact, "{result:?}");
    }
    assert_eq!(result.curve_override_reason.as_deref(), Some("close_target_command"));
    assert_eq!(result.curve_hold, Some(false));
    let mut input = crate::games::bladeball::auto_parry::tests::FakeInput::default();
    let sent = engine.dispatch_ready(result, &settings, activity, &mut input, now);
    engine.dispatch_ready(sent, &settings, activity, &mut input, now);
    assert_eq!(input.parries, 1);

}

#[test]
fn close_curve_queues_before_contact_and_dispatches_once() {

    for external2_mode in [false, true] {
        for closing_speed in [60.0, 180.0] {

            let now = Instant::now();
            let relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
            let velocity = Vec3 { x: -closing_speed, y: 0.0, z: closing_speed / 0.75 };
            let ball = BallState {
                address: 1,
                name: "ball".into(),
                target: "local".into(),
                from: Some("opponent".into()),
                position: relative,
                reported_velocity: velocity,
                reported_velocity_valid: true,
                command_velocity: None,
                radius: 1.0,
                snapshot_consistent: true,
            };
            let player = PlayerState {
                name: "local".into(),
                model: 2,
                alive: true,
                position: Some(Vec3::default()),
                collider_size: None,
                collider_rotation: None,
                fallback_radius: 3.0,
            };
            let settings = AutoParrySettings {
                multiplier_timing: true,
                accuracy: 2.0,
                dot_protection: true,
                ..Default::default()
            };
            let activity = FeatureActivity {
                auto_parry: true,
                external2_mode,
                input_allowed: true,
                ..Default::default()
            };
            let mut engine = AutoParryEngine {
                pass_phase: PassPhase::Armed,
                contact_armed: true,
                ..Default::default()
            };
            engine.latency.begin_tick(now, 2.0);
            for age in [24, 16, 8, 0] {
                engine.motion.push(
                    1,
                    sub(relative, scale(velocity, age as f32 / 1_000.0)),
                    Vec3::default(),
                    velocity,
                    now - Duration::from_millis(age),
                );
            }
            let estimate = engine.motion.estimate(now).unwrap();
            let result = engine
                .tick_estimate(EstimateTickContext {
                    telemetry: BallTelemetryDto {
                        local_target: true,
                        local_alive: true,
                        real_ball: true,
                        snapshot_consistent: true,
                        curve_rejected: true,
                        ..Default::default()
                    },
                    ball: &ball,
                    player: &player,
                    estimate,
                    command_relative: relative,
                    command_projected: false,
                    current_distance: 10.0,
                    source_distance_multiplier: 1.0,
                    settings: &settings,
                    activity,
                    now,
                    ping_ms: Some(100.0),
                    game_fps: Some(120.0),
                    contact_ready: false,
                    source_curve: CurveResult {
                        curved: true,
                        rejected: true,
                        valid: true,
                        dot: 0.60,
                        velocity: Some(velocity),
                        ..Default::default()
                    },
                    source_ready: true,
                    source_inbound: true,
                    source_trigger_distance: 30.0,
                    contact_radius: 8.0,
                    command_speed: 0.0,
                })
                .unwrap();
            assert!(!result.current_contact, "{result:?}");
            assert_eq!(result.curve_hold, Some(false), "{result:?}");
            assert!(engine.has_intent(), "mode={external2_mode}, speed={closing_speed}: {result:?}");
            let mut input = crate::games::bladeball::auto_parry::tests::FakeInput::default();
            let sent = engine.dispatch_ready(result, &settings, activity, &mut input, now);
            assert_eq!(sent.decision, if external2_mode { "input_unconfirmed" } else { "fired" }, "{sent:?}");
            assert_eq!(sent.input_ack_state, "input_unconfirmed");
            let repeated = engine.dispatch_ready(sent, &settings, activity, &mut input, now);
            assert_eq!(repeated.decision, "duplicate_generation");
            assert_eq!(input.parries, 1);

        }
    }

}

#[test]
fn normal_return_does_not_spend_parry_on_the_captured_outbound_leg() {

    let now = Instant::now();
    let relative = Vec3 { x: -46.32898, y: -1.6087723, z: 71.11165 };
    let observed = Vec3 { x: -137.38777, y: 22.479893, z: 503.60947 };
    let reported = Vec3 { x: -88.23071, y: -26.130661, z: 315.61844 };
    let command = Vec3 { x: 143.39964, y: 76.8304, z: -398.95383 };
    for multiplier in [1.5, 1.6056209, 2.0] {

        let mut tracker = MotionTracker::default();
        for age in [32, 16, 0] {
            tracker.push(
                1,
                sub(relative, scale(observed, age as f32 / 1_000.0)),
                Vec3::default(),
                reported,
                now - Duration::from_millis(age),
            );
        }
        let estimate = tracker.estimate(now).unwrap();
        let ball = BallState {
            address: 1,
            name: "ball".to_string(),
            target: "local".to_string(),
            from: Some("other".to_string()),
            position: relative,
            reported_velocity: reported,
            reported_velocity_valid: true,
            command_velocity: Some(command),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let player = PlayerState {
            name: "local".to_string(),
            model: 2,
            alive: true,
            position: Some(Vec3::default()),
            collider_size: None,
            collider_rotation: None,
            fallback_radius: 3.0,
        };
        let mut engine = AutoParryEngine {
            pass_phase: PassPhase::Armed,
            return_confirmed: true,
            contact_armed: true,
            humanizer_multiplier: Some(multiplier),
            ..Default::default()
        };
        let settings = AutoParrySettings {
            multiplier_timing: true,
            dot_protection: true,
            ..Default::default()
        };
        let source_curve = CurveResult {
            valid: true,
            rejected: true,
            dot: -0.9501294,
            velocity: Some(observed),
            ..Default::default()
        };
        let result = engine
            .tick_estimate(EstimateTickContext {
                telemetry: BallTelemetryDto {
                    local_target: true,
                    local_alive: true,
                    snapshot_consistent: true,
                    ..Default::default()
                },
                ball: &ball,
                player: &player,
                estimate,
                command_relative: relative,
                command_projected: false,
                current_distance: length(relative),
                source_distance_multiplier: 1.0,
                settings: &settings,
                activity: FeatureActivity {
                    auto_parry: true,
                    external2_mode: true,
                    input_allowed: true,
                    humanizer: true,
                    ..Default::default()
                },
                now,
                ping_ms: Some(15.0),
                game_fps: Some(235.0),
                contact_ready: false,
                source_curve,
                source_ready: false,
                source_inbound: false,
                source_trigger_distance: 30.0,
                contact_radius: 8.0,
                command_speed: length(command),
            })
            .unwrap();
        assert!(!engine.has_intent(), "multiplier={multiplier}: {result:?}");
        assert_eq!(result.physical_turn_hold, Some(true));
        assert_eq!(result.decision, "awaiting_physical_turn");
        assert!(!result.current_contact);

    }

}

#[test]
fn confirmed_curve_uses_its_selected_window_before_the_straight_ray() {

    let relative = Vec3 { x: 21.669708, y: 31.98741, z: -18.103958 };
    let observed = Vec3 { x: 121.72939, y: -210.46396, z: -44.374928 };
    let command = Vec3 { x: -461.92816, y: -14.907343, z: 103.89755 };
    let now = Instant::now();
    for invalid in 0..10 {

        let mut tracker = MotionTracker::default();
        for age in [32, 16, 0] {
            tracker.push(
                1,
                sub(relative, scale(observed, age as f32 / 1_000.0)),
                Vec3::default(),
                observed,
                now - Duration::from_millis(age),
            );
        }
        let mut motion = tracker.estimate(now).unwrap();
        let mut curve = CurveResult {
            valid: true,
            curved: true,
            rejected: true,
            dot: 0.30588382,
            ..Default::default()
        };
        let mut urgency = CurveUrgency {
            target_valid: true,
            snapshot_consistent: true,
            distinct_segments: 3,
            observation_age_ms: 0.0,
            closing_speed: motion.latest.closing,
            latest_inbound: true,
            distance: length(relative),
            contact_radius: 8.0,
            conservative_tti: Some(0.14410474),
            send_deadline: 0.19704076,
        };
        let mut candidate = Some(command);
        match invalid {

            1 => urgency.target_valid = false,
            2 => urgency.snapshot_consistent = false,
            3 => motion.observation_age_ms = 36.0,
            4 => curve.sample_age_ms = 26.0,
            5 => motion.latest.distance_delta = 1.0,
            6 => motion.observed_ball_velocity = scale(observed, -1.0),
            7 => candidate = Some(scale(command, -1.0)),
            8 => urgency.conservative_tti = Some(0.198),
            9 => urgency.send_deadline = 0.140,
            _ => {}

        }
        assert_eq!(confirmed_curve_deadline(motion, curve, urgency, candidate), invalid == 0, "case {invalid}");

    }

}

#[test]
fn fresh_curve_ray_preserves_the_selected_deadline_before_contact() {

    for estimated in [false, true] {
        for multiplier in [0.5, 2.0] {

            let now = Instant::now();
            let relative = Vec3 { x: 24.0, y: 0.0, z: 0.0 };
            let velocity = Vec3 { x: -100.0, y: 0.0, z: 28.0 };
            let ball = BallState {
                address: 1,
                name: "ball".into(),
                target: "local".into(),
                from: Some("opponent".into()),
                position: relative,
                reported_velocity: velocity,
                reported_velocity_valid: true,
                command_velocity: None,
                radius: 1.5,
                snapshot_consistent: true,
            };
            let player = PlayerState {
                name: "local".into(),
                model: 2,
                alive: true,
                position: Some(Vec3::default()),
                collider_size: None,
                collider_rotation: None,
                fallback_radius: 6.0,
            };
            let settings = AutoParrySettings {
                multiplier_timing: true,
                dot_protection: true,
                ..Default::default()
            };
            let activity = FeatureActivity {
                auto_parry: true,
                external2_mode: true,
                humanizer: true,
                input_allowed: true,
                ..Default::default()
            };
            let mut curve = CurveTracker::default();
            curve.observe(CurveObservation {
                ball: 1,
                target: "local",
                relative,
                velocity: Some(Vec3 { x: -100.0, y: 0.0, z: 0.0 }),
                radius: 8.0,
                coherent: true,
                now: now - Duration::from_millis(16),
            });
            let source_curve = curve.observe(CurveObservation {
                ball: 1,
                target: "local",
                relative,
                velocity: Some(velocity),
                radius: 8.0,
                coherent: true,
                now,
            });
            assert!(source_curve.rejected && source_curve.valid);
            let telemetry = BallTelemetryDto {
                local_target: true,
                local_alive: true,
                snapshot_consistent: true,
                curve_rejected: true,
                ..Default::default()
            };
            let mut engine = AutoParryEngine {
                humanizer_multiplier: Some(multiplier),
                contact_armed: true,
                pass_phase: PassPhase::Armed,
                ..Default::default()
            };
            engine.latency.begin_tick(now, 2.0);
            let result = if estimated {

                for age in [32, 16, 0] {
                    engine.motion.push(
                        1,
                        Vec3 { x: 24.0 + age as f32 * 0.1, y: 0.0, z: -(age as f32) * 0.028 },
                        Vec3::default(),
                        velocity,
                        now - Duration::from_millis(age),
                    );
                }
                let estimate = engine.motion.estimate(now).unwrap();
                engine
                    .tick_estimate(EstimateTickContext {
                        telemetry,
                        ball: &ball,
                        player: &player,
                        estimate,
                        command_relative: relative,
                        command_projected: false,
                        current_distance: 24.0,
                        source_distance_multiplier: 1.0,
                        settings: &settings,
                        activity,
                        now,
                        ping_ms: Some(0.0),
                        game_fps: Some(240.0),
                        contact_ready: false,
                        source_curve,
                        source_ready: true,
                        source_inbound: true,
                        source_trigger_distance: 30.0,
                        contact_radius: 8.0,
                        command_speed: 0.0,
                    })
                    .unwrap()

            } else {
                engine
                    .tick_sparse(SparseTickContext {
                        telemetry,
                        ball: &ball,
                        player: &player,
                        command_relative: relative,
                        command_projected: false,
                        current_relative: relative,
                        current_distance: 24.0,
                        source_velocity: velocity,
                        source_velocity_valid: true,
                        source_speed: 100.0,
                        source_inbound: true,
                        settings: &settings,
                        activity,
                        now,
                        ping_ms: Some(0.0),
                        game_fps: Some(240.0),
                        contact_ready: false,
                        source_curve,
                        source_ready: true,
                        source_trigger_distance: 30.0,
                        observation_age_ms: 0.0,
                        clash_distance: 14.0,
                        command_speed: 0.0,
                    })
                    .unwrap()
            };
            assert!(!result.current_contact);
            assert_eq!(
                engine.has_intent(),
                multiplier == 2.0,
                "estimated={estimated}, multiplier={multiplier}: {result:?}"
            );

        }
    }

}

#[test]
fn curved_contact_uses_all_three_axes() {

    let relative = Vec3 { x: 20.0, y: 16.0, z: 10.0 };
    let x_only = Vec3 { x: -100.0, y: 0.0, z: 0.0 };
    assert!(curved_contact_time(relative, Some(x_only), None, 13.5, 0.8).is_none());

    let aimed = Vec3 { x: -100.0, y: -80.0, z: -50.0 };
    assert!(
        curved_contact_time(relative, Some(aimed), None, 13.5, 0.8)
            .is_some_and(|time| time > 0.100 && time < 0.200)
    );

}

#[test]
fn recorded_curve_gets_a_deadline_before_body_contact() {

    let relative = Vec3 { x: -6.6524353, y: -10.011335, z: 16.84637 };
    let command = Vec3 { x: 22.772978, y: 23.365383, z: -48.907032 };
    let player_velocity = Vec3 { x: -15.177335, y: 47.77185, z: 1.4175721 };
    let time = curved_contact_time(relative, Some(command), Some(sub(command, player_velocity)), 13.5, 0.38146877);
    assert!(time.is_some_and(|time| time > 0.180 && time < 0.194));

}
