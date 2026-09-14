#[test]
fn external2_dispatches_the_matching_input_pulse() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        distance: Some(12.0),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    telemetry = engine.queue_intent(telemetry);
    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(fired.decision, "input_unconfirmed");
    assert_eq!(fired.input_ack_state, "input_unconfirmed");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.parries, 1);
    assert_eq!(input.last_type, Some(settings.parry_type));
    assert_eq!(input.last_key, Some(settings.game_parry_key));
}

#[test]
fn external2_recovery_keeps_the_legacy_input() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        unaccepted_retries: 1,
        input_ack_state: InputAckState::RetryReady,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        distance: Some(12.0),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    telemetry = engine.queue_intent(telemetry);
    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(fired.decision, "input_retry_fired");
    assert_eq!(fired.input_ack_state, "input_retry_fired");
    assert_eq!(fired.input_retry_count, 1);
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.parries, 1);
    assert_eq!(input.last_type, Some(settings.parry_type));
    assert_eq!(input.last_key, Some(settings.game_parry_key));
}

#[test]
fn external2_cooldown_sends_one_q_per_generation_then_parries_when_clear() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        accuracy: 100,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto {
        distance: Some(12.0),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    telemetry = engine.queue_intent(telemetry);
    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(rescued.decision, "cooldown_q_sent");
    assert!(rescued.block_cooldown_active);
    assert!(rescued.cooldown_rescue_sent);
    assert_eq!(
        rescued.last_input_result.as_deref(),
        Some("cooldown q sent 2/2")
    );
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_type, Some(ParryType::Keyboard));
    assert_eq!(input.last_key, Some(__EXTERNAL2_ABILITY_KEY));
    assert_eq!(engine.cooldown_rescue_generation, Some(7));
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.pass_phase, PassPhase::Armed);

    let repeated = engine.queue_intent(rescued);
    let repeated = engine.dispatch_ready(
        repeated,
        &settings,
        activity,
        &mut input,
        now + Duration::from_millis(1),
    );

    assert_eq!(repeated.decision, "cooldown_q_wait");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(__EXTERNAL2_ABILITY_KEY));

    engine.block_cooldown_active = false;
    let parry = engine.queue_intent(repeated);
    let parry = engine.dispatch_ready(
        parry,
        &settings,
        activity,
        &mut input,
        now + Duration::from_millis(2),
    );

    assert_eq!(parry.decision, "input_unconfirmed");
    assert!(parry.cooldown_rescue_sent);
    assert_eq!(input.external2_parries, 2);
    assert_eq!(input.last_type, Some(settings.parry_type));
    assert_eq!(input.last_key, Some(settings.game_parry_key));
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
}

#[test]
fn modern_source_distance_still_wins_over_legacy_curve_hold() {
    assert!(!hold_source_curve(true, true, true));
    assert!(hold_source_curve(true, true, false));
    assert!(!hold_source_curve(false, true, false));
    assert!(!hold_source_curve(true, false, false));
}

#[test]
fn external2_hard_deadline_requires_target_and_overrides_curve_rejection() {
    assert!(external2_parry_ready(
        true,
        false,
        true,
        true,
        false,
        Some(0.3),
        0.18
    ));
    assert!(!external2_parry_ready(
        false,
        false,
        true,
        true,
        false,
        Some(0.01),
        0.18
    ));
    assert!(!external2_parry_ready(
        true,
        false,
        true,
        false,
        false,
        Some(0.01),
        0.18
    ));
    assert!(!hold_external2_curve(true, true, true));
    assert!(hold_external2_curve(true, true, false));
    assert!(!hold_external2_curve(true, false, false));
    assert!(!hold_external2_curve(false, true, false));
}

#[test]
fn external2_source_distance_waits_for_the_preferred_timing_window() {
    assert!(!external2_parry_ready(
        true,
        true,
        false,
        true,
        false,
        Some(0.3),
        0.18
    ));
    assert!(external2_parry_ready(
        true,
        true,
        false,
        true,
        false,
        Some(0.15),
        0.18
    ));
    assert!(external2_parry_ready(
        true, true, false, true, false, None, 0.18
    ));
    assert!(!external2_parry_ready(
        true, true, false, false, false, None, 0.18
    ));
}

#[test]
fn external2_cooldown_sends_q_as_soon_as_source_distance_is_ready() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        intent_ready: true,
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(125.0),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(rescued.decision, "cooldown_q_sent");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(__EXTERNAL2_ABILITY_KEY));
    assert_eq!(engine.fired_generation, None);
    assert!(!engine.has_intent());
}

#[test]
fn external2_bounty_never_uses_q_as_a_cooldown_rescue() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: false,
        intent_ready: true,
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let telemetry = BallTelemetryDto::default();
    let mut input = FakeInput::default();

    let held = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(held.decision, "cooldown_no_deflect_ability");
    assert_eq!(input.external2_parries, 0);
    assert_eq!(engine.fired_generation, None);
    assert!(!engine.has_intent());
    assert!(!external2_q_rescue_allowed(Some(__EXTERNAL2_BOUNTY_IMAGE)));
    assert!(!external2_q_rescue_allowed(None));
    assert!(!external2_q_rescue_allowed(Some("rbxassetid://deflect")));
}

#[test]
fn external2_dispatch_does_not_recheck_an_authorized_timing_intent() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        intent_ready: true,
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(300.0),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(fired.decision, "input_unconfirmed");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(engine.fired_generation, Some(7));
}

#[test]
fn external2_cooldown_threshold_matches_the_source_ui_gate() {
    assert!(external2_cooldown_active(0.39));
    assert!(!external2_cooldown_active(0.4));
    assert!(!external2_cooldown_active(0.5));
    assert!(!external2_cooldown_active(f32::NAN));
}

#[test]
fn external2_source_motion_uses_the_physical_sample() {
    let reported = Vec3 {
        x: 130.0,
        y: 0.0,
        z: 0.0,
    };
    let command = Vec3 {
        x: 40.0,
        y: 0.0,
        z: 0.0,
    };
    let observed_relative = Vec3 {
        x: 28.0,
        y: 0.0,
        z: 0.0,
    };
    let command_relative = Vec3 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };

    assert_eq!(source_velocity(reported, Some(command), true), reported);
    assert_eq!(source_velocity(reported, Some(command), false), command);
    assert_eq!(
        source_relative(observed_relative, command_relative, true, true),
        observed_relative
    );
    assert_eq!(
        source_relative(observed_relative, command_relative, true, false),
        command_relative
    );
}

#[test]
fn curve_multiplier_stays_stable_for_one_pass() {
    let mut engine = AutoParryEngine {
        rng_state: 1,
        ..Default::default()
    };
    let settings = AutoParrySettings {
        min_curve_multiplier: 0.61,
        max_curve_multiplier: 1.46,
        ..Default::default()
    };

    let first = engine.ensure_curve_multiplier(&settings, true);
    let repeated = engine.ensure_curve_multiplier(&settings, true);
    engine.reset_generation();
    let external2_first = engine.ensure_external2_curve_multiplier(&settings, true);
    let external2_second = engine.ensure_external2_curve_multiplier(&settings, true);

    assert_eq!(first, repeated);
    assert_eq!(external2_first, external2_second);
    assert!((0.61..=1.46).contains(&first));
    assert!((0.61..=1.46).contains(&external2_first));
    assert!((0.61..=1.46).contains(&external2_second));
    engine.reset_generation();
    let next_pass = engine.ensure_external2_curve_multiplier(&settings, true);
    assert_ne!(external2_first, next_pass);
    engine.reset_generation();
    assert_eq!(
        engine.ensure_curve_multiplier(&settings, false),
        settings.curve_multiplier
    );
}

#[test]
fn unaccepted_pass_never_rearms_the_same_generation_by_default() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        last_action_at: Some(now),
        committed_distance: Some(15.0),
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        false,
        true,
        true,
        14.2,
        30.0,
        false,
        Some(0.2),
        now + Duration::from_millis(40),
    ));
    assert!(!engine.recover_unaccepted_pass(
        false,
        true,
        true,
        9.0,
        30.0,
        false,
        Some(0.03),
        now + Duration::from_millis(100),
    ));
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.unaccepted_retries, 0);
}

#[test]
fn unaccepted_rescue_requires_physical_inbound_evidence() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 11,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(11),
        last_action_at: Some(now),
        committed_distance: Some(15.0),
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        false,
        true,
        true,
        8.0,
        0.0,
        true,
        Some(0.0),
        now + Duration::from_millis(100),
    ));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(11));
}

#[test]
fn effective_target_reports_physical_outbound_state() {
    assert_eq!(
        effective_target_state(true, PassPhase::OutboundProof),
        "outbound"
    );
    assert_eq!(effective_target_state(true, PassPhase::Committed), "local");
    assert_eq!(effective_target_state(false, PassPhase::Armed), "other");
}

#[test]
fn target_attribute_is_re_resolved_within_one_hundred_microseconds() {
    let now = Instant::now();

    assert!(!target_refresh_due(
        Some(0x1000),
        now,
        now + Duration::from_micros(50),
    ));
    assert!(target_refresh_due(
        Some(0x1000),
        now,
        now + __TARGET_ATTRIBUTE_REFRESH,
    ));
    assert!(target_refresh_due(None, now, now));
}

#[test]
fn real_ball_marker_requires_a_true_real_ball_attribute() {
    assert!(valid_real_ball_marker(Some(0x3000), true));
    assert!(!valid_real_ball_marker(Some(0x3000), false));
    assert!(!valid_real_ball_marker(None, true));
    assert!(!valid_real_ball_marker(None, false));
}

#[test]
fn confirmed_outbound_and_reentry_create_one_generation() {
    let mut engine = AutoParryEngine {
        tracked_ball: Some(1),
        pass_generation: 8,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(8),
        pass_min_distance: Some(18.0),
        ..Default::default()
    };
    let outbound = estimate(
        Vec3 {
            x: 400.0,
            y: 0.0,
            z: 0.0,
        },
        -400.0,
        4.0,
        0.01,
    );
    engine.sync_pass(outbound, false);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    let mut inbound = estimate(
        Vec3 {
            x: -450.0,
            y: 0.0,
            z: 0.0,
        },
        450.0,
        -4.5,
        0.01,
    );
    inbound.relative = Vec3 {
        x: 17.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(inbound, true);
    engine.sync_pass(inbound, true);
    assert_eq!(engine.pass_generation, 9);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn target_change_and_distance_noise_cannot_fake_a_clash_reversal() {
    let mut engine = AutoParryEngine {
        tracked_ball: Some(1),
        pass_generation: 12,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(12),
        ..Default::default()
    };
    let mut departed = estimate(
        Vec3 {
            x: -5.0,
            y: 0.0,
            z: 0.0,
        },
        5.0,
        1.0,
        0.01,
    );
    departed.relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(departed, false);
    assert_eq!(engine.pass_phase, PassPhase::Committed);

    let mut inbound = estimate(
        Vec3 {
            x: -240.0,
            y: 0.0,
            z: 0.0,
        },
        240.0,
        -2.4,
        0.01,
    );
    inbound.relative = Vec3 {
        x: 7.6,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 12);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(12));
}

#[test]
fn distance_only_departure_cannot_rearm_a_committed_pass() {
    let mut engine = AutoParryEngine {
        tracked_ball: Some(1),
        pass_generation: 20,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(20),
        pass_min_distance: Some(8.0),
        ..Default::default()
    };
    let mut departed = estimate(
        Vec3 {
            x: -5.0,
            y: 0.0,
            z: 0.0,
        },
        5.0,
        1.0,
        0.01,
    );
    departed.relative = Vec3 {
        x: 14.0,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(departed, false);
    assert_eq!(engine.pass_phase, PassPhase::Committed);

    let mut inbound = estimate(
        Vec3 {
            x: -240.0,
            y: 0.0,
            z: 0.0,
        },
        240.0,
        -2.4,
        0.01,
    );
    inbound.relative = Vec3 {
        x: 11.6,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 20);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(20));
}
use super::*;
