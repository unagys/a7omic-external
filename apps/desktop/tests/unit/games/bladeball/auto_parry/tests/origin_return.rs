use super::*;

#[test]
fn opponent_contact_rearms_while_the_origin_label_is_delayed() {

    let now = Instant::now();
    let relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let incoming = Vec3 { x: -100.0, y: 0.0, z: 0.0 };
    for invalid in 0..9 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            tracked_player_model: Some(3),
            pass_generation: 7,
            fired_generation: Some(7),
            pass_phase: PassPhase::OutboundProof,
            input_ack_state: InputAckState::PendingPrimary,
            departure_proven: true,
            outbound_motion_seen: true,
            opponent_reached: true,
            pass_min_distance: Some(2.0),
            outbound_peak_distance: Some(22.0),
            last_action_sequence: Some(83),
            last_input_receipt: Some(InputReceipt {
                sequence: 83,
                sent: 1,
                requested: 1,
                started_at_ms: 0,
                completed_at_ms: 0,
                completed_at: Some(now),
                dispatch_ms: 1.0,
                permit_us: 0,
                ownership_us: 0,
                send_us: 1_000,
                partial: false,
            }),
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: "ball".into(),
            target: "local".into(),
            from: Some("local".into()),
            position: relative,
            reported_velocity: incoming,
            reported_velocity_valid: true,
            command_velocity: Some(incoming),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let mut motion = estimate(incoming, 100.0, -2.0, 0.020);
        motion.relative = relative;
        match invalid {

            1 => engine.opponent_reached = false,
            2 => engine.last_input_receipt.as_mut().unwrap().partial = true,
            3 => motion.observation_age_ms = 51.0,
            4 => motion.distinct_segments = 1,
            5 => ball.snapshot_consistent = false,
            6 => engine.predictive_generation = Some(7),
            7 => engine.outbound_motion_seen = false,
            8 => ball.command_velocity = Some(scale(incoming, -1.0)),
            _ => {}

        }
        let returned = invalid == 0;
        assert_eq!(
            engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(22.0)),
            returned,
            "invalid case {invalid}",
        );
        assert_eq!(engine.pass_generation, if returned { 8 } else { 7 });
        if returned {

            assert!(engine.return_confirmed);
            assert!(engine.cooldown_return_rearmed);
            assert_eq!(engine.fired_generation, None);

        }
        assert!(!engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(22.0)));

    }

}

#[test]
fn predictive_hold_keeps_motion_proof_without_rearming_an_input() {

    let mut engine = AutoParryEngine {
        pass_generation: 78,
        fired_generation: Some(78),
        pass_phase: PassPhase::Committed,
        predictive_generation: Some(78),
        pass_min_distance: Some(5.9391284),
        last_command_velocity: Some(Vec3 { x: 64.9671, y: -93.504616, z: -676.19727 }),
        last_local_target: false,
        input_ack_state: InputAckState::Cancelled,
        ..Default::default()
    };
    let relative = Vec3 { x: 5.399353, y: -1.561779, z: -3.1511307 };
    let observed = Vec3 { x: -4.946227, y: 2.161999, z: 515.2913 };
    let mut motion = estimate(observed, closing(relative, observed), 0.504612, 0.010);
    motion.relative = relative;
    motion.distinct_segments = 3;
    engine.observe_pass(motion, false);
    assert!(engine.target_departed);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    let relative = Vec3 { x: 9.559448, y: -1.6304893, z: -5.9212723 };
    let observed = Vec3 { x: 696.901, y: -13.073381, z: -514.7022 };
    motion = estimate(observed, closing(relative, observed), 4.91861, 0.012);
    motion.relative = relative;
    motion.distinct_segments = 3;
    engine.last_command_velocity = Some(Vec3 { x: -123.57439, y: -111.370705, z: -206.12608 });
    engine.observe_pass(motion, true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert!(engine.departure_proven && engine.outbound_motion_seen);
    assert_eq!(engine.pass_generation, 78);
    assert_eq!(engine.fired_generation, Some(78));
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);
    let inbound = Vec3 { x: -99.894775, y: -2.5393856, z: 110.010345 };
    motion.relative = Vec3 { x: 24.890228, y: -1.5407772, z: -79.636055 };
    motion.observed_ball_velocity = inbound;
    motion.latest.closing = closing(motion.relative, inbound);
    engine.observe_pass(motion, true);
    assert_eq!(engine.pass_generation, 78);
    assert_eq!(engine.fired_generation, Some(78));
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);

}

#[test]
fn recorded_return_uses_the_current_opponent_parry_collider() {

    let now = Instant::now();
    let now_ms = unix_ms();
    for invalid in 0..6 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            tracked_player_model: Some(3),
            last_action_at: Some(now - Duration::from_millis(572)),
            last_action_sequence: Some(150),
            last_input_receipt: Some(InputReceipt {
                sequence: 150,
                requested: 1,
                sent: 1,
                partial: false,
                completed_at: Some(now - Duration::from_millis(572)),
                started_at_ms: 1790488968220,
                completed_at_ms: 1790488968221,
                dispatch_ms: 0.5285,
                permit_us: 2,
                ownership_us: 2,
                send_us: 516,
            }),
            pass_generation: 58,
            fired_generation: Some(58),
            pass_phase: PassPhase::OutboundProof,
            input_ack_state: InputAckState::Cancelled,
            input_ack_reason: "awaiting_physical_evidence",
            departure_proven: true,
            outbound_motion_seen: true,
            pass_min_distance: Some(4.4461),
            outbound_peak_distance: Some(107.05835),
            return_confirmed: true,
            ..Default::default()
        };
        let target = crate::games::bladeball::target::CursorTarget {
            player_address: 2,
            character_address: 4,
            generation: 1,
            name: "other".into(),
            projected: false,
            screen: Default::default(),
            cursor: Default::default(),
            view_center: Default::default(),
            screen_distance: 0.0,
            sampled_at_ms: now_ms,
            position: Some(Vec3 { x: -319.26492, y: 27.219166, z: -53.434765 }),
        };
        engine.set_return_target(Some(&target));
        let mut shape = reader::TargetShape {
            model: 4,
            position: target.position.unwrap(),
            size: Vec3 { x: 17.0, y: 17.0, z: 17.0 },
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            observed: now - Duration::from_millis(1),
        };
        match invalid {

            1 => shape.observed = now - Duration::from_millis(51),
            2 => shape.model = 5,
            3 => {
                shape.size = Vec3 {
                    x: 2.0,
                    y: 2.0,
                    z: 1.0,
                }
            }
            4 => shape.position.x -= 60.0,
            5 => shape.rotation.data = [0.0; 9],
            _ => {}

        }
        engine.cache.parry_reader = Some(reader::ParryReader::with_target(shape));
        let ball = BallState {
            address: 1,
            name: "ball".into(),
            target: "local".into(),
            from: Some("other".into()),
            position: Vec3 { x: -315.5871, y: 25.866304, z: -60.45484 },
            reported_velocity: Vec3 { x: 475.7141, y: -15.464654, z: -124.38472 },
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: 582.9579, y: -27.642075, z: 114.52187 }),
            radius: 1.5,
            snapshot_consistent: true,
        };
        // the ball reversed outside the local root's fallback radius, inside the bot's real collider.
        engine.observe_return_target(&ball, "local", 4.0, now_ms, now);
        assert_eq!(engine.opponent_reached, invalid == 0);
        let relative = Vec3 { x: -94.97061, y: -1.4951954, z: 11.949184 };
        let observed = ball.reported_velocity;
        let mut motion = estimate(observed, closing(relative, observed), -2.53824, 0.004);
        motion.relative = relative;
        motion.distinct_segments = 3;
        assert_eq!(
            engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(112.59143)),
            invalid == 0
        );
        assert_eq!(engine.pass_generation, if invalid == 0 { 59 } else { 58 });
        assert!(!engine.sync_motion_return(
            &ball,
            "local",
            relative,
            Some(motion),
            Some(112.59143)
        ));

    }

}

#[test]
fn recorded_cancelled_input_rearms_after_real_opponent_contact() {

    let now = Instant::now();
    let now_ms = unix_ms();
    let relative = Vec3 { x: 143.333, y: -0.9841919, z: 32.12387 };
    let observed = Vec3 { x: -619.752, y: -67.437996, z: -95.42193 };
    for invalid in 0..8 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            tracked_player_model: Some(3),
            last_action_at: Some(now - Duration::from_millis(336)),
            last_action_sequence: Some(657),
            last_input_receipt: Some(InputReceipt {
                sequence: 657,
                sent: 1,
                requested: 1,
                completed_at: Some(now - Duration::from_millis(336)),
                started_at_ms: 1790488120467,
                completed_at_ms: 1790488120468,
                dispatch_ms: 1.3294,
                permit_us: 2,
                ownership_us: 1,
                send_us: 1317,
                partial: false,
            }),
            pass_generation: 375,
            fired_generation: Some(375),
            pass_phase: PassPhase::OutboundProof,
            input_ack_state: InputAckState::Cancelled,
            input_ack_reason: "awaiting_physical_evidence",
            departure_proven: true,
            outbound_motion_seen: true,
            pass_min_distance: Some(1.3846973),
            outbound_peak_distance: Some(149.43024),
            return_confirmed: true,
            ..Default::default()
        };
        let target = crate::games::bladeball::target::CursorTarget {
            player_address: 2,
            character_address: 4,
            generation: 1,
            name: "other".into(),
            projected: false,
            screen: Default::default(),
            cursor: Default::default(),
            view_center: Default::default(),
            screen_distance: 0.0,
            sampled_at_ms: now_ms,
            position: Some(Vec3 { x: -209.85867, y: 27.219166, z: -76.907425 }),
        };
        engine.set_return_target(Some(&target));
        let mut ball = BallState {
            address: 1,
            name: "ball".into(),
            target: "local".into(),
            from: Some("other".into()),
            position: Vec3 { x: -211.09552, y: 26.451797, z: -77.61166 },
            reported_velocity: Vec3 { x: -623.30414, y: -57.528084, z: -88.04295 },
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: -418.6096, y: -61.179585, z: -49.90106 }),
            radius: 1.5,
            snapshot_consistent: true,
        };
        // contact came before the delayed target edge's visual return.
        if invalid != 1 {

            engine.observe_return_target(&ball, "local", 1.0, now_ms, now);
            assert!(engine.opponent_reached);

        }
        ball.position = Vec3 { x: -200.84526, y: 26.234919, z: -76.67282 };
        let mut motion = estimate(observed, closing(relative, observed), -2.53824, 0.004);
        motion.relative = relative;
        motion.distinct_segments = 3;
        match invalid {

            2 => engine.last_input_receipt.as_mut().unwrap().sequence = 656,
            3 => engine.last_input_receipt.as_mut().unwrap().sent = 0,
            4 => engine.input_ack_reason = "dispatch_context_changed",
            5 => engine.cooldown_rescue_generation = Some(375),
            6 => motion.observation_age_ms = 51.0,
            7 => motion.observed_ball_velocity = scale(observed, -1.0),
            _ => {}

        }
        assert_eq!(
            engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(138.05316)),
            invalid == 0
        );
        assert_eq!(engine.pass_generation, if invalid == 0 { 376 } else { 375 });
        assert!(!engine.sync_motion_return(
            &ball,
            "local",
            relative,
            Some(motion),
            Some(138.05316)
        ));

    }

}

#[test]
fn recorded_opponent_contact_recovers_a_consumed_target_edge_once() {

    let now = Instant::now();
    let relative = Vec3 { x: 3.9711304, y: 6.9654255, z: 101.36766 };
    let observed = Vec3 { x: -31.077335, y: 118.17632, z: -320.66647 };
    for invalid in 0..17 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            tracked_player_model: Some(3),
            last_action_at: Some(now),
            last_action_sequence: Some(83),
            last_input_receipt: Some(InputReceipt {
                sequence: 83,
                sent: 1,
                requested: 1,
                started_at_ms: 0,
                completed_at_ms: 0,
                completed_at: Some(now),
                dispatch_ms: 1.0,
                permit_us: 0,
                ownership_us: 0,
                send_us: 1_000,
                partial: false,
            }),
            pass_generation: 1025,
            fired_generation: Some(1025),
            pass_phase: PassPhase::OutboundProof,
            input_ack_state: InputAckState::PendingPrimary,
            departure_proven: true,
            outbound_motion_seen: true,
            opponent_reached: true,
            pass_min_distance: Some(3.277084),
            outbound_peak_distance: Some(105.511635),
            return_confirmed: true,
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: "ball".into(),
            target: "local".into(),
            from: Some("other".into()),
            position: relative,
            reported_velocity: observed,
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: -34.86636, y: 216.50288, z: -442.05096 }),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let mut motion = estimate(observed, closing(relative, observed), -3.82737, 0.017);
        motion.relative = relative;
        motion.distinct_segments = 3;
        if invalid >= 11 {

            engine.input_ack_state = InputAckState::Cancelled;
            engine.input_ack_reason = "local_parry_activated";
            engine.parry_accepted_sequence = Some(83);

        }
        match invalid {

            1 => engine.opponent_reached = false,
            2 => engine.last_input_receipt.as_mut().unwrap().sequence = 82,
            3 => engine.last_input_receipt.as_mut().unwrap().sent = 0,
            4 => engine.last_input_receipt.as_mut().unwrap().partial = true,
            5 => engine.tracked_ball = Some(2),
            6 => motion.observation_age_ms = 51.0,
            7 => motion.distinct_segments = 1,
            8 => {
                ball.command_velocity = ball.command_velocity.map(|velocity| scale(velocity, -1.0))
            }
            9 => engine.outbound_peak_distance = Some(length(relative)),
            10 => engine.cooldown_rescue_generation = Some(1025),
            12 => engine.parry_accepted_sequence = Some(82),
            13 => engine.input_ack_reason = "dispatch_context_changed",
            14 => engine.parry_accepted_sequence = None,
            15 => engine.opponent_reached = false,
            16 => engine.cooldown_rescue_generation = Some(1025),
            _ => {}

        }
        let returned = invalid == 0 || invalid == 11;
        assert_eq!(
            engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(106.1574)),
            returned,
            "invalid case {invalid}",
        );
        assert_eq!(engine.pass_generation, if returned { 1026 } else { 1025 });
        assert!(!engine.sync_motion_return(&ball, "local", relative, Some(motion), Some(106.1574)));

    }

}

#[test]
fn captured_motion_return_recovers_a_cycle_with_unchanged_roles_once() {

    let relative = Vec3 { x: 16.501785, y: -0.4657097, z: -39.94941 };
    let observed = Vec3 { x: -60.6496, y: 60.94671, z: 376.9016 };
    let now = Instant::now();
    for invalid in 0..13 {

        let mut engine = AutoParryEngine {
            tracked_player_model: Some(3),
            last_action_at: Some(now),
            parry_baseline: Some(ParrySample { model: 3, started: now, observed: now, parrying: Some(false) }),
            parry_sample: Some(ParrySample {
                model: 3,
                started: now + Duration::from_millis(1),
                observed: now + Duration::from_millis(2),
                parrying: Some(true),
            }),
            pass_generation: 650,
            pass_phase: PassPhase::OutboundProof,
            fired_generation: Some(650),
            input_ack_state: InputAckState::Acknowledged,
            departure_proven: true,
            outbound_motion_seen: true,
            pass_min_distance: Some(6.1584015),
            outbound_peak_distance: Some(48.86571),
            cooldown_outbound: Some(Vec3 { x: 460.18945, y: -19.0494, z: -1153.695 }),
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: String::new(),
            target: "local".to_string(),
            from: Some("other".to_string()),
            position: relative,
            reported_velocity: observed,
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: -421.9564, y: -20.928925, z: 900.75006 }),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let mut motion = estimate(observed, 372.14252, -5.639777, 0.017);
        motion.relative = relative;
        let mut opponent = Some(40.0);
        match invalid {

            1 => engine.outbound_peak_distance = Some(39.9),
            2 => motion.observation_age_ms = 51.0,
            3 => motion.latest.closing = -372.14252,
            4 => engine.cooldown_outbound = None,
            5 => engine.input_ack_state = InputAckState::PendingPrimary,
            6 => opponent = None,
            7 => motion.observed_ball_velocity = scale(observed, -1.0),
            8 => ball.snapshot_consistent = false,
            9 => engine.parry_sample.as_mut().unwrap().parrying = Some(false),
            10 => engine.parry_sample.as_mut().unwrap().parrying = None,
            11 => engine.parry_sample.as_mut().unwrap().model = 4,
            12 => engine.parry_sample.as_mut().unwrap().started = now,
            _ => {}

        }
        assert_eq!(
            engine.sync_motion_return(&ball, "local", relative, Some(motion), opponent),
            invalid == 0,
            "invalid case {invalid}",
        );
        assert_eq!(engine.pass_generation, if invalid == 0 { 651 } else { 650 });
        assert!(!engine.sync_motion_return(&ball, "local", relative, Some(motion), opponent));
        if invalid == 0 {

            assert!(!engine.hold_predictive_return(true, Some(motion), now));
            assert_eq!(engine.outbound_overlap_generation, Some(651));
            let sent = engine.record_dispatch(
                BallTelemetryDto { distance: Some(length(relative)), ..Default::default() },
                Ok(InputReceipt {
                    sequence: 83,
                    sent: 1,
                    requested: 1,
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: Some(now),
                    dispatch_ms: 1.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 1_000,
                    partial: false,
                }),
                now,
                true,
            );
            assert!(sent.predictive_return);
            assert!(engine.hold_predictive_return(
                true,
                Some(motion),
                now + Duration::from_millis(17)
            ));
            assert_eq!(engine.predictive_generation, Some(651));
            engine.pass_phase = PassPhase::OutboundProof;
            engine.departure_proven = true;
            engine.outbound_motion_seen = true;
            engine.pass_min_distance = Some(2.0);
            engine.outbound_peak_distance = Some(50.0);
            let mut outbound = motion;
            outbound.latest.closing = -372.14252;
            outbound.observed_ball_velocity = scale(observed, -1.0);
            let departed_at = now + Duration::from_millis(400);
            assert!(!engine.hold_predictive_return(false, Some(outbound), departed_at));
            engine.sync_target_pass(false, length(relative), departed_at);
            let edge_at = now + Duration::from_millis(546);
            assert!(engine.hold_predictive_return(true, Some(motion), edge_at));
            assert_eq!(engine.pass_generation, 651);
            assert_eq!(engine.fired_generation, Some(651));
            let mut input = FakeInput::default();
            let result = engine.dispatch_ready(
                BallTelemetryDto::default(),
                &AutoParrySettings::default(),
                FeatureActivity { external2_mode: true, ..Default::default() },
                &mut input,
                edge_at,
            );
            assert_eq!(result.decision, "duplicate_generation");
            assert_eq!(input.parries, 0);

        }

    }

}

#[test]
fn cooldown_return_needs_a_fresh_complete_cycle_and_clears_broken_evidence() {

    let relative = Vec3 { x: 12.0, y: 0.0, z: 0.0 };
    let outgoing = Vec3 { x: 200.0, y: 0.0, z: 0.0 };
    let incoming = Vec3 { x: -200.0, y: 0.0, z: 0.0 };
    for invalid in 0..8 {

        let mut engine = AutoParryEngine {
            pass_generation: 7,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(7),
            input_ack_state: InputAckState::Acknowledged,
            target_departed: true,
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

            0 => engine.fired_generation = Some(6),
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
        engine.fired_generation = Some(7);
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
        engine.target_departed = false;
        assert!(!engine.sync_cooldown_return(&ball, "local", relative));
        assert_eq!(engine.pass_generation, 7);
        engine.target_departed = true;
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
fn physical_departure_rearms_before_the_cooldown_clears() {

    let now = Instant::now();
    let relative = Vec3 { x: 12.0, y: 0.0, z: 0.0 };
    let outgoing = Vec3 { x: 200.0, y: 0.0, z: 0.0 };
    let incoming = Vec3 { x: -200.0, y: 0.0, z: 0.0 };
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(7),
        tracked_ball: Some(1),
        departure_proven: true,
        outbound_motion_seen: true,
        last_action_at: Some(now),
        input_ack_state: InputAckState::PendingPrimary,
        target_departed: true,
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
    engine.block_cooldown_known = false;
    ball.command_velocity = Some(incoming);
    assert!(engine.sync_cooldown_return(&ball, "local", relative));
    assert_eq!(engine.pass_generation, 8);

    engine.block_cooldown_active = false;
    assert!(!engine.sync_cooldown_return(&ball, "local", relative));
    assert_eq!(engine.pass_generation, 8);

}

#[test]
fn captured_cooldown_return_rearms_for_an_available_ability_rescue() {

    let relative = Vec3 { x: 12.404_572, y: -1.138_370_5, z: -20.307_415 };
    let mut engine = AutoParryEngine {
        pass_generation: 70,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(70),
        input_ack_state: InputAckState::Acknowledged,
        target_departed: true,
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
        reported_velocity: Vec3 { x: -26.482, y: 5.441, z: 42.733 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 220.847_38, y: -16.145_535, z: -362.345_67 }),
        radius: 1.5,
        snapshot_consistent: true,
    };

    assert!(!engine.sync_cooldown_return(&ball, "local", relative));
    assert!(engine.cooldown_outbound.is_some());

    ball.command_velocity = Some(Vec3 { x: -220.847_38, y: 16.145_535, z: 362.345_67 });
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
        let velocity = Vec3 { x: speed, y: 0.0, z: 0.0 };
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), velocity);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), velocity);
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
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

    let relative = Vec3 { x: 12.0, y: 0.0, z: 0.0 };
    let outbound = Vec3 { x: 300.0, y: 0.0, z: 0.0 };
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
        let relative = Vec3 { x: 20.0, y: 0.0, z: 0.0 };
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
