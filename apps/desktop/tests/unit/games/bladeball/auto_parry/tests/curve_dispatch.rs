use super::*;

#[test]
fn sparse_straight_return_advances_deadline_on_duplicate_samples() {

    for (age_ms, turns_away, expected) in [(60, false, true), (81, false, false), (60, true, false)] {

        let now = Instant::now();
        let (process, mut engine) = generation::return_fixture(now, 64.747574, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.fired_generation = None;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        process.set(0x7000 + 0x38, 0xd000_usize);
        process.set(0xd000, 0xd100_usize);
        process.set(0xd008, 0xd110_usize);
        process.set(0xd100, 0xd200_usize);
        process.set(0xd200, 0xa000_usize);
        process.set(0xd208, 0xa058_usize);
        process.set(0xa000, 0xe000_usize);
        process.set(0xe008, *b"target");
        process.set(0xe008 + offsets::misc::string_length(), 6_u64);
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -195.48817, y: 0.0, z: 0.0 });
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: 0.0, y: 159.26463, z: 0.0 });
        let settings = AutoParrySettings {
            accuracy: 1.7623651,
            multiplier_timing: true,
            dot_protection: true,
            ..Default::default()
        };
        let activity = FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            input_allowed: true,
            ..Default::default()
        };
        let first = engine
            .evaluate(&process, 0x1000, 0x2000, Some(33.0), Some(60.0), &settings, activity, 2.0, now)
            .unwrap();
        assert!(!engine.has_intent(), "{first:?}");
        assert!(!first.current_contact);
        if turns_away {
            process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: 195.48817, y: 0.0, z: 0.0 });
        }
        let next = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(33.0),
                Some(60.0),
                &settings,
                activity,
                2.0,
                now + Duration::from_millis(age_ms),
            )
            .unwrap();
        assert_eq!(engine.has_intent(), expected, "age={age_ms}, away={turns_away}: {next:?}");
        if expected {

            assert!(!next.current_contact);
            assert_eq!(first.distance, next.distance);
            assert!(next.conservative_tti_ms.unwrap() < first.conservative_tti_ms.unwrap() - 55.0);
            assert_eq!(next.source_age_compensation_ms, Some(60.0));

        }

    }

}

fn sparse_curve(external2_mode: bool, dot_protection: bool) -> (AutoParryEngine, BallTelemetryDto) {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 10.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.contact_armed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: 0.0, y: 0.0, z: 200.0 });
    process.set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: -800.0, y: 0.0, z: 0.0 });
    let settings = AutoParrySettings { dot_protection, ..Default::default() };
    let activity = FeatureActivity { auto_parry: true, external2_mode, ..Default::default() };
    let telemetry = engine
        .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(480.0), &settings, activity, 2.0, now)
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
        assert_eq!(telemetry.curve_hold, Some(true));
        assert!(telemetry.timing_candidate.is_some());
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
        "curve_override_reason",
        "curve_turn_rate",
        "curve_sample_age_ms",
        "auto_curve_result",
        "auto_curve_delta",
        "auto_curve_restore_result",
        "auto_curve_configured",
        "auto_curve_hotkey_mode",
        "auto_curve_binding_mode",
        "source_ready",
        "deadline_ready",
        "timing_candidate",
        "physical_turn_hold",
        "curve_hold",
        "ball_displacement_age_ms",
        "game_fps",
        "game_fps_age_ms",
        "presentation_fps",
        "presentation_fps_age_ms",
        "lead_frame_source",
        "humanizer_requested_ms",
        "humanizer_feasible_ms",
        "humanizer_clamp_reason",
    ] {
        object.remove(field);
    }
    let telemetry: BallTelemetryDto = serde_json::from_value(value).unwrap();
    assert!(!telemetry.curve_rejected);
    assert_eq!(telemetry.curve_override_reason, None);
    assert_eq!(telemetry.curve_turn_rate, None);
    assert_eq!(telemetry.auto_curve_result, None);
    assert_eq!(telemetry.auto_curve_delta, None);
    assert_eq!(telemetry.auto_curve_restore_result, None);
    assert_eq!(telemetry.timing_candidate, None);
    assert_eq!(telemetry.game_fps, None);
    assert_eq!(telemetry.lead_frame_source, "unknown");

}

#[test]
fn measured_curve_dot_does_not_replace_the_reported_dot_used_by_spam() {

    for external2_mode in [false, true] {

        let now = Instant::now();
        let (process, mut engine) = generation::return_fixture(now, 10.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        let reported = Vec3 { x: 0.0, y: 0.0, z: 200.0 };
        engine.motion.push(
            0x7000,
            Vec3 { x: 14.0, y: 0.0, z: 0.0 },
            Vec3::default(),
            reported,
            now - Duration::from_millis(16),
        );
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), reported);
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(50.0),
                Some(480.0),
                &AutoParrySettings::default(),
                FeatureActivity { auto_parry: true, external2_mode, ..Default::default() },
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
        engine.cache.ball.as_mut().unwrap().from_attribute = Some(0xe000);
        process.set(0xe000 + 0x18, *b"other");
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        let outward = Vec3 { x: 100.0, y: 0.0, z: 0.0 };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 { x: 12.0 - age as f32 * 0.1, y: 0.0, z: 0.0 },
                Vec3::default(),
                outward,
                now - Duration::from_millis(age),
            );
        }
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            Vec3 { x: if returning { -400.0 } else { 100.0 }, y: 0.0, z: 0.0 },
        );
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: -400.0, y: 0.0, z: 0.0 });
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
        assert!(!engine.has_intent(), "returning={returning}: {telemetry:?}");
        assert_eq!(telemetry.decision, "curve_hold");
        assert!(!telemetry.curve_override);

    }

}

#[test]
fn imminent_local_command_can_release_an_outward_curve_hold() {

    let now = Instant::now();
    for (distance, command, should_fire) in [
        (30.0, Vec3 { x: -400.0, y: 0.0, z: 0.0 }, true),
        (140.0, Vec3 { x: -400.0, y: 0.0, z: 0.0 }, false),
        (45.0, Vec3 { x: -600.0, y: 0.0, z: 150.0 }, true),
        (45.0, Vec3 { x: -600.0, y: 0.0, z: 390.0 }, false),
    ] {

        let (process, mut engine) = generation::return_fixture(now, distance, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        engine.cache.ball.as_mut().unwrap().from_attribute = Some(0xe000);
        process.set(0xe000 + 0x18, *b"other");
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        let outward = Vec3 { x: 100.0, y: 0.0, z: 0.0 };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 { x: distance - age as f32 * 0.1, y: 0.0, z: 0.0 },
                Vec3::default(),
                outward,
                now - Duration::from_millis(age),
            );
        }
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), outward);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), command);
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
        assert_eq!(engine.has_intent(), should_fire, "{telemetry:?}");
        assert!(telemetry.curve_rejected);
        assert_eq!(telemetry.curve_hold, Some(!should_fire));
        if should_fire {

            assert_eq!(
                telemetry.curve_override_reason.as_deref(),
                Some("imminent_command_return")
            );
            assert!(telemetry.conservative_tti_ms.unwrap() <= telemetry.send_deadline_ms.unwrap());

        }

    }

}

#[test]
fn measured_inbound_return_uses_radial_eta_when_the_ray_misses() {

    let now = Instant::now();
    for (command, should_fire) in [
        (Vec3 { x: -600.0, y: 0.0, z: 200.0 }, true),
        (Vec3 { x: -200.0, y: 0.0, z: 600.0 }, false),
    ] {

        let distance = 55.0;
        let (process, mut engine) = generation::return_fixture(now, distance, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        let observed = Vec3 { x: -360.0, y: 0.0, z: 80.0 };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 {
                    x: distance - observed.x * age as f32 / 1_000.0,
                    y: 0.0,
                    z: -observed.z * age as f32 / 1_000.0,
                },
                Vec3::default(),
                observed,
                now - Duration::from_millis(age),
            );
        }
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), observed);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), command);
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(480.0),
                &AutoParrySettings { multiplier_timing: true, accuracy: 1.5, ..Default::default() },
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
            telemetry.geometry_mode == "observed_radial_return",
            should_fire,
            "{telemetry:?}"
        );
        if should_fire {

            assert!(engine.has_intent(), "{telemetry:?}");
            assert!(telemetry.conservative_tti_ms.unwrap() <= telemetry.send_deadline_ms.unwrap());

        }

    }

}

#[test]
fn reported_return_waits_for_a_measured_turn_when_raw_velocity_is_untrusted() {

    let now = Instant::now();
    for reported_inbound in [false, true] {

        let (process, mut engine) = generation::return_fixture(now, 55.0, 1, 1.0);
        engine.motion.reset();
        engine.reset_generation();
        engine.pass_phase = PassPhase::Armed;
        engine.contact_armed = true;
        engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
        let observed = Vec3 { x: 182.0, y: 0.0, z: 0.0 };
        for age in [32, 16] {
            engine.motion.push(
                0x7000,
                Vec3 { x: 55.0 - observed.x * age as f32 / 1_000.0, y: 0.0, z: 0.0 },
                Vec3::default(),
                observed,
                now - Duration::from_millis(age),
            );
        }
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 55.0, y: 0.0, z: 0.0 });
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            Vec3 {
                x: if reported_inbound { -236.0 } else { 236.0 },
                y: 0.0,
                z: 0.0,
            },
        );
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: -399.0, y: 0.0, z: 0.0 });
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
        assert!(!engine.has_intent(), "{telemetry:?}");
        assert!(telemetry.curve_rejected);
        assert_eq!(telemetry.curve_hold, Some(true));
        if reported_inbound {
            assert!(!telemetry.reported_velocity_trusted);
        }

    }

}

#[test]
fn untrusted_report_cannot_override_a_measured_outward_curve() {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 55.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.contact_armed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    let outward = Vec3 { x: 182.0, y: 0.0, z: 0.0 };
    for age in [32, 16] {
        engine.motion.push(
            0x7000,
            Vec3 { x: 55.0 - outward.x * age as f32 / 1_000.0, y: 0.0, z: 0.0 },
            Vec3::default(),
            outward,
            now - Duration::from_millis(age),
        );
    }
    process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 55.0, y: 0.0, z: 0.0 });
    process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -236.0, y: 0.0, z: 0.0 });
    process.set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: -399.0, y: 0.0, z: 0.0 });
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
    assert!(telemetry.curve_rejected);
    assert!(!telemetry.reported_velocity_trusted);
    assert_eq!(telemetry.curve_hold, Some(true));
    assert!(!engine.has_intent(), "{telemetry:?}");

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

    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/outward_command.json")).unwrap();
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
                sub(frame.relative_position, scale(frame.observed_ball_velocity, age as f32 / 1_000.0)),
                Vec3::default(),
                frame.velocity,
                now - Duration::from_millis(age),
            );
        }
        process.set(0x8000 + offsets::primitive::position(), frame.relative_position);
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.velocity);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command_velocity);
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
