use super::*;

#[derive(Clone, Copy, Deserialize)]
struct Frame {
    relative_position: Vec3,
    observed_ball_velocity: Vec3,
    velocity: Vec3,
    command_velocity: Vec3,
    player_velocity: Vec3,
    hold: bool,
}

fn frames() -> Vec<Frame> {

    serde_json::from_str(include_str!("fixtures/sof_turn.json")).unwrap()

}

fn replay(frame: &Frame, visible_counter: bool) -> (AutoParryEngine, BallTelemetryDto) {

    replay_with_offset(frame, visible_counter, 4.572_794, 480.0)

}

fn replay_with_offset(
    frame: &Frame,
    visible_counter: bool,
    humanizer_distance: f32,
    render_fps: f32,
) -> (AutoParryEngine, BallTelemetryDto) {

    replay_with_closest(frame, visible_counter, humanizer_distance, render_fps, None)

}

fn replay_with_closest(
    frame: &Frame,
    visible_counter: bool,
    humanizer_distance: f32,
    render_fps: f32,
    closest_player_distance: Option<f32>,
) -> (AutoParryEngine, BallTelemetryDto) {

    replay_with_source(
        frame,
        visible_counter,
        humanizer_distance,
        render_fps,
        closest_player_distance,
        false,
        false,
        15.0,
    )

}

fn replay_with_source(
    frame: &Frame,
    visible_counter: bool,
    humanizer_distance: f32,
    render_fps: f32,
    closest_player_distance: Option<f32>,
    from_other: bool,
    completed_return: bool,
    ping_ms: f32,
) -> (AutoParryEngine, BallTelemetryDto) {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 20.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    if completed_return {

        engine.pass_phase = PassPhase::Committed;
        engine.fired_generation = Some(engine.pass_generation);
        let mut ball = BallState {
            address: 0x7000,
            name: "ball".to_string(),
            target: "other".to_string(),
            from: Some("local".to_string()),
            position: frame.relative_position,
            reported_velocity: frame.velocity,
            reported_velocity_valid: true,
            command_velocity: Some(frame.command_velocity),
            radius: 1.5,
            snapshot_consistent: true,
        };
        assert!(!engine.sync_origin_return(&ball, "local", frame.relative_position, None));
        ball.target = "local".to_string();
        ball.from = Some("other".to_string());
        assert!(engine.sync_origin_return(&ball, "local", frame.relative_position, None));
        assert!(engine.return_confirmed);

    }
    engine.accuracy_chance = Some(100);
    engine.humanizer_distance = humanizer_distance;
    engine.pass_phase = PassPhase::Armed;
    engine.contact_armed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    if from_other {

        engine.cache.ball.as_mut().unwrap().from_attribute = Some(0xf000);
        process.set(0xf000 + 0x18, *b"other");
        process.set(0xf000 + 0x18 + offsets::misc::string_length(), 5_u64);

    }
    engine.cooldown.local_player = 0x2000;
    engine.cooldown.gradient = Some(0xd000);
    engine.cooldown.resolved_at = Some(now);
    engine.cooldown.ability_name = Some("Slashes of Fury".to_string());
    process.set(0xd000 + offsets::ui_gradient::offset() + size_of::<f32>(), if from_other { 0.5_f32 } else { 0.0_f32 });
    engine.cache.slashes_fury_scope = (0x7000, 0x3000, 0x2000);
    engine.cache.slashes_fury_terminal_seen = true;
    engine.cache.slashes_fury_terminal_at = Some(now);
    engine.cache.slashes_fury_scanned_at = Some(now);
    if visible_counter {

        engine.cache.slashes_fury_label = Some(0x1e000);
        engine.cache.slashes_fury_label_root = Some(0x7000);
        engine.cache.slashes_fury_label_parents = vec![(0x1e000, 0x7000), (0x7000, 0x6000)];
        process.set(0x1e000 + offsets::instance::parent(), 0x7000_usize);
        process.set(0x7000 + offsets::instance::parent(), 0x6000_usize);
        process.set(0x1e000 + offsets::gui_object::visible(), 1_u8);
        process.set(0x1e000 + offsets::gui_object::text(), *b"35");
        process.set(0x1e000 + offsets::gui_object::text() + offsets::misc::string_length(), 2_u64);

    }
    for age in [32, 16] {

        let seconds = age as f32 / 1_000.0;
        engine.motion.push(
            0x7000,
            sub(frame.relative_position, scale(frame.observed_ball_velocity, seconds)),
            scale(frame.player_velocity, -seconds),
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
            Some(ping_ms),
            Some(render_fps),
            &AutoParrySettings {
                accuracy: 0.0,
                humanizer_distance_min: -20,
                humanizer_distance_max: 20,
                ..Default::default()
            },
            FeatureActivity {
                auto_parry: true,
                external2_mode: true,
                input_allowed: true,
                humanizer: true,
                slashes_fury: true,
                closest_player_distance,
                ..Default::default()
            },
            2.0,
            now,
        )
        .unwrap();
    assert_eq!(
        telemetry.slashes_fury_counter,
        visible_counter.then_some(35)
    );
    (engine, telemetry)

}

#[test]
fn released_fury_cannot_dispatch_on_captured_outward_curves() {

    let mut held_ready = 0;
    for visible_counter in [false, true] {
        for (index, frame) in frames().iter().enumerate().filter(|(_, frame)| frame.hold) {

            let (engine, telemetry) = replay(frame, visible_counter);
            assert!(
                !engine.has_intent(),
                "capture={index}, visible={visible_counter}: {telemetry:?}"
            );
            assert_eq!(
                telemetry.decision, "awaiting_physical_turn",
                "capture={index}"
            );
            assert_eq!(telemetry.physical_turn_hold, Some(true));
            assert!(telemetry.curve_hold.is_some());
            assert!(telemetry.deadline_ready.is_some());
            assert!(telemetry.timing_candidate.is_some());
            assert!(telemetry.send_deadline_ms.is_some());
            held_ready += usize::from(telemetry.timing_candidate == Some(true));

        }
    }
    assert!(
        held_ready > 0,
        "the hold must preserve a ready timing candidate"
    );

}

#[test]
fn released_fury_can_parry_a_slowing_outbound_ball_with_an_imminent_return() {

    let frame = Frame {
        relative_position: Vec3 { x: 32.0, y: 0.0, z: 0.0 },
        observed_ball_velocity: Vec3 { x: 80.0, y: 0.0, z: 0.0 },
        velocity: Vec3 { x: 80.0, y: 0.0, z: 0.0 },
        command_velocity: Vec3 { x: -420.0, y: 0.0, z: 0.0 },
        player_velocity: Vec3::default(),
        hold: true,
    };
    let (engine, telemetry) = replay_with_source(&frame, true, 4.572_794, 480.0, None, true, false, 15.0);
    assert!(engine.has_intent(), "{telemetry:?}");
    assert_eq!(
        telemetry.curve_override_reason.as_deref(),
        Some("imminent_command_return")
    );

}

#[test]
fn completed_fury_return_uses_the_command_deadline_before_the_visual_turn() {

    let observed = Vec3 { x: -245.46622, y: -46.842873, z: -154.55118 };
    let frame = Frame {
        relative_position: Vec3 { x: -34.647705, y: -1.5263367, z: 9.248459 },
        observed_ball_velocity: observed,
        velocity: observed,
        command_velocity: Vec3 { x: 347.56088, y: -0.19521163, z: -66.378654 },
        player_velocity: Vec3::default(),
        hold: true,
    };
    let (held, telemetry) = replay_with_source(&frame, true, 0.0, 60.0, None, true, false, 70.0);
    assert!(!held.has_intent(), "{telemetry:?}");
    assert_eq!(telemetry.decision, "awaiting_physical_turn");
    let (ready, telemetry) = replay_with_source(&frame, true, 0.0, 60.0, None, true, true, 70.0);
    assert!(ready.has_intent(), "{telemetry:?}");
    assert_eq!(telemetry.physical_turn_hold, Some(false));
    assert_eq!(telemetry.curve_override_reason.as_deref(), Some("confirmed_fury_return"));
    assert!(!telemetry.current_contact);

}

#[test]
fn agreed_physical_return_reaches_humanizer_before_hard_contact() {

    let frame = frames().into_iter().find(|frame| !frame.hold).unwrap();
    let (engine, telemetry) = replay(&frame, true);
    assert!(engine.has_intent(), "{telemetry:?}");
    assert_eq!(telemetry.physical_turn_hold, Some(false));
    assert_eq!(telemetry.deadline_ready, Some(true));
    assert_eq!(telemetry.timing_candidate, Some(true));
    let tti = telemetry.time_to_impact_ms.unwrap();
    assert!(tti > telemetry.required_lead_ms.unwrap(), "{telemetry:?}");
    assert!(tti <= telemetry.send_deadline_ms.unwrap(), "{telemetry:?}");

}

#[test]
fn agreed_physical_return_still_waits_for_its_timing_deadline() {

    let mut frame = frames().into_iter().find(|frame| !frame.hold).unwrap();
    frame.relative_position = scale(frame.relative_position, 4.0);
    let (engine, telemetry) = replay(&frame, true);
    assert!(!engine.has_intent(), "{telemetry:?}");
    assert_ne!(telemetry.decision, "awaiting_physical_turn");
    assert!(telemetry.time_to_impact_ms.unwrap() > telemetry.send_deadline_ms.unwrap());

}

#[test]
fn fast_fury_return_does_not_use_the_full_early_humanizer_window() {

    let frame = Frame {
        relative_position: Vec3 { x: -87.983, y: -0.607_080_46, z: -189.574_77 },
        observed_ball_velocity: Vec3 { x: 437.430_97, y: 26.800_995, z: 833.179_14 },
        velocity: Vec3 { x: 366.233_58, y: 22.195_751, z: 698.601_44 },
        command_velocity: Vec3 { x: 345.713_87, y: -1.100_752_1, z: 710.805_5 },
        player_velocity: Vec3 { x: -18.788_868, y: 25.856_203, z: 19.026_463 },
        hold: false,
    };
    let (engine, telemetry) = replay_with_offset(&frame, true, -19.988_7, 60.0);
    let lead = telemetry.required_lead_ms.unwrap();
    let deadline = telemetry.send_deadline_ms.unwrap();
    assert!(deadline <= lead + slashes_fury_return_extra_lead * 1_000.0 + 0.1);
    assert!(telemetry.time_to_impact_ms.unwrap() > deadline);
    assert!(!engine.has_intent(), "{telemetry:?}");

}

fn first_turn_frame() -> Frame {

    Frame {
        relative_position: Vec3 { x: 78.848_37, y: 0.755_329_13, z: -6.646_560_7 },
        observed_ball_velocity: Vec3 { x: -174.193_44, y: 35.340_83, z: 22.373_919 },
        velocity: Vec3 { x: 25.313_66, y: 69.456_85, z: 109.536_77 },
        command_velocity: Vec3 { x: -262.892_15, y: 71.617_86, z: -11.194_713 },
        player_velocity: Vec3::default(),
        hold: false,
    }

}

fn direct_return_frame() -> Frame {

    Frame {
        relative_position: Vec3 { x: 160.0, y: 0.0, z: 0.0 },
        observed_ball_velocity: Vec3 { x: -250.0, y: 0.0, z: 0.0 },
        velocity: Vec3 { x: -260.0, y: 0.0, z: 0.0 },
        command_velocity: Vec3 { x: -650.0, y: 0.0, z: 0.0 },
        player_velocity: Vec3::default(),
        hold: false,
    }

}

fn captured_fast_turn_frame() -> Frame {

    Frame {
        relative_position: Vec3 { x: 97.869_48, y: -2.598_329_5, z: 27.099_51 },
        observed_ball_velocity: Vec3 { x: -225.015_32, y: -9.734_668, z: -64.006_17 },
        velocity: Vec3 { x: -260.028_3, y: -40.519_955, z: -82.514_33 },
        command_velocity: Vec3 { x: -631.160_34, y: 85.136_635, z: -169.028_8 },
        player_velocity: Vec3 { x: 33.180_64, y: -41.002_934, z: 7.088_940_6 },
        hold: false,
    }

}

#[test]
fn first_observed_turn_uses_the_selected_humanizer_distance() {

    let frame = first_turn_frame();
    for render_fps in [60.0, 240.0, 480.0] {

        let (negative_engine, negative) = replay_with_offset(&frame, true, -20.0, render_fps);
        let (late_engine, late) = replay_with_offset(&frame, true, 0.0, render_fps);
        let (early_engine, early) = replay_with_offset(&frame, true, 20.0, render_fps);

        assert!(
            !negative_engine.has_intent(),
            "fps={render_fps}: {negative:?}"
        );
        assert!(!late_engine.has_intent(), "fps={render_fps}: {late:?}");
        assert!(early_engine.has_intent(), "fps={render_fps}: {early:?}");
        assert!(early.distance.unwrap() > 75.0);
        assert!(early.curve_dot.unwrap() > 0.35);
        assert!(early.conservative_tti_ms.unwrap() > late.send_deadline_ms.unwrap());
        assert!(early.conservative_tti_ms.unwrap() <= early.send_deadline_ms.unwrap());
        assert!(negative.send_deadline_ms.unwrap() < late.send_deadline_ms.unwrap());

        let later = [0.9, 0.8, 0.7, 0.6, 0.5, 0.4].into_iter().find_map(|scale_factor| {

            let mut closer = frame;
            closer.relative_position = scale(closer.relative_position, scale_factor);
            let (engine, telemetry) = replay_with_offset(&closer, true, -20.0, render_fps);
            engine.has_intent().then_some(telemetry.distance.unwrap())

        });
        assert!(
            later.is_some_and(
                |distance| distance >= 25.0 && distance < early.distance.unwrap() - 10.0
            ),
            "fps={render_fps}: later={later:?}"
        );

    }

}

#[test]
fn direct_return_moves_earlier_with_speed_and_nearby_opponents() {

    let frame = direct_return_frame();
    let mut faster = frame;
    faster.command_velocity = scale(frame.command_velocity, 1.5);
    for render_fps in [60.0, 240.0, 480.0] {

        let (_, base) = replay_with_closest(&frame, true, 0.0, render_fps, None);
        let (_, fast) = replay_with_closest(&faster, true, 0.0, render_fps, None);
        let (_, close) = replay_with_closest(&frame, true, 0.0, render_fps, Some(12.0));
        assert!(base.responsive_lead_ms.unwrap() > 0.0, "{base:?}");
        assert!(
            fast.responsive_lead_ms.unwrap() > base.responsive_lead_ms.unwrap(),
            "fps={render_fps}: {fast:?}"
        );
        assert!(
            close.responsive_lead_ms.unwrap() > base.responsive_lead_ms.unwrap(),
            "fps={render_fps}: {close:?}"
        );
        assert!(
            close.send_deadline_ms.unwrap() > base.send_deadline_ms.unwrap(),
            "fps={render_fps}: base deadline={:?}, close deadline={:?}, base hard={:?}, close hard={:?}, base preferred={:?}, close preferred={:?}",
            base.send_deadline_ms,
            close.send_deadline_ms,
            base.required_lead_ms,
            close.required_lead_ms,
            base.preferred_lead_ms,
            close.preferred_lead_ms,
        );

    }

}

#[test]
fn captured_fast_turn_waits_for_the_bounded_send_window() {

    let frame = captured_fast_turn_frame();
    let (engine, telemetry) = replay_with_closest(&frame, true, 0.0, 240.0, None);
    assert!(
        telemetry.responsive_lead_ms.unwrap() > 25.0,
        "{telemetry:?}"
    );
    assert!(telemetry.responsive_lead_ms.unwrap() <= 35.0);
    assert!(telemetry.send_deadline_ms.unwrap() <= 205.1);
    assert!(telemetry.conservative_tti_ms.unwrap() > telemetry.send_deadline_ms.unwrap());
    assert!(!engine.has_intent(), "{telemetry:?}");

    let later = [0.95, 0.9, 0.85, 0.8, 0.75].into_iter().find_map(|factor| {

        let mut closer = frame;
        closer.relative_position = scale(closer.relative_position, factor);
        let (engine, telemetry) = replay_with_closest(&closer, true, 0.0, 240.0, None);
        engine.has_intent().then_some(telemetry)

    });
    assert!(
        later.is_some(),
        "the bounded return never reached its send window"
    );

}

#[test]
fn outward_curve_never_receives_the_early_return_bonus() {

    let frame = frames().into_iter().find(|frame| frame.hold).unwrap();
    let (_, telemetry) = replay_with_closest(&frame, true, 0.0, 240.0, Some(8.0));
    assert_eq!(telemetry.decision, "awaiting_physical_turn");
    assert_eq!(telemetry.responsive_lead_ms, Some(0.0));

}
