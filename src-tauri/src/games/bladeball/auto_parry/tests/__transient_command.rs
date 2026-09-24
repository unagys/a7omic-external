use super::*;

#[test]
fn transient_inbound_command_does_not_consume_an_outward_curve() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__transient_command.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut premature = Vec::new();
    let mut returned = false;
    let mut dispatches = Vec::new();
    let mut input = FakeInput::default();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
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
        if frame.hold && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision.clone(),
                telemetry.time_to_impact_ms,
            ));
        }
        if !frame.hold {
            returned |= engine.has_intent();
        }
        if engine.has_intent() {
            dispatches.push((
                frame.at_us,
                frame.hold,
                frame.return_ready,
                telemetry.decision.clone(),
                telemetry.time_to_impact_ms,
            ));
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);
        }
    }
    assert!(premature.is_empty(), "premature curve input: {premature:?}");
    assert!(
        returned,
        "the physical approach after the outward hold must remain eligible: {dispatches:?}"
    );
    assert_eq!(input.parries, 1);
}
