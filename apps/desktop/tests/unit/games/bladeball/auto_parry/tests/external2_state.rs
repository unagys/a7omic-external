#[test]
fn denied_keyboard_dispatch_clears_pressed_state() {

    let mut input = WindowsInput::default();

    assert!(
        input
            .send_input(InputRequest::Parry {
                press: InputPress::NoHold,
                mode: InputMode::Normal,
                parry_type: ParryType::Keyboard,
                key: 0x46,
            })
            .is_err()
    );
    assert!(!input.keyboard_held());

}

pub(super) fn estimate(velocity: Vec3, closing: f32, delta: f32, dt: f32) -> MotionEstimate {

    MotionEstimate {
        relative: Vec3 { x: 20.0, y: 0.0, z: 0.0 },
        previous_relative: Some(Vec3 { x: 21.0, y: 0.0, z: 0.0 }),
        paced_velocity: velocity,
        latest_velocity: velocity,
        fast_velocity: velocity,
        raw_velocity: None,
        player_velocity: Vec3::default(),
        observed_ball_velocity: velocity,
        derived_speed: length(velocity),
        relative_speed: length(velocity),
        closing_speed: closing,
        closing_high: closing,
        sigma_velocity: 0.0,
        observation_age_ms: 0.0,
        replication_interval_ms: dt * 1_000.0,
        confidence: 1.0,
        distinct_segments: 3,
        span_ms: 30.0,
        reported_trusted: false,
        latest: physics::SegmentEvidence {
            velocity,
            speed: length(velocity),
            closing,
            distance_delta: delta,
            dt,
        },
        lateral_acceleration: Vec3::default(),
        closing_acceleration_high: 0.0,
    }

}

#[test]
fn target_flicker_cannot_rearm_a_committed_pass() {

    let mut engine = AutoParryEngine {
        tracked_ball: Some(1),
        pass_generation: 4,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(4),
        ..Default::default()
    };
    let inbound = estimate(Vec3 { x: -300.0, y: 0.0, z: 0.0 }, 300.0, -3.0, 0.01);
    engine.sync_pass(inbound, false);
    engine.sync_pass(inbound, true);
    assert_eq!(engine.pass_generation, 4);
    assert_eq!(engine.fired_generation, Some(4));

}

#[test]
fn external2_disables_ambiguous_retry_without_mutating_generic_recovery() {

    let settings = AutoParrySettings {
        tuning: AutoParryTuningSettings { recovery_enabled: false, ..Default::default() },
        ..Default::default()
    };
    let mut engine = AutoParryEngine::default();

    engine.sync_tuning(&settings, true);

    assert!(!engine.tuning.recovery_enabled);
    assert_eq!(engine.recovery_retry_limit, 0);

}

#[test]
fn external2_keeps_legacy_recovery_tuning_without_enabling_unknown_retries() {

    let settings = AutoParrySettings {
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: 99,
            recovery_normal_delay_ms: 99,
            recovery_deadline_ms: 99.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut engine = AutoParryEngine::default();

    engine.sync_tuning(&settings, true);

    assert!(engine.tuning.recovery_enabled);
    assert_eq!(engine.tuning.recovery_delay_ms, 99);
    assert_eq!(engine.tuning.recovery_normal_delay_ms, 99);
    assert_eq!(engine.tuning.recovery_deadline_ms, 99.0);
    assert_eq!(engine.recovery_retry_limit, 0);

}

#[test]
fn external2_keeps_unknown_input_committed_inside_the_terminal_window() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        recovery_retry_limit: 1,
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        tuning: AutoParryTuningSettings { recovery_enabled: false, ..Default::default() },
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms - 1)),
    ));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.075),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms)),
    ));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms)),
    ));
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.unaccepted_retries, 0);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        20.0,
        300.0,
        true,
        Some(0.030),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms) * 2),
    ));

}

#[test]
fn cooldown_edge_does_not_ack_after_small_distance_noise() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 34,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(34),
        last_action_at: Some(now),
        committed_distance: Some(11.87),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        ..Default::default()
    };
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        12.11,
        66.12,
        false,
        Some(0.107),
        now + Duration::from_millis(62),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    engine.block_cooldown_active = true;
    engine.update_input_ack(now + Duration::from_millis(75));
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    assert_eq!(engine.unaccepted_retries, 0);

}

#[test]
fn external2_outbound_proof_keeps_unconfirmed_physical_ack_pending() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        recovery_retry_limit: 1,
        input_ack_state: InputAckState::PendingPrimary,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: external2_ack_delay_ms,
            recovery_deadline_ms: external2_recovery_deadline_ms,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.150),
        now + Duration::from_millis(50),
    ));
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.unaccepted_retries, 0);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);

}

#[test]
fn external2_never_rearms_from_elapsed_time_alone() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        last_local_target: true,
        ..Default::default()
    };

    engine.sync_target_pass(true, 20.0, now + Duration::from_secs(5));
    engine.sync_stationary_target(true, false, 20.0, now + Duration::from_secs(5));

    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(7));

}

#[test]
fn external2_rearms_immediately_after_a_proven_round_trip() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        pass_min_distance: Some(5.0),
        ..Default::default()
    };
    let mut outbound = estimate(Vec3 { x: 300.0, y: 0.0, z: 0.0 }, -300.0, 10.0, 0.01);
    outbound.relative.x = 40.0;
    outbound.previous_relative = Some(Vec3 { x: 30.0, y: 0.0, z: 0.0 });
    let mut inbound = estimate(Vec3 { x: -300.0, y: 0.0, z: 0.0 }, 300.0, -10.0, 0.01);
    inbound.relative.x = 20.0;
    inbound.previous_relative = Some(Vec3 { x: 30.0, y: 0.0, z: 0.0 });

    engine.sync_pass(outbound, true);
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 8);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn external2_target_change_without_motion_cannot_rearm() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 12,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(12),
        last_action_at: Some(now),
        last_local_target: true,
        ..Default::default()
    };

    engine.sync_target_pass(false, 30.0, now + Duration::from_millis(25));
    engine.sync_target_pass(true, 28.0, now + Duration::from_millis(50));

    assert_eq!(engine.pass_generation, 12);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(12));

}

#[test]
fn recognized_block_cooldown_stops_recovery_without_acknowledging() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        recovery_retry_limit: 4,
        block_cooldown_known: true,
        block_cooldown_active: true,
        input_ack_state: InputAckState::PendingPrimary,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: 18,
            recovery_deadline_ms: 75.0,
            ..Default::default()
        },
        ..Default::default()
    };

    engine.update_input_ack(now + Duration::from_millis(1));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        20.0,
        300.0,
        true,
        Some(0.030),
        now + Duration::from_millis(50),
    ));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.unaccepted_retries, 0);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);

}

#[test]
fn external2_preexisting_cooldown_is_not_a_false_ack() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        block_cooldown_active: true,
        ..Default::default()
    };

    engine.update_input_ack(now + Duration::from_millis(1));

    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);

}

#[test]
fn external2_unknown_cooldown_cannot_ack_or_unlock_a_retry() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: false,
        block_cooldown_active: false,
        tuning: AutoParryTuningSettings { recovery_enabled: false, ..Default::default() },
        ..Default::default()
    };

    engine.update_input_ack(now + Duration::from_millis(35));
    let recovered = engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms)),
    );

    assert!(!recovered);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    assert_eq!(engine.fired_generation, Some(7));

}

#[test]
fn cooldown_edge_cannot_cancel_a_ready_retry() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        fired_generation: None,
        input_ack_state: InputAckState::RetryReady,
        block_cooldown_known: true,
        block_cooldown_active: true,
        intent_ready: true,
        ..Default::default()
    };

    engine.update_input_ack(now);

    assert_eq!(engine.input_ack_state, InputAckState::RetryReady);
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert!(engine.has_intent());

}

#[test]
fn external2_unknown_primary_keeps_coherent_telemetry_until_response() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: external2_ack_delay_ms,
            recovery_normal_delay_ms: external2_ack_delay_ms,
            recovery_deadline_ms: external2_recovery_deadline_ms,
            ..Default::default()
        },
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    let mut input = FakeInput::default();
    let mut telemetry = BallTelemetryDto {
        distance: Some(55.0),
        pass_generation: 7,
        ..Default::default()
    };

    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    let primary = engine.queue_intent(telemetry);
    let primary = engine.dispatch_ready(primary, &settings, activity, &mut input, now);

    assert_eq!(primary.decision, "input_unconfirmed");
    assert_eq!(primary.input_ack_state, "input_unconfirmed");
    assert_eq!(primary.action_sequence, Some(1));
    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_waiting_for_parry_ack")
    );
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(external2_ack_delay_ms)),
    ));

    let mut pending = primary;
    pending.distance = Some(30.0);
    assert!(!engine.prepare_generation(&mut pending, &settings, false));
    engine.update_input_ack(now + Duration::from_millis(120));
    engine.apply_generation_telemetry(&mut pending);
    assert_eq!(pending.input_ack_state, "input_unconfirmed");
    assert_eq!(pending.input_retry_count, 0);
    assert_eq!(pending.action_sequence, Some(1));
    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_waiting_for_parry_ack")
    );
    engine.block_cooldown_active = true;
    engine.update_input_ack(now + Duration::from_millis(137));
    engine.apply_generation_telemetry(&mut pending);
    assert_eq!(pending.input_ack_state, "input_unconfirmed");
    assert_eq!(input.external2_parries, 1);

}

#[test]
fn a_slow_native_send_does_not_expire_the_ack_window_before_completion() {

    let started = Instant::now();
    let completed = started + Duration::from_millis(300);
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        recovery_retry_limit: 1,
        ..Default::default()
    };
    let mut input = FakeInput { completed_at: Some(completed), ..Default::default() };
    let primary = engine.dispatch_ready(
        BallTelemetryDto { distance: Some(55.0), ..Default::default() },
        &AutoParrySettings::default(),
        FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() },
        &mut input,
        started,
    );
    assert_eq!(primary.decision, "input_unconfirmed");
    assert_eq!(engine.last_action_at, Some(completed));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        completed + Duration::from_millis(u64::from(external2_ack_delay_ms - 1)),
    ));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        completed + Duration::from_millis(u64::from(external2_ack_delay_ms)),
    ));

}

#[test]
fn external2_invalid_context_cancels_unconfirmed_recovery() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(55.0),
        input_ack_state: InputAckState::PendingPrimary,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: external2_ack_delay_ms,
            recovery_normal_delay_ms: external2_ack_delay_ms,
            recovery_deadline_ms: external2_recovery_deadline_ms,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        true,
        false,
        true,
        30.0,
        300.0,
        true,
        Some(0.030),
        now + Duration::from_millis(35),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);

    engine.input_ack_state = InputAckState::PendingPrimary;
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        false,
        30.0,
        300.0,
        true,
        Some(0.030),
        now + Duration::from_millis(35),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);

}

#[test]
fn external2_auto_spam_stops_for_cooldown_and_unresolved_ack() {

    let mut engine = AutoParryEngine {
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        ..Default::default()
    };

    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_waiting_for_parry_ack")
    );
    engine.block_cooldown_active = true;
    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_blocked_by_cooldown")
    );
    engine.block_cooldown_active = false;
    engine.input_ack_state = InputAckState::Acknowledged;
    assert_eq!(engine.auto_spam_suppression(), None);
    engine.input_ack_state = InputAckState::Exhausted;
    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_waiting_for_parry_ack")
    );

}

#[test]
fn outbound_overlap_started_locally_consumes_its_delayed_target_edge() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 41,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(41),
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        local_target: true,
        distance: Some(5.6),
        pass_generation: 41,
        pass_phase: "outbound_proof".to_string(),
        ..Default::default()
    };

    assert!(engine.arm_outbound_overlap(&mut telemetry, now));
    assert_eq!(engine.pass_generation, 42);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert!(telemetry.predictive_return);
    assert_eq!(telemetry.target_state, "predicted_return");

    engine.fired_generation = Some(42);
    engine.predictive_generation = Some(42);
    engine.pass_phase = PassPhase::Committed;
    engine.input_ack_state = InputAckState::PendingPrimary;
    assert!(engine.hold_predictive_return(true, None, now + Duration::from_millis(1),));
    assert!(!engine.outbound_overlap_departed);
    assert!(engine.hold_predictive_return(false, None, now + Duration::from_millis(20),));
    assert!(engine.outbound_overlap_departed);
    assert!(engine.hold_predictive_return(true, None, now + Duration::from_millis(60),));
    assert!(!engine.predictive_return);
    assert_eq!(engine.predictive_generation, None);
    assert_eq!(engine.outbound_overlap_generation, None);
    assert_eq!(engine.pass_generation, 42);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(42));
    assert!(engine.return_confirmed);

    let mut input = FakeInput::default();
    let result = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &AutoParrySettings::default(),
        FeatureActivity { external2_mode: true, ..Default::default() },
        &mut input,
        now + Duration::from_millis(60),
    );
    assert_eq!(result.decision, "duplicate_generation");
    assert_eq!(input.parries, 0);

}

#[test]
fn predictive_bounce_keeps_its_delayed_target_edge() {

    let now = Instant::now();
    for edge_arrives in [true, false] {

        let mut engine = AutoParryEngine {
            pass_generation: 42,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(42),
            predictive_generation: Some(42),
            predictive_return: true,
            input_ack_state: InputAckState::PendingPrimary,
            pass_min_distance: Some(24.333778),
            ..Default::default()
        };
        let mut outbound = estimate(Vec3 { x: 500.0, y: 0.0, z: 0.0 }, -500.0, 6.0, 0.017);
        outbound.relative.x = 6.987;
        assert!(!engine.hold_predictive_return(false, Some(outbound), now));
        assert_eq!(engine.predictive_generation, Some(42));
        engine.sync_pass(outbound, false);
        outbound.relative.x = 21.341349;
        assert!(!engine.hold_predictive_return(false, Some(outbound), now));
        engine.sync_pass(outbound, false);

        if edge_arrives {

            assert!(engine.hold_predictive_return(true, Some(outbound), now));
            assert_eq!(engine.pass_generation, 42);
            assert_eq!(engine.fired_generation, Some(42));
            let mut input = FakeInput::default();
            let result = engine.dispatch_ready(
                BallTelemetryDto::default(),
                &AutoParrySettings::default(),
                FeatureActivity { external2_mode: true, ..Default::default() },
                &mut input,
                now,
            );
            assert_eq!(result.decision, "duplicate_generation");
            assert_eq!(input.parries, 0);

        } else {

            let mut inbound = estimate(Vec3 { x: -500.0, y: 0.0, z: 0.0 }, 500.0, -11.0, 0.017);
            inbound.relative.x = 10.0;
            assert!(engine.hold_predictive_return(false, Some(inbound), now));
            assert_eq!(engine.predictive_generation, Some(42));
            // a self-curve must keep the spent input until opponent contact proves another trip.
            engine.opponent_reached = true;
            assert!(!engine.hold_predictive_return(false, Some(inbound), now));
            assert_eq!(engine.predictive_generation, None);

        }

    }

}

#[test]
fn outbound_overlap_started_away_consumes_its_delayed_target_edge() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 51,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(51),
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        local_target: false,
        distance: Some(5.6),
        pass_generation: 51,
        pass_phase: "outbound_proof".to_string(),
        ..Default::default()
    };

    assert!(engine.arm_outbound_overlap(&mut telemetry, now));
    assert_eq!(engine.pass_generation, 52);
    assert!(engine.outbound_overlap_departed);

    engine.fired_generation = Some(52);
    engine.predictive_generation = Some(52);
    assert!(engine.hold_predictive_return(true, None, now + Duration::from_millis(40),));
    assert_eq!(engine.pass_generation, 52);
    assert_eq!(engine.fired_generation, Some(52));
    assert!(!engine.predictive_return);
    assert_eq!(engine.predictive_generation, None);

}

#[test]
fn proven_target_departure_arms_overlap_after_the_physical_turn() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 180,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(180),
        input_ack_state: InputAckState::Cancelled,
        outbound_motion_seen: true,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        local_player: Some("7IAN_DDANGKONG".to_string()),
        from: Some("7IAN_DDANGKONG".to_string()),
        local_target: false,
        distance: Some(5.946_894_6),
        pass_generation: 180,
        pass_phase: "outbound_proof".to_string(),
        outbound_motion_seen: true,
        input_ack_state: "input_recovery_cancelled".to_string(),
        ..Default::default()
    };

    assert!(engine.arm_outbound_overlap(&mut telemetry, now));
    assert_eq!(engine.pass_generation, 181);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert!(engine.predictive_return);
    assert_eq!(telemetry.target_state, "predicted_return");

    let mut unproven = AutoParryEngine {
        pass_generation: 180,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(180),
        input_ack_state: InputAckState::Cancelled,
        outbound_motion_seen: true,
        ..Default::default()
    };
    let mut wrong_origin = BallTelemetryDto { from: Some("other".to_string()), ..telemetry };
    assert!(!unproven.arm_outbound_overlap(&mut wrong_origin, now));

}
use super::*;
