use super::*;

#[test]
fn curved_handoff_rearms_before_the_last_contact_frame() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        component: f32,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__curved_handoff.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.input_ack_state = InputAckState::Acknowledged;
    engine.departure_ready = true;
    engine.pass_min_distance = Some(35.706074);
    engine.last_local_target = true;
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 {
        x: 2.0,
        y: 2.0,
        z: 1.0,
    });
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut decisions = Vec::new();
    let mut premature = Vec::new();
    let mut input = FakeInput::default();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cooldown.local_player = 0x2000;
        engine.cooldown.gradient = Some(0xd000);
        engine.cooldown.resolved_at = Some(at);
        process.set(
            0xd000 + offsets::ui_gradient::OFFSET + size_of::<f32>(),
            frame.component,
        );
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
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
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            decisions.push((
                frame.at_us,
                telemetry.decision.clone(),
                telemetry.required_lead_ms,
                telemetry.conservative_tti_ms,
            ));
            returned |= input.parries > 0 || engine.has_intent();
        }
        if engine.has_intent() {
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the actual target return must remain eligible: {decisions:?}"
    );
    assert_eq!(
        input.parries, 1,
        "the return must consume exactly one input"
    );
}

#[test]
fn curved_return_rejects_missing_handoff_reversal_and_ball_motion() {
    let relative = Vec3 {
        x: 12.0,
        y: 0.0,
        z: 0.0,
    };
    let command = Vec3 {
        x: 20.0,
        y: 0.0,
        z: -300.0,
    };
    let incoming = Vec3 {
        x: -200.0,
        y: 0.0,
        z: 0.0,
    };
    for missing in 0..7 {
        let mut engine = AutoParryEngine {
            pass_generation: 8,
            fired_generation: Some(8),
            pass_phase: PassPhase::OutboundProof,
            target_departed: true,
            departure_proven: true,
            outbound_velocity: Some(scale(command, -1.0)),
            ..Default::default()
        };
        let mut motion = estimate(incoming, 200.0, -2.0, 0.01);
        match missing {
            1 => engine.target_departed = false,
            2 => engine.departure_proven = false,
            3 => engine.fired_generation = None,
            4 => engine.outbound_velocity = Some(command),
            5 => motion.latest.closing = -200.0,
            6 => motion.observed_ball_velocity = Vec3::default(),
            _ => {}
        }
        engine.sync_curved_return(missing != 0, relative, Some(command), Some(motion));
        assert_eq!(engine.pass_generation, 8, "missing evidence case {missing}");
    }
}
