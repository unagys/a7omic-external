use super::*;

#[test]
fn cooldown_return_needs_a_fresh_complete_cycle_and_clears_broken_evidence() {
    let relative = Vec3 {
        x: 12.0,
        y: 0.0,
        z: 0.0,
    };
    let outgoing = Vec3 {
        x: 200.0,
        y: 0.0,
        z: 0.0,
    };
    let incoming = Vec3 {
        x: -200.0,
        y: 0.0,
        z: 0.0,
    };
    for invalid in 0..8 {
        let mut engine = AutoParryEngine {
            pass_generation: 7,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(7),
            input_ack_state: InputAckState::Acknowledged,
            block_cooldown_known: true,
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: String::new(),
            target: "local".to_string(),
            from: Some("other".to_string()),
            position: relative,
            reported_velocity: outgoing,
            reported_velocity_valid: true,
            command_velocity: Some(outgoing),
            radius: 1.5,
            snapshot_consistent: true,
        };
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        assert!(engine.cooldown_outbound.is_some());
        let valid_ball = ball.clone();
        match invalid {
            0 => engine.block_cooldown_known = false,
            1 => engine.input_ack_state = InputAckState::Cancelled,
            2 => engine.cooldown_rescue_generation = Some(7),
            3 => ball.snapshot_consistent = false,
            4 => ball.target = "other".to_string(),
            5 => ball.from = None,
            6 => ball.from = Some("local".to_string()),
            _ => ball.command_velocity = None,
        }
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        assert!(engine.cooldown_outbound.is_none(), "invalid case {invalid}");
        engine.block_cooldown_known = true;
        engine.block_cooldown_active = false;
        engine.input_ack_state = InputAckState::Acknowledged;
        engine.cooldown_rescue_generation = None;
        ball = valid_ball;
        ball.command_velocity = Some(incoming);
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        assert_eq!(engine.pass_generation, 7);
        ball.command_velocity = Some(outgoing);
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        ball.command_velocity = Some(incoming);
        assert!(engine.sync_cooldown_return(&ball, "local", relative));
        assert_eq!(engine.pass_generation, 8);
        assert!(!engine.return_confirmed);
        ball.command_velocity = Some(outgoing);
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        ball.command_velocity = Some(incoming);
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        assert_eq!(engine.pass_generation, 8);
    }
}

#[test]
fn physical_departure_keeps_the_next_turn_armed_through_the_cooldown_pulse() {
    let now = Instant::now();
    let relative = Vec3 {
        x: 12.0,
        y: 0.0,
        z: 0.0,
    };
    let outgoing = Vec3 {
        x: 200.0,
        y: 0.0,
        z: 0.0,
    };
    let incoming = Vec3 {
        x: -200.0,
        y: 0.0,
        z: 0.0,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(7),
        tracked_ball: Some(1),
        departure_proven: true,
        outbound_motion_seen: true,
        last_action_at: Some(now),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        ..Default::default()
    };
    let mut ball = BallState {
        address: 1,
        name: String::new(),
        target: "local".to_string(),
        from: Some("other".to_string()),
        position: relative,
        reported_velocity: outgoing,
        reported_velocity_valid: true,
        command_velocity: Some(outgoing),
        radius: 1.5,
        snapshot_consistent: true,
    };

    assert!(!engine.sync_cooldown_return(&ball, "local", relative));
    assert!(engine.cooldown_outbound.is_some());
    let motion = estimate(outgoing, -200.0, 1.0, 0.010);
    assert!(engine.observe_physical_ack(
        &ball,
        "local",
        relative,
        Some(motion),
        true,
        now + Duration::from_millis(10),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::Acknowledged);

    engine.block_cooldown_active = true;
    ball.command_velocity = Some(incoming);
    assert!(!engine.sync_cooldown_return(&ball, "local", relative));
    assert!(
        engine.cooldown_outbound.is_some(),
        "the one-frame cooldown pulse must not erase the outbound half-cycle"
    );

    engine.block_cooldown_active = false;
    assert!(engine.sync_cooldown_return(&ball, "local", relative));
    assert_eq!(engine.pass_generation, 8);
}

#[test]
fn captured_cooldown_return_rearms_for_an_available_ability_rescue() {
    let relative = Vec3 {
        x: 12.404_572,
        y: -1.138_370_5,
        z: -20.307_415,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 70,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(70),
        input_ack_state: InputAckState::Acknowledged,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown_rescue_key: Some(0x37),
        ..Default::default()
    };
    let mut ball = BallState {
        address: 1,
        name: String::new(),
        target: "local".to_string(),
        from: Some("other".to_string()),
        position: relative,
        reported_velocity: Vec3 {
            x: -26.482,
            y: 5.441,
            z: 42.733,
        },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 {
            x: 220.847_38,
            y: -16.145_535,
            z: -362.345_67,
        }),
        radius: 1.5,
        snapshot_consistent: true,
    };

    assert!(!engine.sync_cooldown_return(&ball, "local", relative));
    assert!(engine.cooldown_outbound.is_some());

    ball.command_velocity = Some(Vec3 {
        x: -220.847_38,
        y: 16.145_535,
        z: 362.345_67,
    });
    assert!(engine.sync_cooldown_return(&ball, "local", relative));
    assert_eq!(engine.pass_generation, 71);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
}

#[test]
fn parrier_cycle_recovers_a_missed_target_handoff_once() {
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 12.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(7);
    engine.input_ack_state = InputAckState::Acknowledged;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut rearmed = 0;
    let mut input = FakeInput::default();
    for (index, from, x, speed) in [
        (0, *b"other", 8.0, -300.0),
        (1, *b"local", 10.0, 300.0),
        (2, *b"local", 12.0, 300.0),
        (3, *b"other", 10.0, -300.0),
        (4, *b"other", 8.0, -300.0),
    ] {
        let at = now + Duration::from_millis(index * 10);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.from_attribute = Some(0xe000);
        cached.linear_velocity = Some(0xc000);
        process.set(0xe000 + 0x18, from);
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        let velocity = Vec3 {
            x: speed,
            y: 0.0,
            z: 0.0,
        };
        process.set(
            0x8000 + offsets::primitive::position(),
            Vec3 { x, y: 0.0, z: 0.0 },
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            velocity,
        );
        process.set(0xc000 + offsets::linear_velocity::VECTOR_VELOCITY, velocity);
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
        assert!(telemetry.local_target);
        assert!(telemetry.snapshot_consistent);
        assert_eq!(telemetry.from.as_deref(), std::str::from_utf8(&from).ok());
        if index < 3 {
            assert_eq!(engine.pass_generation, 7);
        }
        rearmed += usize::from(telemetry.origin_rearmed);
        if engine.has_intent() {
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);
        }
    }
    assert_eq!(
        engine.pass_generation, 8,
        "a fresh parrier cycle proves the return"
    );
    assert_eq!(rearmed, 1, "the same replicated cycle must not rearm twice");
    assert_eq!(input.parries, 1);
}

#[test]
fn origin_return_requires_a_fresh_reversed_cycle_for_this_pass() {
    let relative = Vec3 {
        x: 12.0,
        y: 0.0,
        z: 0.0,
    };
    let outbound = Vec3 {
        x: 300.0,
        y: 0.0,
        z: 0.0,
    };
    let mut ball = BallState {
        address: 1,
        name: String::new(),
        target: "local".to_string(),
        from: Some("other".to_string()),
        position: relative,
        reported_velocity: scale(outbound, -1.0),
        reported_velocity_valid: true,
        command_velocity: Some(scale(outbound, -1.0)),
        radius: 1.5,
        snapshot_consistent: true,
    };
    for missing in 0..8 {
        let mut engine = AutoParryEngine {
            pass_generation: 4,
            fired_generation: Some(4),
            input_ack_state: InputAckState::Acknowledged,
            origin_outbound: Some(outbound),
            ..Default::default()
        };
        let mut candidate = ball.clone();
        match missing {
            0 => engine.origin_outbound = None,
            1 => engine.fired_generation = Some(3),
            2 => candidate.from = None,
            3 => candidate.from = Some("local".to_string()),
            4 => candidate.target = "other".to_string(),
            5 => candidate.command_velocity = Some(outbound),
            6 => candidate.command_velocity = None,
            7 => candidate.snapshot_consistent = false,
            _ => unreachable!(),
        }
        assert!(
            !engine.sync_origin_return(&candidate, "local", relative, None),
            "case {missing}"
        );
        assert_eq!(engine.pass_generation, 4);
    }
    let mut engine = AutoParryEngine {
        pass_generation: 4,
        fired_generation: Some(4),
        input_ack_state: InputAckState::Acknowledged,
        origin_outbound: Some(outbound),
        ..Default::default()
    };
    ball.from = None;
    assert!(!engine.sync_origin_return(&ball, "local", relative, None));
    ball.from = Some("other".to_string());
    assert!(!engine.sync_origin_return(&ball, "local", relative, None));
    for reset in 0..4 {
        engine.origin_outbound = Some(outbound);
        engine.origin_departed = true;
        engine.return_confirmed = true;
        match reset {
            0 => engine.reset_generation(),
            1 => engine.reset_tracking(),
            2 => engine.start_ball(2, Instant::now()),
            _ => {
                let at = Instant::now();
                engine.tracked_ball = Some(2);
                engine.ball_missing_since = Some(at - Duration::from_millis(81));
                engine.sync_ball(2, at);
            }
        }
        assert!(engine.origin_outbound.is_none());
        assert!(!engine.origin_departed);
        assert!(!engine.return_confirmed);
    }
}

#[test]
fn replicated_return_needs_a_complete_current_parrier_cycle() {
    for invalid in 0..7 {
        let mut engine = AutoParryEngine {
            pass_generation: 4,
            fired_generation: Some(4),
            input_ack_state: InputAckState::Acknowledged,
            ..Default::default()
        };
        let relative = Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        };
        let mut ball = BallState {
            address: 1,
            name: String::new(),
            target: "other".to_string(),
            from: Some("local".to_string()),
            position: relative,
            reported_velocity: Vec3::default(),
            reported_velocity_valid: false,
            command_velocity: None,
            radius: 1.5,
            snapshot_consistent: true,
        };
        if invalid == 0 {
            ball.target = "local".to_string();
        }
        if invalid == 1 {
            ball.from = Some("other".to_string());
        }
        if invalid == 2 {
            ball.target.clear();
        }
        assert!(!engine.sync_origin_return(&ball, "local", relative, None));
        ball.target = "local".to_string();
        ball.from = Some("other".to_string());
        if invalid == 3 {
            ball.snapshot_consistent = false;
        }
        if invalid == 4 {
            ball.from = None;
            assert!(!engine.sync_origin_return(&ball, "local", relative, None));
            ball.from = Some("other".to_string());
        }
        if invalid == 5 {
            engine.fired_generation = Some(3);
        }
        if invalid == 6 {
            ball.target = "other".to_string();
        }
        assert!(
            !engine.sync_origin_return(&ball, "local", relative, None),
            "case {invalid}"
        );
        assert_eq!(engine.pass_generation, 4);
    }
}
