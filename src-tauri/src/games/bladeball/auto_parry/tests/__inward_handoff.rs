use super::*;

#[test]
fn replicated_handoff_rearms_before_late_visual_departure() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        before_death_ms: i64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        from_local: bool,
        component: f32,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__inward_handoff.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.input_ack_state = InputAckState::Acknowledged;
    engine.last_local_target = true;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let mut dispatches = Vec::new();
    let mut return_generation = None;
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        engine.cooldown.local_player = 0x2000;
        engine.cooldown.gradient = Some(0xd000);
        engine.cooldown.resolved_at = Some(at);
        process.set(
            0xd000 + offsets::ui_gradient::OFFSET + size_of::<f32>(),
            frame.component,
        );
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.from_attribute = Some(0xe000);
        process.set(
            0xe000 + 0x18,
            if frame.from_local {
                *b"local"
            } else {
                *b"other"
            },
        );
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.before_death_ms <= -120 && frame.before_death_ms >= -132 {
            return_generation = Some(engine.pass_generation);
        }
        if engine.has_intent() {
            assert!(frame.local_target);
            dispatches.push(frame.before_death_ms);
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);
        }
    }
    assert_eq!(
        return_generation,
        Some(8),
        "the replicated return must release the old pass"
    );
    assert_eq!(
        input.parries, 1,
        "one input for the new pass: {dispatches:?}"
    );
    assert!(
        dispatches[0] <= -70,
        "rearm must precede the late contact frame: {dispatches:?}"
    );
}
