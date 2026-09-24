use super::*;

fn sparse_curve(external2_mode: bool, dot_protection: bool) -> (AutoParryEngine, BallTelemetryDto) {
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 10.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.contact_armed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    process.set(
        0x8000 + offsets::primitive::assembly_linear_velocity(),
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 200.0,
        },
    );
    process.set(
        0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
        Vec3 {
            x: -800.0,
            y: 0.0,
            z: 0.0,
        },
    );
    let settings = AutoParrySettings {
        dot_protection,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode,
        ..Default::default()
    };
    let telemetry = engine
        .evaluate(
            &process,
            0x1000,
            0x2000,
            Some(50.0),
            Some(480.0),
            &settings,
            activity,
            2.0,
            now,
        )
        .unwrap();
    (engine, telemetry)
}

#[test]
fn sparse_sideways_ball_cannot_use_radius_or_command_alone_to_bypass_anti_curve() {
    for external2 in [false, true] {
        let (engine, telemetry) = sparse_curve(external2, true);
        assert_eq!(
            telemetry.decision, "curve_hold",
            "mode={external2}: {telemetry:?}"
        );
        assert!(telemetry.curve_rejected);
        assert!(!telemetry.curve_override);
        assert!(!engine.has_intent());
        assert!(telemetry.distance.unwrap() < telemetry.trigger_distance.unwrap());
    }
}

#[test]
fn disabling_dot_protection_removes_only_the_curve_gate_in_both_modes() {
    for external2 in [false, true] {
        let (engine, telemetry) = sparse_curve(external2, false);
        assert!(telemetry.curve_rejected);
        assert!(!telemetry.curve_override);
        assert!(engine.has_intent(), "mode={external2}: {telemetry:?}");
    }
}

#[test]
fn old_telemetry_without_curve_details_remains_readable() {
    let mut value = serde_json::to_value(BallTelemetryDto::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    for field in [
        "curve_dot",
        "curve_detected",
        "curve_rejected",
        "curve_override",
        "curve_turn_rate",
        "curve_sample_age_ms",
    ] {
        object.remove(field);
    }
    let telemetry: BallTelemetryDto = serde_json::from_value(value).unwrap();
    assert!(!telemetry.curve_rejected);
    assert_eq!(telemetry.curve_turn_rate, None);
}

#[test]
fn measured_curve_dot_does_not_replace_the_reported_dot_used_by_spam() {
    for external2_mode in [false, true] {
        let now = Instant::now();
        let (process, mut engine) = generation::return_fixture(now, 10.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        let reported = Vec3 {
            x: 0.0,
            y: 0.0,
            z: 200.0,
        };
        engine.motion.push(
            0x7000,
            Vec3 {
                x: 14.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3::default(),
            reported,
            now - Duration::from_millis(16),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            reported,
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(50.0),
                Some(480.0),
                &AutoParrySettings::default(),
                FeatureActivity {
                    auto_parry: true,
                    external2_mode,
                    ..Default::default()
                },
                2.0,
                now,
            )
            .unwrap();
        assert_eq!(telemetry.approach_dot, Some(0.0));
        assert!(
            telemetry.curve_dot.is_some_and(|dot| dot > 0.99),
            "{telemetry:?}"
        );
    }
}

#[test]
fn refine_slow_outward_motion_cannot_use_a_faster_homing_command() {
    let now = Instant::now();
    for returning in [false, true] {
        let (process, mut engine) = generation::return_fixture(now, 12.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        let outward = Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 {
                    x: 12.0 - age as f32 * 0.1,
                    y: 0.0,
                    z: 0.0,
                },
                Vec3::default(),
                outward,
                now - Duration::from_millis(age),
            );
        }
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            Vec3 {
                x: if returning { -400.0 } else { 100.0 },
                y: 0.0,
                z: 0.0,
            },
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            Vec3 {
                x: -400.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(480.0),
                &AutoParrySettings::default(),
                FeatureActivity {
                    auto_parry: true,
                    external2_mode: true,
                    input_allowed: true,
                    ..Default::default()
                },
                2.0,
                now,
            )
            .unwrap();
        assert_eq!(
            engine.has_intent(),
            returning,
            "returning={returning}: {telemetry:?}"
        );
        if !returning {
            assert_eq!(telemetry.decision, "curve_hold");
            assert!(!telemetry.curve_override);
        }
    }
}

#[test]
fn reported_return_uses_the_send_window_before_the_curve_sample_catches_up() {
    let now = Instant::now();
    for reported_inbound in [false, true] {
        let (process, mut engine) = generation::return_fixture(now, 55.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        let observed = Vec3 {
            x: 182.0,
            y: 0.0,
            z: 0.0,
        };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 {
                    x: 55.0 - observed.x * age as f32 / 1_000.0,
                    y: 0.0,
                    z: 0.0,
                },
                Vec3::default(),
                observed,
                now - Duration::from_millis(age),
            );
        }
        process.set(
            0x8000 + offsets::primitive::position(),
            Vec3 {
                x: 55.0,
                y: 0.0,
                z: 0.0,
            },
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            Vec3 {
                x: if reported_inbound { -236.0 } else { 236.0 },
                y: 0.0,
                z: 0.0,
            },
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            Vec3 {
                x: -399.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(480.0),
                &AutoParrySettings {
                    accuracy: 0.0,
                    humanizer_distance_min: 4,
                    humanizer_distance_max: 4,
                    ..Default::default()
                },
                FeatureActivity {
                    auto_parry: true,
                    external2_mode: true,
                    input_allowed: true,
                    humanizer: true,
                    ..Default::default()
                },
                2.0,
                now,
            )
            .unwrap();
        assert_eq!(engine.has_intent(), reported_inbound, "{telemetry:?}");
        if reported_inbound {
            assert!(telemetry.curve_override, "{telemetry:?}");
            assert!(telemetry.time_to_impact_ms.unwrap() <= telemetry.send_deadline_ms.unwrap());
        }
    }
}

#[test]
fn captured_outward_curves_wait_for_physical_return_before_dispatch() {
    #[derive(Deserialize)]
    struct Frame {
        relative_position: Vec3,
        observed_ball_velocity: Vec3,
        velocity: Vec3,
        command_velocity: Vec3,
    }

    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__outward_command.json")).unwrap();
    let now = Instant::now();
    for (index, frame) in frames.into_iter().enumerate() {
        let (process, mut engine) = generation::return_fixture(now, 20.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                sub(
                    frame.relative_position,
                    scale(frame.observed_ball_velocity, age as f32 / 1_000.0),
                ),
                Vec3::default(),
                frame.velocity,
                now - Duration::from_millis(age),
            );
        }
        process.set(
            0x8000 + offsets::primitive::position(),
            frame.relative_position,
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.velocity,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command_velocity,
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(480.0),
                &AutoParrySettings::default(),
                FeatureActivity {
                    auto_parry: true,
                    external2_mode: true,
                    input_allowed: true,
                    ..Default::default()
                },
                2.0,
                now,
            )
            .unwrap();
        assert!(!engine.has_intent(), "capture={index}: {telemetry:?}");
        assert_eq!(telemetry.decision, "awaiting_physical_turn");
    }
}
