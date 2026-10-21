#[test]
fn confirmed_clash_queues_only_one_auto_parry_per_generation() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        clash_until: Some(now + clash_window),
        ..Default::default()
    };
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let mut input = FakeInput::default();
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: false,
        auto_curve: false,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto { clash_ready: true, would_fire: true, ..Default::default() };
    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    telemetry = engine.queue_intent(telemetry);
    assert!(engine.has_intent());
    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
    let mut repeated = BallTelemetryDto::default();

    assert_eq!(fired.decision, "fired");
    assert!(!engine.prepare_generation(&mut repeated, &settings, false));
    assert_eq!(repeated.decision, "input_unconfirmed");
    assert_eq!(input.parries, 1);

}

#[test]
fn stationary_target_flicker_never_rearms_a_committed_pass() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 5,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(5),
        ..Default::default()
    };
    engine.sync_stationary_target(false, false, 20.0, now);
    engine.sync_stationary_target(true, true, 10.0, now + Duration::from_millis(5));
    assert_eq!(engine.pass_generation, 5);
    assert_eq!(engine.fired_generation, Some(5));

    engine.sync_stationary_target(true, true, 10.0, now + Duration::from_millis(6));
    assert_eq!(engine.pass_generation, 5);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(5));

}

#[test]
fn command_reversal_rearms_once_after_distinct_changes() {

    let mut engine = AutoParryEngine {
        pass_generation: 17,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(17),
        pass_min_distance: Some(7.0),
        ..Default::default()
    };
    let relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let outbound = Vec3 { x: 400.0, y: 0.0, z: 0.0 };
    let inbound = Vec3 { x: -400.0, y: 0.0, z: 0.0 };

    engine.sync_command_pass(relative, Some(outbound), false);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    let returned = Vec3 { x: 8.0, y: 0.0, z: 0.0 };
    engine.sync_command_pass(returned, Some(inbound), true);

    assert_eq!(engine.pass_generation, 18);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
    assert!(engine.return_confirmed);

    engine.sync_command_pass(returned, Some(inbound), true);
    assert_eq!(engine.pass_generation, 18);

}

#[test]
fn same_target_physical_return_rearms_once_after_real_separation() {

    let mut engine = AutoParryEngine {
        pass_generation: 21,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(21),
        pass_min_distance: Some(7.0),
        last_local_target: true,
        ..Default::default()
    };
    let mut outbound = estimate(Vec3 { x: 400.0, y: 0.0, z: 0.0 }, -400.0, 3.0, 0.01);
    outbound.relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    engine.sync_pass(outbound, true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);

    let mut inbound = estimate(Vec3 { x: -400.0, y: 0.0, z: 0.0 }, 400.0, -2.0, 0.01);
    inbound.relative = Vec3 { x: 8.0, y: 0.0, z: 0.0 };
    engine.sync_pass(inbound, true);
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 22);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn dribble_protection_rearms_an_acknowledged_same_target_round_trip_once() {

    let returning = DribbleAssessment {
        observed_sequence: 3,
        observation_revision: 3,
        ball_generation: 1,
        support_mode: DribbleSupportMode::HeuristicOnly,
        ability_evidence: DribbleAbilityEvidence::Unknown,
        motion_phase: DribbleMotionPhase::ReturningCandidate,
        recommendation: DribbleRecommendation::ReevaluateNow,
        reason_code: "ability_return_observed",
        position_velocity: None,
        local_velocity: None,
        sampling_interval_ms: Some(20.0),
        partial_read: false,
        gap: false,
        hold_parry: false,
        return_ready: true,
        ability_name: Some("Dribble".to_string()),
        ability_policy: AbilityTakeoverPolicy::BallControl,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 44,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(44),
        input_ack_state: InputAckState::Acknowledged,
        pass_min_distance: Some(10.0),
        outbound_peak_distance: Some(14.0),
        departure_proven: false,
        last_local_target: true,
        ..Default::default()
    };

    assert!(!engine.sync_dribble_return(&returning, true, 13.5));
    assert_eq!(engine.pass_generation, 44);
    assert!(engine.sync_dribble_return(&returning, true, 12.0));
    assert_eq!(engine.pass_generation, 45);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
    assert!(!engine.sync_dribble_return(&returning, true, 12.0));
    assert_eq!(engine.pass_generation, 45);

    let mut fury = returning;
    fury.ability_name = Some("Slashes of Fury".to_string());
    engine.fired_generation = Some(45);
    engine.cooldown_rescue_generation = Some(45);
    engine.input_ack_state = InputAckState::PendingRescue;
    engine.pass_min_distance = Some(68.332664);
    engine.outbound_peak_distance = Some(190.75307);
    assert!(engine.sync_dribble_return(&fury, true, 190.587));
    assert_eq!(engine.pass_generation, 46);
    assert_eq!(engine.input_ack_state, InputAckState::Idle);
    assert!(!engine.sync_dribble_return(&fury, true, 180.0));

}

#[test]
fn terminal_fury_return_rearms_a_cancelled_q_rescue_once() {

    let now = Instant::now();
    let inbound_velocity = Vec3 { x: -650.0, y: 0.0, z: 0.0 };
    let mut inbound = estimate(inbound_velocity, 650.0, -8.0, 0.01);
    inbound.relative.x = 160.0;
    let mut engine = AutoParryEngine {
        pass_generation: 43,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(43),
        cooldown_rescue_generation: Some(43),
        input_ack_state: InputAckState::Cancelled,
        last_action_at: Some(now - Duration::from_secs(3)),
        block_cooldown_known: true,
        ..Default::default()
    };

    assert!(!engine.sync_fury_release(
        None,
        true,
        true,
        160.0,
        false,
        Some(inbound_velocity),
        Some(inbound),
    ));
    assert!(!engine.sync_fury_release(
        Some(now),
        true,
        false,
        160.0,
        false,
        Some(inbound_velocity),
        Some(inbound),
    ));
    assert!(!engine.sync_fury_release(
        Some(now),
        true,
        true,
        160.0,
        false,
        Some(Vec3 {
            x: 650.0,
            y: 0.0,
            z: 0.0
        }),
        Some(inbound),
    ));
    assert_eq!(engine.pass_generation, 43);
    assert!(engine.sync_fury_release(
        Some(now),
        true,
        true,
        160.0,
        false,
        Some(inbound_velocity),
        Some(inbound),
    ));
    assert_eq!(engine.pass_generation, 44);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.input_ack_state, InputAckState::Idle);
    assert!(!engine.sync_fury_release(
        Some(now),
        true,
        true,
        150.0,
        false,
        Some(inbound_velocity),
        Some(inbound),
    ));

    let settings = AutoParrySettings::default();
    let mut telemetry = BallTelemetryDto::default();
    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    let mut input = FakeInput::default();
    engine.queue_intent(telemetry);
    engine.dispatch_ready(
        BallTelemetryDto::default(),
        &settings,
        FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() },
        &mut input,
        Instant::now(),
    );
    assert_eq!(input.last_key, Some(settings.game_parry_key));

    for phase in [PassPhase::Committed, PassPhase::OutboundProof] {

        engine.pass_generation = 45;
        engine.pass_phase = phase;
        engine.fired_generation = Some(45);
        engine.cooldown_rescue_generation = Some(45);
        engine.input_ack_state = InputAckState::Cancelled;
        engine.last_action_at = Some(now);
        assert!(!engine.sync_fury_release(
            Some(now - Duration::from_secs(1)), true, true, 2.6589293, true, None, None,
        ));
        assert!(!engine.sync_fury_release(
            None, true, true, 2.6589293, true, None, None,
        ));
        assert!(!engine.sync_fury_release(
            Some(now), false, true, 2.6589293, true, None, None,
        ));
        assert!(!engine.sync_fury_release(
            Some(now), true, false, 2.6589293, true, None, None,
        ));
        assert!(engine.sync_fury_release(
            Some(now), true, true, 2.6589293, true,
            Some(Vec3 { x: 23.193928, y: 388.68866, z: -114.70985 }), None,
        ));
        assert_eq!(engine.pass_generation, 46);
        assert_eq!(engine.pass_phase, PassPhase::Armed);
        assert_eq!(engine.input_ack_state, InputAckState::Idle);
        assert!(!engine.sync_fury_release(
            Some(now), true, true, 2.6589293, true, None, None,
        ));

    }

}

#[test]
fn dribble_monitor_never_changes_the_pass_latch() {

    let returning = DribbleAssessment {
        observed_sequence: 3,
        observation_revision: 3,
        ball_generation: 1,
        support_mode: DribbleSupportMode::Shadow,
        ability_evidence: DribbleAbilityEvidence::Unknown,
        motion_phase: DribbleMotionPhase::ReturningCandidate,
        recommendation: DribbleRecommendation::ReevaluateNow,
        reason_code: "ability_return_observed",
        position_velocity: None,
        local_velocity: None,
        sampling_interval_ms: Some(20.0),
        partial_read: false,
        gap: false,
        hold_parry: false,
        return_ready: true,
        ability_name: Some("Dribble".to_string()),
        ability_policy: AbilityTakeoverPolicy::BallControl,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 46,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(46),
        input_ack_state: InputAckState::Acknowledged,
        pass_min_distance: Some(10.0),
        outbound_peak_distance: Some(14.0),
        departure_proven: true,
        last_local_target: true,
        ..Default::default()
    };

    assert!(!engine.sync_dribble_return(&returning, true, 12.0));
    assert_eq!(engine.pass_generation, 46);
    assert_eq!(engine.fired_generation, Some(46));

}

#[test]
fn target_return_waits_for_physical_reentry_when_direction_is_noisy() {

    let now = Instant::now();
    let inbound_velocity = Vec3 { x: -180.0, y: 0.0, z: 0.0 };
    let mut engine = AutoParryEngine {
        pass_generation: 23,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(23),
        pass_min_distance: Some(10.0),
        outbound_peak_distance: Some(50.0),
        departure_proven: true,
        outbound_motion_seen: true,
        outbound_velocity: Some(inbound_velocity),
        ..Default::default()
    };

    engine.sync_target_pass(false, 50.0, now);
    engine.sync_target_pass(true, 50.0, now + Duration::from_millis(2));
    assert_eq!(engine.pass_generation, 23);

    let mut inbound = estimate(inbound_velocity, 180.0, -1.8, 0.01);
    inbound.relative = Vec3 { x: 20.0, y: 0.0, z: 0.0 };
    engine.sync_pass(inbound, true);
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 24);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn same_target_distance_noise_cannot_fake_a_return() {

    let mut engine = AutoParryEngine {
        pass_generation: 22,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(22),
        pass_min_distance: Some(7.5),
        last_local_target: true,
        ..Default::default()
    };
    let mut outbound = estimate(Vec3 { x: 300.0, y: 0.0, z: 0.0 }, -300.0, 1.0, 0.01);
    outbound.relative = Vec3 { x: 8.0, y: 0.0, z: 0.0 };
    engine.sync_pass(outbound, true);

    let mut inbound = estimate(Vec3 { x: -300.0, y: 0.0, z: 0.0 }, 300.0, -0.4, 0.01);
    inbound.relative = Vec3 { x: 7.6, y: 0.0, z: 0.0 };
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 22);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert_eq!(engine.fired_generation, Some(22));

}

#[test]
fn same_target_command_reversal_rearms_after_physical_separation() {

    let mut engine = AutoParryEngine {
        pass_generation: 18,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(18),
        pass_min_distance: Some(7.0),
        last_local_target: true,
        ..Default::default()
    };
    let outbound_relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let inbound_relative = Vec3 { x: 8.0, y: 0.0, z: 0.0 };
    let outbound = Vec3 { x: 400.0, y: 0.0, z: 0.0 };
    let inbound = Vec3 { x: -400.0, y: 0.0, z: 0.0 };

    engine.sync_command_pass(outbound_relative, Some(outbound), true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    engine.sync_command_pass(inbound_relative, Some(inbound), true);

    assert_eq!(engine.pass_generation, 19);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn lag_ball_target_edge_alone_cannot_rearm() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 30,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(30),
        pass_min_distance: Some(7.0),
        outbound_peak_distance: Some(115.0),
        departure_proven: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 115.0, now);
    engine.sync_target_pass(true, 116.0, now + Duration::from_millis(7));

    assert_eq!(engine.pass_generation, 30);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert_eq!(engine.fired_generation, Some(30));

    let lingering_outbound = estimate(Vec3 { x: 350.0, y: 0.0, z: 0.0 }, -350.0, 3.5, 0.01);
    engine.sync_pass(lingering_outbound, true);
    assert_eq!(engine.pass_generation, 30);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);

    engine.sync_target_pass(true, 112.0, now + Duration::from_millis(8));
    assert_eq!(engine.pass_generation, 30);

}

#[test]
fn confirmed_target_cycle_needs_enough_physical_separation() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 40,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(40),
        pass_min_distance: Some(8.0),
        outbound_peak_distance: Some(8.3),
        departure_proven: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 8.3, now);
    engine.sync_target_pass(true, 7.0, now + Duration::from_millis(7));

    assert_eq!(engine.pass_generation, 40);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert_eq!(engine.fired_generation, Some(40));

}

#[test]
fn target_edge_with_tiny_distance_noise_cannot_rearm() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 6,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(6),
        pass_min_distance: Some(8.0),
        outbound_peak_distance: Some(8.4),
        departure_proven: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 8.4, now);
    engine.sync_target_pass(true, 8.3, now + Duration::from_millis(1));

    assert_eq!(engine.pass_generation, 6);
    assert_eq!(engine.fired_generation, Some(6));

}

#[test]
fn sustained_close_target_cycle_needs_velocity_proof() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 3,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(3),
        last_local_target: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 18.4, now);
    engine.sync_target_pass(true, 15.5, now + Duration::from_millis(32));

    assert_eq!(engine.pass_generation, 3);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(3));

}

#[test]
fn stable_target_handoff_never_rearms_without_outbound_motion() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 4,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(4),
        last_local_target: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 18.0, now);
    engine.sync_target_pass(true, 15.0, now + Duration::from_millis(63));
    assert_eq!(engine.pass_generation, 4);
    engine.sync_target_pass(true, 14.0, now + Duration::from_secs(1));

    assert_eq!(engine.pass_generation, 4);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(4));

}

#[test]
fn proven_outbound_target_return_rearms_after_four_milliseconds() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 12,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(12),
        pass_min_distance: Some(8.0),
        outbound_peak_distance: Some(30.0),
        departure_proven: true,
        last_local_target: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 30.0, now);
    engine.sync_target_pass(true, 20.0, now + Duration::from_millis(4));

    assert_eq!(engine.pass_generation, 13);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn short_or_far_target_cycles_cannot_rearm_on_target_edges() {

    let now = Instant::now();
    let mut short = AutoParryEngine {
        pass_generation: 5,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(5),
        last_local_target: true,
        ..Default::default()
    };
    short.sync_target_pass(false, 12.0, now);
    short.sync_target_pass(true, 11.0, now + Duration::from_millis(17));
    assert_eq!(short.pass_generation, 5);

    let mut far = AutoParryEngine {
        pass_generation: 6,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(6),
        last_local_target: true,
        ..Default::default()
    };
    far.sync_target_pass(false, 50.0, now);
    far.sync_target_pass(true, 45.0, now + Duration::from_millis(32));
    assert_eq!(far.pass_generation, 6);

}

#[test]
fn repeated_command_polls_are_not_distinct_evidence() {

    let mut engine = AutoParryEngine::default();
    let outbound = Vec3 { x: 400.0, y: 0.0, z: 0.0 };
    let inbound = Vec3 { x: -400.0, y: 0.0, z: 0.0 };

    assert!(engine.command_evidence_changed(Some(outbound)));
    assert!(!engine.command_evidence_changed(Some(outbound)));
    assert!(engine.command_evidence_changed(Some(inbound)));
    assert!(!engine.command_evidence_changed(Some(inbound)));

}

#[test]
fn command_target_flicker_without_reversal_cannot_rearm() {

    let mut engine = AutoParryEngine {
        pass_generation: 9,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(9),
        ..Default::default()
    };
    let relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let inbound = Vec3 { x: -300.0, y: 0.0, z: 0.0 };

    engine.sync_command_pass(relative, Some(inbound), false);
    engine.sync_command_pass(relative, Some(inbound), true);
    engine.sync_command_pass(relative, Some(inbound), true);

    assert_eq!(engine.pass_generation, 9);
    assert_eq!(engine.fired_generation, Some(9));

}

#[test]
fn command_departure_before_physical_turn_keeps_the_later_return() {

    let mut engine = AutoParryEngine {
        pass_generation: 3,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(3),
        pass_min_distance: Some(14.0),
        last_local_target: true,
        ..Default::default()
    };
    let now = Instant::now();
    engine.sync_target_pass(false, 13.57, now);
    engine.sync_command_pass(Vec3 { x: 13.57, y: 0.0, z: 0.0 }, Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 }), false);
    for (index, (distance, delta, closing, local)) in [
        (8.11, -5.46, 50.0, false),
        (8.40, 0.29, -12.0, true),
        (9.08, 0.68, -50.0, true),
        (10.40, 1.32, -50.0, true),
        (9.57, -0.83, 50.0, true),
    ]
    .into_iter()
    .enumerate()
    {

        let mut motion = estimate(Vec3 { x: -closing, y: 0.0, z: 0.0 }, closing, delta, 0.016);
        motion.relative.x = distance;
        engine.sync_target_pass(local, distance, now + Duration::from_millis(index as u64 * 16));
        engine.sync_pass(motion, local);
        assert_eq!(engine.pass_generation, if index == 4 { 4 } else { 3 });
        if index == 4 {

            engine.sync_pass(motion, local);
            assert_eq!(engine.pass_generation, 4);

        }

    }
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn an_outbound_command_and_target_flicker_cannot_use_old_inbound_distance_as_a_peak() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        pass_min_distance: Some(14.0),
        last_local_target: true,
        ..Default::default()
    };
    engine.sync_command_pass(Vec3 { x: 13.57, y: 0.0, z: 0.0 }, Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 }), false);
    for (index, distance) in [12.0, 10.0, 8.0, 7.0].into_iter().enumerate() {

        let mut motion = estimate(Vec3 { x: -50.0, y: 0.0, z: 0.0 }, 50.0, -2.0, 0.016);
        motion.relative.x = distance;
        engine.sync_target_pass(index % 2 == 1, distance, now);
        engine.sync_pass(motion, index % 2 == 1);
        assert_eq!(engine.pass_generation, 7);

    }

}

#[test]
fn moving_player_return_rearms_from_handoff_and_command_reversal() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 32,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(32),
        pass_min_distance: Some(25.0),
        last_local_target: true,
        ..Default::default()
    };
    engine.sync_target_pass(false, 24.47, now);
    engine.sync_command_pass(
        Vec3 { x: 23.37, y: 7.20, z: 0.73 },
        Some(Vec3 { x: 158.10, y: -20.67, z: -66.72 }),
        false,
    );
    let mut motion = estimate(Vec3 { x: -50.0, y: 0.0, z: 0.0 }, 50.0, -11.1, 0.198);
    motion.relative = Vec3 { x: -2.05, y: 13.05, z: 2.07 };
    engine.sync_pass(motion, false);
    assert_eq!(engine.pass_generation, 32);
    engine.sync_target_pass(true, length(motion.relative), now + Duration::from_millis(198));
    let incoming = Some(Vec3 { x: -1.48, y: -48.74, z: 27.11 });
    engine.sync_command_pass(motion.relative, incoming, true);
    assert_eq!(engine.pass_generation, 33);
    engine.sync_command_pass(motion.relative, incoming, true);
    assert_eq!(engine.pass_generation, 33);
    assert_eq!(engine.fired_generation, None);

}
use super::*;

#[test]
fn ball_role_transition_cannot_validate_the_previous_motion_sample() {

    struct TransitionProcess {
        inner: FakeProcess,
        flip: std::sync::atomic::AtomicBool,
        target: bool,
    }

    impl ProcessIo for TransitionProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            self.inner.read_bytes(address, buffer)?;
            if address == 0x8000 + offsets::primitive::position()
                && self.flip.swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                if self.target {
                    self.inner.set(0xa000 + 0x18, *b"enemy");
                } else {
                    self.inner.set(0xa058 + 0x18, *b"local");
                }
            }
            Ok(())

        }
    }

    for target in [true, false] {

        let now = Instant::now();
        let (inner, mut engine) = return_fixture(now, 70.0, 1, 1.0);
        inner.set(0x7000 + 0x38, 0x20000_usize);
        inner.set(0x20000, 0x20100_usize);
        inner.set(0x20008, 0x20110_usize);
        inner.set(0x20100, 0x20200_usize);
        inner.set(0x20210, 0xa000_usize);
        inner.set(0xa000, 0xc000_usize);
        inner.set(0xc008, *b"target");
        inner.set(0xc008 + offsets::misc::string_length(), 6_u64);
        inner.set(0xa058, 0xd000_usize);
        inner.set(0xd008, *b"from");
        inner.set(0xd008 + offsets::misc::string_length(), 4_u64);
        inner.set(0xa058 + 0x18, *b"enemy");
        inner.set(0xa058 + 0x18 + offsets::misc::string_length(), 5_u64);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.from_attribute = Some(0xa058);
        let process = TransitionProcess {
            inner,
            flip: std::sync::atomic::AtomicBool::new(true),
            target,
        };
        let mixed = reader::read_cached_ball(&process, cached, now).unwrap().unwrap();
        assert!(!mixed.snapshot_consistent, "target transition: {target}");
        assert_eq!(mixed.target, if target { "enemy" } else { "local" });
        let fresh = reader::read_cached_ball(&process, cached, now).unwrap().unwrap();
        assert!(fresh.snapshot_consistent);
        assert_eq!(fresh.target, mixed.target);

    }

}

#[test]
fn cached_alive_folder_cannot_override_dead_or_detached_humanoid() {

    let now = Instant::now();
    let (process, mut engine) = return_fixture(now, 30.0, 1, 1.0);
    assert!(engine.cache.read_player(&process, 0x1000, 0x2000, now).unwrap().unwrap().alive);
    for health in [0.0_f32, -1.0, f32::NAN, f32::INFINITY] {

        process.set(0xe000 + offsets::humanoid::health(), health);
        assert!(!engine.cache.read_player(&process, 0x1000, 0x2000, now).unwrap().unwrap().alive);

    }
    let telemetry = engine
        .evaluate(
            &process,
            0x1000,
            0x2000,
            Some(1.0),
            Some(300.0),
            &AutoParrySettings::default(),
            FeatureActivity {
                auto_parry: true,
                external2_mode: true,
                input_allowed: true,
                ..Default::default()
            },
            0.1,
            now,
        )
        .unwrap();
    assert_eq!(telemetry.decision, "local_player_inactive");
    assert!(!telemetry.local_alive && !telemetry.would_fire);
    process.set(0xe000 + offsets::humanoid::health(), 100.0_f32);
    assert!(engine.cache.read_player(&process, 0x1000, 0x2000, now).unwrap().unwrap().alive);
    process.set(0xe000 + offsets::instance::parent(), 0x50000_usize);
    assert!(!engine.cache.read_player(&process, 0x1000, 0x2000, now).unwrap().unwrap().alive);
    assert!(engine.cache.player.as_ref().unwrap().humanoid.is_none());

}

pub(crate) fn return_fixture(
    now: Instant,
    distance: f32,
    seed: u64,
    multiplier: f32,
) -> (FakeProcess, AutoParryEngine) {

    let process = FakeProcess::default();
    let position = Vec3 { x: distance, y: 0.0, z: 0.0 };
    process.set(0x6000 + offsets::instance::parent(), 0x1000_usize);
    let velocity = Vec3 { x: -100.0, y: 0.0, z: 0.0 };
    process.set(0x7000 + offsets::instance::parent(), 0x6000_usize);
    process.set(0x7000 + offsets::base_part::primitive(), 0x8000_usize);
    process.set(0xc000 + offsets::instance::parent(), 0x7000_usize);
    process.set(0xc000 + offsets::instance::class_descriptor(), 0x350000_usize);
    process.set(0x350000 + offsets::instance::class_name(), 0x351000_usize);
    process.set(0x351000, *b"LinearVelocity");
    process.set(0x351000 + offsets::misc::string_length(), 14_u64);
    process.set(0x3000 + offsets::instance::parent(), 0x4000_usize);
    process.set(0x4000 + offsets::instance::name_container(), 0x5000_usize);
    process.set(0x5000 + offsets::instance::name(), *b"Alive");
    process.set(0x5000 + offsets::instance::name() + offsets::misc::string_length(), 5_u64);
    process.set(0x8000 + offsets::primitive::position(), position);
    process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), velocity);
    process.set(0x9000 + 0x18, 1_u8);
    process.set(0xa000 + 0x18, *b"local");
    process.set(0xa000 + 0x18 + offsets::misc::string_length(), 5_u64);
    process.set(0xe000 + offsets::instance::parent(), 0x3000_usize);
    process.set(0xe000 + offsets::humanoid::health(), 100.0_f32);
    let mut engine = AutoParryEngine {
        cache: ReadCache {
            workspace: 0x1000,
            balls_folder: Some(0x6000),
            player: Some(CachedPlayer {
                local_player: 0x2000,
                model: 0x3000,
                alive_parent: Some(0x4000),
                humanoid: Some(0xe000),
                name: "local".to_string(),
                root_primitive: Some(0xb000),
                parry_primitive: None,
                collider_size: None,
                validated_at: now,
            }),
            ball: Some(CachedBall {
                folder: 0x6000,
                address: 0x7000,
                primitive: 0x8000,
                real_attribute: Some(0x9000),
                real_cache: None,
                target_attribute: Some(0xa000),
                target_cache: None,
                from_attribute: None,
                from_cache: None,
                target_resolved_at: now,
                linear_velocity: None,
                linear_velocity_scanned_at: now,
                name: "ball".to_string(),
                radius: 1.5,
                validated_at: now,
            }),
            ..Default::default()
        },
        tracked_player_model: Some(0x3000),
        tracked_ball: Some(0x7000),
        pass_generation: 7,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(7),
        pass_min_distance: Some(distance - 7.0),
        outbound_peak_distance: Some(distance + 2.0),
        departure_proven: true,
        outbound_motion_seen: true,
        last_local_target: true,
        accuracy_chance: Some(100),
        generation_curve_multiplier: Some(multiplier),
        rng_state: seed,
        ..Default::default()
    };
    for (age_ms, x) in [(40, distance), (20, distance + 2.0)] {
        engine.motion.push(
            0x7000,
            Vec3 { x, y: 0.0, z: 0.0 },
            Vec3::default(),
            Vec3 { x: 100.0, y: 0.0, z: 0.0 },
            now - Duration::from_millis(age_ms),
        );
    }
    (process, engine)

}

#[test]
fn command_return_waits_for_physical_turn_while_player_follows_ball() {

    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
    }
    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/physical_turn.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = return_fixture(now, 12.64, 1, 1.0);
    engine.motion.reset();
    engine.pass_phase = PassPhase::Armed;
    engine.reset_generation();
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 });
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut submitted = false;
    for frame in frames {

        let at = now + Duration::from_micros(frame.at_us);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 1.0, at).unwrap();
        // position-derived motion turns before the reported velocity does.
        if (50_000..175_000).contains(&frame.at_us) {
            assert!(
                !telemetry.would_fire,
                "premature at {}: {telemetry:?}; motion={:?}",
                frame.at_us,
                engine.motion.estimate(at)
            );
        } else if frame.at_us >= 188_000 {
            submitted |= telemetry.would_fire;
        }

    }
    assert!(
        submitted,
        "the actual return must become eligible before contact"
    );

}

#[test]
fn target_handoff_rechecks_an_already_reversed_command() {

    let now = Instant::now();
    let (process, mut engine) = return_fixture(now, 10.0, 1, 1.0);
    let inbound = Vec3 { x: -100.0, y: 0.0, z: 0.0 };
    engine.motion.reset();
    engine.pass_min_distance = Some(10.0);
    engine.outbound_peak_distance = Some(10.0);
    engine.outbound_velocity = Some(scale(inbound, -1.0));
    engine.last_command_velocity = Some(inbound);
    engine.last_local_target = false;
    engine.target_departed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    process.set(0xc000 + offsets::linear_velocity::vector_velocity(), inbound);
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let returned = engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 1.0, now).unwrap();
    assert!(returned.local_target && returned.snapshot_consistent);
    assert_eq!(returned.pass_generation, 8);
    assert!(engine.fired_generation.is_none());
    let repeated = engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 1.0, now).unwrap();
    assert_eq!(repeated.pass_generation, 8);

}

#[test]
fn motion_already_outbound_at_submission_cannot_rearm_the_same_return() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 31,
        pass_phase: PassPhase::OutboundProof,
        pass_min_distance: Some(12.82),
        outbound_peak_distance: Some(25.20),
        departure_proven: true,
        last_local_target: true,
        ..Default::default()
    };
    for (age, distance) in [(10, 24.40), (0, 25.20)] {
        engine.motion.push(
            1,
            Vec3 { x: distance, y: 0.0, z: 0.0 },
            Vec3::default(),
            Vec3 { x: 80.0, y: 0.0, z: 0.0 },
            now - Duration::from_millis(age),
        );
    }
    let telemetry = BallTelemetryDto { distance: Some(25.20), ..Default::default() };
    engine.dispatch_ready(
        telemetry,
        &AutoParrySettings::default(),
        FeatureActivity { external2_mode: true, ..Default::default() },
        &mut FakeInput::default(),
        now,
    );
    for (distance, radial, delta) in [
        (25.91, -80.0, 0.71),
        (27.14, -80.0, 1.23),
        (26.43, 80.0, -0.71),
        (24.20, 80.0, -2.23),
    ] {

        let mut motion = estimate(Vec3 { x: -radial, y: 0.0, z: 0.0 }, radial, delta, 0.01);
        motion.relative.x = distance;
        engine.sync_pass(motion, true);
        assert_eq!(engine.pass_generation, 31);
        assert_eq!(engine.fired_generation, Some(31));

    }
    let mut outbound = estimate(Vec3 { x: 80.0, y: 0.0, z: 0.0 }, -80.0, 3.57, 0.02);
    outbound.relative.x = 30.0;
    engine.sync_pass(outbound, false);
    let mut returned = estimate(Vec3 { x: -80.0, y: 0.0, z: 0.0 }, 80.0, -2.0, 0.02);
    returned.relative.x = 28.0;
    engine.sync_pass(returned, true);
    assert_eq!(engine.pass_generation, 32);

}

#[test]
fn inbound_command_and_unchanged_target_reject_a_second_physical_turn() {

    let mut engine = AutoParryEngine {
        pass_generation: 74,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(74),
        pass_min_distance: Some(14.221_263),
        last_local_target: true,
        input_ack_state: InputAckState::PendingPrimary,
        last_command_velocity: Some(Vec3 { x: -173.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    for (distance, radial, delta) in [
        (14.604_876, -43.0, 0.383_613),
        (17.0, -60.0, 2.395_124),
        (15.332_269, 80.0, -1.667_731),
        (12.35, 150.0, -2.982_269),
    ] {

        let mut motion = estimate(Vec3 { x: -radial, y: 0.0, z: 0.0 }, radial, delta, 0.01);
        motion.relative.x = distance;
        engine.sync_pass(motion, true);
        assert_eq!(engine.pass_generation, 74);
        assert_eq!(engine.pass_phase, PassPhase::Committed);
        assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);

    }

}

#[test]
fn return_tick_waits_for_the_accuracy_deadline_regardless_of_randomized_radius() {

    let now = Instant::now();
    let settings = AutoParrySettings {
        accuracy: 1.050_707,
        min_curve_multiplier: 0.61,
        max_curve_multiplier: 1.46,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        randomized_curve_multiplier: true,
        input_allowed: true,
        ..Default::default()
    };
    for (distance, expected_ready) in [(52.0, false), (14.0, true)] {
        for (seed, previous_multiplier) in [(0xa5a5_1f1f_c3c3_7878, 0.61), (1, 1.46)] {
            for sparse in [false, true] {

                let (process, mut engine) = return_fixture(now, distance, seed, previous_multiplier);
                if sparse {

                    engine.motion.reset();
                    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
                    process
                        .set(0xc000 + offsets::linear_velocity::vector_velocity(), Vec3 { x: -100.0, y: 0.0, z: 0.0 });

                }
                let first = engine
                    .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
                    .unwrap();
                assert_eq!(first.pass_generation, 8);
                assert!(first.real_ball && first.local_target && first.snapshot_consistent);
                assert_eq!(
                    first.would_fire, expected_ready,
                    "first return decision: {first:?}"
                );
                assert_eq!(engine.has_intent(), expected_ready);
                let first_multiplier = first.curve_multiplier;
                let repeated = engine
                    .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
                    .unwrap();
                assert_eq!(first_multiplier, engine.generation_curve_multiplier);
                assert_eq!(first_multiplier, repeated.curve_multiplier);
                assert_eq!(first.trigger_distance, repeated.trigger_distance);
                assert_eq!(first.would_fire, repeated.would_fire);
                if expected_ready {

                    let mut input = FakeInput::default();
                    let submitted = engine.dispatch_ready(repeated, &settings, activity, &mut input, now);
                    assert_eq!(submitted.decision, "input_unconfirmed");
                    assert_eq!(input.parries, 1);

                }
                let rng_after_choice = engine.rng_state;
                for _ in 0..10 {

                    let repeated = engine
                        .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
                        .unwrap();
                    assert_eq!(repeated.pass_generation, 8);
                    assert_eq!(repeated.curve_multiplier, first_multiplier);
                    assert_eq!(engine.rng_state, rng_after_choice);
                    assert!(!engine.has_intent());

                }

            }
        }
    }

}

#[test]
fn return_tick_reports_the_offset_that_selected_its_radius() {

    let now = Instant::now();
    let settings = AutoParrySettings {
        accuracy: 1.050_707,
        humanizer_distance_min: -2,
        humanizer_distance_max: 2,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        humanizer: true,
        input_allowed: true,
        ..Default::default()
    };
    let (process, mut engine) = return_fixture(now, 45.0, 1, 1.0);
    engine.humanizer_distance = 2.0;
    let first = engine
        .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
        .unwrap();
    assert_eq!(first.pass_generation, 8);
    let offset = first.humanizer_offset_studs.unwrap();
    assert!((-2.0..=2.0).contains(&offset));
    assert!((first.trigger_distance.unwrap() - 41.874_86 - offset.max(0.0)).abs() < 0.001);
    assert!(!first.would_fire);
    assert!(!engine.has_intent());
    let repeated = engine
        .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
        .unwrap();
    assert_eq!(
        first.humanizer_offset_studs,
        repeated.humanizer_offset_studs
    );
    assert_eq!(first.trigger_distance, repeated.trigger_distance);
    assert_eq!(first.would_fire, repeated.would_fire);

}

#[test]
fn return_tick_does_not_create_a_new_pass_from_target_flicker() {

    let now = Instant::now();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        randomized_curve_multiplier: true,
        input_allowed: true,
        ..Default::default()
    };
    let (process, mut engine) = return_fixture(now, 30.0, 1, 1.0);
    engine.pass_phase = PassPhase::Committed;
    engine.departure_proven = false;
    engine.outbound_peak_distance = None;
    engine.motion.reset();
    let rng_before = engine.rng_state;
    for target in [*b"other", *b"local", *b"other", *b"local"] {

        process.set(0xa000 + 0x18, target);
        engine.cache.last_ball_scan = Some(now);
        let observation = engine
            .evaluate(&process, 0x1000, 0x2000, Some(50.0), Some(144.0), &settings, activity, 1.0, now)
            .unwrap();
        assert!(observation.real_ball && observation.snapshot_consistent);
        assert_eq!(observation.pass_generation, 7);
        assert_eq!(engine.fired_generation, Some(7));
        assert_eq!(engine.rng_state, rng_before);
        assert!(!engine.has_intent());

    }

}

#[test]
fn cached_ball_scan_tracks_markers_targets_and_removed_children() {

    let process = FakeProcess::default();
    let now = Instant::now();
    let folder = 0x1000;
    process.set(folder + offsets::instance::children_start(), 0x2000_usize);
    process.set(0x2000, 0x2100_usize);
    process.set(0x2000 + offsets::instance::children_end(), 0x2120_usize);
    for (index, base) in [0x10000_usize, 0x20000].into_iter().enumerate() {

        process.set(0x2100 + index * 0x10, base);
        process.set(base + offsets::instance::parent(), folder);
        process.set(base + offsets::instance::class_descriptor(), base + 0x1000);
        process.set(base + 0x1000 + offsets::instance::class_name(), base + 0x1100);
        process.set(base + 0x1100, *b"Part");
        process.set(base + 0x1100 + offsets::misc::string_length(), 4_u64);
        process.set(base + offsets::base_part::primitive(), base + 0x2000);
        process.set(base + 0x2000 + offsets::primitive::position(), Vec3 { x: 20.0, y: 1.0, z: 0.0 });
        process.set(base + 0x38, base + 0x3000);
        process.set(base + 0x3000, base + 0x3100);
        process.set(base + 0x3008, base + 0x3110);
        process.set(base + 0x3100, base + 0x3200);
        process.set(base + 0x3200, base + 0x4000);
        process.set(base + 0x3208, base + 0x40b0);
        process.set(base + 0x4000, base + 0x5000);
        process.set(base + 0x5008, *b"realBall");
        process.set(base + 0x5008 + offsets::misc::string_length(), 8_u64);
        process.set(base + 0x4018, u8::from(index == 0));
        process.set(base + 0x4058, base + 0x5100);
        process.set(base + 0x5108, *b"target");
        process.set(base + 0x5108 + offsets::misc::string_length(), 6_u64);
        process.set(base + 0x4070, *b"other");
        process.set(base + 0x4070 + offsets::misc::string_length(), 5_u64);

    }
    let mut candidates = std::collections::HashMap::new();
    let mut markers = std::collections::HashMap::new();
    assert_eq!(
        scan_ball(
            &process,
            folder,
            Some("local"),
            now,
            &mut candidates,
            &mut markers
        )
        .unwrap()
        .unwrap()
        .address,
        0x10000
    );
    process.set(0x20000 + 0x4018, 1_u8);
    process.set(0x20000 + 0x4070, *b"local");
    assert_eq!(
        scan_ball(
            &process,
            folder,
            Some("local"),
            now,
            &mut candidates,
            &mut markers
        )
        .unwrap()
        .unwrap()
        .address,
        0x20000
    );
    process.set(0x2000 + offsets::instance::children_end(), 0x2110_usize);
    assert_eq!(
        scan_ball(
            &process,
            folder,
            Some("local"),
            now,
            &mut candidates,
            &mut markers
        )
        .unwrap()
        .unwrap()
        .address,
        0x10000
    );
    assert!(!candidates.contains_key(&0x20000));
    assert!(!markers.contains_key(&0x20000));

}

#[test]
fn missing_runtime_is_an_absent_observation() {

    let process = FakeProcess::default();
    process.set(0x1000 + offsets::instance::children_start(), 0x2000_usize);
    process.set(0x2000, 0x2100_usize);
    process.set(0x2000 + offsets::instance::children_end(), 0x2100_usize);
    assert!(find_runtime(&process, 0x1000).is_none());

}
