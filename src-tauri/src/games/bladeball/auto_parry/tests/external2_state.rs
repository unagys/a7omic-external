#[test]
fn denied_keyboard_dispatch_clears_pressed_state() {
    let mut input = WindowsInput::default();

    assert!(
        input
            .send_input(InputRequest::Parry {
                mode: InputMode::Normal,
                parry_type: ParryType::Keyboard,
                key: 0x46,
            })
            .is_err()
    );
    assert!(!input.keyboard_pressed.load(Ordering::Acquire));
}

pub(super) fn estimate(velocity: Vec3, closing: f32, delta: f32, dt: f32) -> MotionEstimate {
    MotionEstimate {
        relative: Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        },
        previous_relative: Some(Vec3 {
            x: 21.0,
            y: 0.0,
            z: 0.0,
        }),
        paced_velocity: velocity,
        latest_velocity: velocity,
        fast_velocity: velocity,
        raw_velocity: None,
        player_velocity: Vec3::default(),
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
    let inbound = estimate(
        Vec3 {
            x: -300.0,
            y: 0.0,
            z: 0.0,
        },
        300.0,
        -3.0,
        0.01,
    );
    engine.sync_pass(inbound, false);
    engine.sync_pass(inbound, true);
    assert_eq!(engine.pass_generation, 4);
    assert_eq!(engine.fired_generation, Some(4));
}

#[test]
fn external2_arms_one_emergency_retry_without_mutating_generic_recovery() {
    let settings = AutoParrySettings {
        tuning: AutoParryTuningSettings {
            recovery_enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut engine = AutoParryEngine::default();

    engine.sync_tuning(&settings, true);

    assert!(!engine.tuning.recovery_enabled);
    assert_eq!(engine.recovery_retry_limit, 1);
}

#[test]
fn external2_keeps_user_recovery_tuning_out_of_the_emergency_path() {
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
    assert_eq!(engine.recovery_retry_limit, 1);
}

#[test]
fn external2_retries_once_only_inside_the_terminal_window() {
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
        tuning: AutoParryTuningSettings {
            recovery_enabled: false,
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
        Some(0.040),
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS - 1)),
    ));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.075),
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS)),
    ));
    assert!(engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS)),
    ));
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.unaccepted_retries, 1);
    assert_eq!(engine.input_ack_state, InputAckState::RetryReady);
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        20.0,
        300.0,
        true,
        Some(0.030),
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS) * 2),
    ));
}

#[test]
fn external2_outbound_proof_cancels_unconfirmed_recovery() {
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
            recovery_delay_ms: __EXTERNAL2_ACK_DELAY_MS,
            recovery_deadline_ms: __EXTERNAL2_RECOVERY_DEADLINE_MS,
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
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);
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
    let mut outbound = estimate(
        Vec3 {
            x: 300.0,
            y: 0.0,
            z: 0.0,
        },
        -300.0,
        10.0,
        0.01,
    );
    outbound.relative.x = 40.0;
    outbound.previous_relative = Some(Vec3 {
        x: 30.0,
        y: 0.0,
        z: 0.0,
    });
    let mut inbound = estimate(
        Vec3 {
            x: -300.0,
            y: 0.0,
            z: 0.0,
        },
        300.0,
        -10.0,
        0.01,
    );
    inbound.relative.x = 20.0;
    inbound.previous_relative = Some(Vec3 {
        x: 30.0,
        y: 0.0,
        z: 0.0,
    });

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
fn recognized_block_cooldown_stops_unaccepted_recovery() {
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
        ack_cooldown_seen_inactive: true,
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
    assert_eq!(engine.input_ack_state, InputAckState::Acknowledged);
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
    assert!(!engine.ack_cooldown_seen_inactive);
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
        tuning: AutoParryTuningSettings {
            recovery_enabled: false,
            ..Default::default()
        },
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
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS)),
    );

    assert!(!recovered);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    assert!(!engine.ack_cooldown_seen_inactive);
    assert_eq!(engine.fired_generation, Some(7));
}

#[test]
fn external2_late_primary_ack_cancels_a_ready_retry() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        fired_generation: None,
        input_ack_state: InputAckState::RetryReady,
        ack_cooldown_seen_inactive: true,
        block_cooldown_known: true,
        block_cooldown_active: true,
        intent_ready: true,
        ..Default::default()
    };

    engine.update_input_ack(now);

    assert_eq!(engine.input_ack_state, InputAckState::Acknowledged);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert!(!engine.has_intent());
}

#[test]
fn external2_primary_and_retry_keep_coherent_telemetry() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: __EXTERNAL2_ACK_DELAY_MS,
            recovery_normal_delay_ms: __EXTERNAL2_ACK_DELAY_MS,
            recovery_deadline_ms: __EXTERNAL2_RECOVERY_DEADLINE_MS,
            ..Default::default()
        },
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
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
    assert!(engine.recover_unaccepted_pass(
        true,
        true,
        true,
        30.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS)),
    ));

    let mut retry = primary;
    retry.distance = Some(30.0);
    let retry = engine.queue_intent(retry);
    assert_eq!(retry.decision, "input_retry_ready");
    let mut retry = engine.dispatch_ready(
        retry,
        &settings,
        activity,
        &mut input,
        now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS)),
    );

    assert_eq!(retry.decision, "input_retry_fired");
    assert_eq!(retry.input_ack_state, "input_retry_fired");
    assert_eq!(retry.input_retry_count, 1);
    assert_eq!(retry.action_sequence, Some(2));
    engine.update_input_ack(now + Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS) * 2));
    engine.apply_generation_telemetry(&mut retry);
    assert_eq!(retry.input_ack_state, "input_retry_exhausted");
    assert_eq!(
        engine.auto_spam_suppression(),
        Some("spam_waiting_for_parry_ack")
    );
    assert_eq!(input.external2_parries, 2);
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
            recovery_delay_ms: __EXTERNAL2_ACK_DELAY_MS,
            recovery_normal_delay_ms: __EXTERNAL2_ACK_DELAY_MS,
            recovery_deadline_ms: __EXTERNAL2_RECOVERY_DEADLINE_MS,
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
use super::*;
