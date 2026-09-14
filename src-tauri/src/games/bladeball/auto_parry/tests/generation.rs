#[test]
fn confirmed_clash_queues_only_one_auto_parry_per_generation() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        clash_until: Some(now + __CLASH_WINDOW),
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: false,
        auto_curve: false,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        clash_ready: true,
        would_fire: true,
        ..Default::default()
    };
    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    telemetry = engine.queue_intent(telemetry);
    assert!(engine.has_intent());
    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
    let mut repeated = BallTelemetryDto::default();

    assert_eq!(fired.decision, "fired");
    assert!(!engine.prepare_generation(&mut repeated, &settings, false));
    assert_eq!(repeated.decision, "fired");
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
    let relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    let outbound = Vec3 {
        x: 400.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound = Vec3 {
        x: -400.0,
        y: 0.0,
        z: 0.0,
    };

    engine.sync_command_pass(relative, Some(outbound), false);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    let returned = Vec3 {
        x: 8.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_command_pass(returned, Some(inbound), true);

    assert_eq!(engine.pass_generation, 18);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);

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
    let mut outbound = estimate(
        Vec3 {
            x: 400.0,
            y: 0.0,
            z: 0.0,
        },
        -400.0,
        3.0,
        0.01,
    );
    outbound.relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(outbound, true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);

    let mut inbound = estimate(
        Vec3 {
            x: -400.0,
            y: 0.0,
            z: 0.0,
        },
        400.0,
        -2.0,
        0.01,
    );
    inbound.relative = Vec3 {
        x: 8.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(inbound, true);
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 22);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn target_return_waits_for_physical_reentry_when_direction_is_noisy() {
    let now = Instant::now();
    let inbound_velocity = Vec3 {
        x: -180.0,
        y: 0.0,
        z: 0.0,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 23,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(23),
        pass_min_distance: Some(10.0),
        outbound_peak_distance: Some(50.0),
        departure_proven: true,
        outbound_velocity: Some(inbound_velocity),
        ..Default::default()
    };

    engine.sync_target_pass(false, 50.0, now);
    engine.sync_target_pass(true, 50.0, now + Duration::from_millis(2));
    assert_eq!(engine.pass_generation, 23);

    let mut inbound = estimate(inbound_velocity, 180.0, -1.8, 0.01);
    inbound.relative = Vec3 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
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
    let mut outbound = estimate(
        Vec3 {
            x: 300.0,
            y: 0.0,
            z: 0.0,
        },
        -300.0,
        1.0,
        0.01,
    );
    outbound.relative = Vec3 {
        x: 8.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(outbound, true);

    let mut inbound = estimate(
        Vec3 {
            x: -300.0,
            y: 0.0,
            z: 0.0,
        },
        300.0,
        -0.4,
        0.01,
    );
    inbound.relative = Vec3 {
        x: 7.6,
        y: 0.0,
        z: 0.0,
    };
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
    let outbound_relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound_relative = Vec3 {
        x: 8.0,
        y: 0.0,
        z: 0.0,
    };
    let outbound = Vec3 {
        x: 400.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound = Vec3 {
        x: -400.0,
        y: 0.0,
        z: 0.0,
    };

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

    let lingering_outbound = estimate(
        Vec3 {
            x: 350.0,
            y: 0.0,
            z: 0.0,
        },
        -350.0,
        3.5,
        0.01,
    );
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
    let outbound = Vec3 {
        x: 400.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound = Vec3 {
        x: -400.0,
        y: 0.0,
        z: 0.0,
    };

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
    let relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound = Vec3 {
        x: -300.0,
        y: 0.0,
        z: 0.0,
    };

    engine.sync_command_pass(relative, Some(inbound), false);
    engine.sync_command_pass(relative, Some(inbound), true);
    engine.sync_command_pass(relative, Some(inbound), true);

    assert_eq!(engine.pass_generation, 9);
    assert_eq!(engine.fired_generation, Some(9));
}
use super::*;
