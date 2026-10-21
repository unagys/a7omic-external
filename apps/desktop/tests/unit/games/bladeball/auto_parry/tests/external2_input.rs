#![allow(non_upper_case_globals)]
const __test_rescue_key: u16 = 0x37;

struct BusyInput;

impl InputSink for BusyInput {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        Ok(InputDispatchReceipt::Busy)

    }
}

#[test]
fn busy_spam_worker_keeps_primary_parry_retryable() {

    let now = Instant::now();
    for external2_mode in [false, true] {

        let mut engine = AutoParryEngine {
            pass_generation: 7,
            pass_phase: PassPhase::Armed,
            ..Default::default()
        };
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity { auto_parry: true, external2_mode, ..Default::default() };
        let mut telemetry = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
        assert!(engine.prepare_generation(&mut telemetry, &settings, false));
        telemetry = engine.queue_intent(telemetry);
        let busy = engine.dispatch_ready(telemetry, &settings, activity, &mut BusyInput, now);
        assert_eq!(busy.decision, "input_busy");
        assert_eq!(engine.fired_generation, None);
        assert_eq!(engine.last_action_sequence, None);
        assert_ne!(engine.input_ack_state, InputAckState::Cancelled);
        let retry = engine.queue_intent(busy);
        let mut input = FakeInput::default();
        engine.dispatch_ready(retry, &settings, activity, &mut input, now + Duration::from_millis(2));
        assert_eq!(input.parries, 1);

    }

}

fn idle_parry_sample(now: Instant) -> reader::ParrySample {

    reader::ParrySample {
        model: 0x3000,
        started: now,
        observed: now,
        parrying: Some(false),
    }

}

#[test]
fn pending_spam_acceptance_uses_the_current_character_sample() {

    let now = Instant::now();
    let mut sample = idle_parry_sample(now - Duration::from_millis(1));
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        tracked_player_model: Some(sample.model),
        parry_sample: Some(sample),
        ..Default::default()
    };
    let mut ball = BallTelemetryDto { pass_generation: 7, ..Default::default() };
    engine.record_spam_parry(&mut ball, 21, 70, now);
    assert_eq!(engine.parry_baseline.unwrap().parrying, Some(false));
    sample.started = now + Duration::from_millis(1);
    sample.observed = sample.started;
    engine.observe_parry_input(sample);
    assert_eq!(engine.parry_accepted_sequence, None);
    sample.parrying = Some(true);
    sample.model += 1;
    engine.observe_parry_input(sample);
    assert_eq!(engine.parry_accepted_sequence, None);
    sample.model -= 1;
    engine.observe_parry_input(sample);
    assert_eq!(engine.parry_accepted_sequence, Some(21));
    engine.record_spam_parry(&mut ball, 22, 70, now + Duration::from_millis(2));
    assert_eq!(engine.last_action_sequence, Some(21));
    assert_eq!(engine.parry_accepted_sequence, Some(21));

}

#[test]
fn external2_dispatches_the_matching_input_pulse() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    let mut telemetry = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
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
    assert_eq!(
        input.last_press,
        Some(InputPress::Hold(Duration::from_millis(24)))
    );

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
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    let mut telemetry = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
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
fn external2_cooldown_reserves_the_pass_until_rescue_outcome() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        ..Default::default()
    };
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let mut telemetry = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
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
    assert_eq!(input.last_key, Some(__test_rescue_key));
    assert_eq!(engine.cooldown_rescue_generation, Some(7));
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.pass_phase, PassPhase::Committed);

    let repeated = engine.queue_intent(rescued);
    let repeated = engine.dispatch_ready(repeated, &settings, activity, &mut input, now + Duration::from_millis(1));

    assert_eq!(repeated.decision, "cooldown_q_wait");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(__test_rescue_key));

    engine.block_cooldown_active = false;
    let parry = engine.queue_intent(repeated);
    let parry = engine.dispatch_ready(parry, &settings, activity, &mut input, now + Duration::from_millis(2));

    assert_eq!(parry.decision, "cooldown_q_wait");
    assert!(parry.cooldown_rescue_sent);
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_type, Some(ParryType::Keyboard));
    assert_eq!(input.last_key, Some(__test_rescue_key));
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.pass_phase, PassPhase::Committed);

}

#[test]
fn committed_unconfirmed_parry_does_not_spend_ability_on_its_own_cooldown() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let telemetry = engine.queue_intent(BallTelemetryDto { distance: Some(29.0), ..Default::default() });
    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
    assert_eq!(rescued.decision, "duplicate_generation");
    assert_eq!(input.last_key, None);
    assert_eq!(engine.cooldown_rescue_generation, None);

    let repeated = engine.queue_intent(rescued);
    let repeated = engine.dispatch_ready(repeated, &settings, activity, &mut input, now + Duration::from_millis(1));
    assert_eq!(repeated.decision, "duplicate_generation");
    assert_eq!(input.parries, 0);

}

#[test]
fn a_rescue_cooldown_reset_does_not_repeat_input_on_the_same_pass() {

    let now = Instant::now();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let mut engine = AutoParryEngine {
        pass_generation: 55,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        recovery_retry_limit: 1,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let mut telemetry = engine.dispatch_ready(
        BallTelemetryDto { distance: Some(54.19), ..Default::default() },
        &settings,
        activity,
        &mut input,
        now,
    );
    assert_eq!(input.last_key, Some(__test_rescue_key));
    engine.block_cooldown_active = false;
    engine.update_input_ack(now + Duration::from_millis(31));
    telemetry.distance = Some(51.88);
    assert!(!engine.prepare_generation(&mut telemetry, &settings, false));
    assert_eq!(input.parries, 1);
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        45.0,
        300.0,
        false,
        Some(0.100),
        now + Duration::from_millis(70),
    ));
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        20.0,
        300.0,
        false,
        Some(0.040),
        now + Duration::from_millis(90),
    ));
    assert!(!engine.prepare_generation(&mut telemetry, &settings, false));
    assert_eq!(engine.unaccepted_retries, 0);
    assert_eq!(input.last_key, Some(__test_rescue_key));
    assert_eq!(input.parries, 1);
    assert!(!engine.recover_unaccepted_pass(
        true,
        true,
        true,
        8.0,
        300.0,
        true,
        Some(0.005),
        now + Duration::from_millis(170),
    ));

}

#[test]
fn an_unsent_rescue_does_not_reserve_the_pass() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        ..Default::default()
    };
    let mut input = FakeInput { sent: Some(0), ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let telemetry = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &AutoParrySettings::default(),
        activity,
        &mut input,
        Instant::now(),
    );
    assert_eq!(telemetry.decision, "cooldown_q_busy");
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.cooldown_rescue_generation, None);
    assert_eq!(engine.input_ack_state, InputAckState::Idle);
    assert_eq!(engine.pass_phase, PassPhase::Armed);

}

#[test]
fn rescue_cancellation_and_a_new_pass_do_not_leave_f_blocked() {

    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        input_ack_state: InputAckState::PendingRescue,
        ..Default::default()
    };
    engine.cancel_pending();
    assert_eq!(engine.input_ack_state, InputAckState::Cancelled);
    engine.reset_generation();
    engine.pass_generation = 8;
    engine.pass_phase = PassPhase::Armed;
    let mut telemetry = BallTelemetryDto::default();
    let settings = AutoParrySettings::default();
    assert!(engine.prepare_generation(&mut telemetry, &settings, false));
    let mut input = FakeInput::default();
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    engine.dispatch_ready(telemetry, &settings, activity, &mut input, Instant::now());
    assert_eq!(input.last_key, Some(settings.game_parry_key));
    assert_eq!(input.parries, 1);

}

#[test]
fn external2_requires_a_local_inbound_deadline_before_curve_validation() {

    assert!(external2_parry_ready(true, true, true, false));
    assert!(!external2_parry_ready(false, true, true, false));
    assert!(!external2_parry_ready(true, true, false, false));

}

#[test]
fn external2_source_distance_cannot_bypass_the_timing_deadline() {

    assert!(!external2_parry_ready(true, false, true, false));
    assert!(external2_parry_ready(true, true, true, false));

}

#[test]
fn external2_cooldown_sends_the_ability_key_as_soon_as_source_distance_is_ready() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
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
    let telemetry = BallTelemetryDto { conservative_tti_ms: Some(125.0), ..Default::default() };
    let mut input = FakeInput::default();

    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(rescued.decision, "cooldown_q_sent");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(__test_rescue_key));
    assert_eq!(engine.fired_generation, Some(7));
    assert!(!engine.has_intent());

}

#[test]
fn predictive_clash_return_uses_block_when_cooldown_is_inactive() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 476,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: false,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        last_action_at: Some(now - Duration::from_millis(53)),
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
        predictive_return: true,
        conservative_tti_ms: Some(23.551),
        distance: Some(6.784),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(rescued.decision, "input_unconfirmed");
    assert!(!rescued.block_cooldown_active);
    assert!(!rescued.cooldown_rescue_sent);
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(settings.game_parry_key));
    assert_eq!(engine.cooldown_rescue_generation, None);
    assert_eq!(engine.fired_generation, Some(476));

}

#[test]
fn confirmed_rapid_return_uses_block_when_cooldown_is_inactive() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 110,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: true,
        block_cooldown_active: false,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        cooldown_rescue_key: Some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        last_action_at: Some(now - Duration::from_millis(171)),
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
        return_confirmed: true,
        conservative_tti_ms: Some(104.472),
        distance: Some(13.354),
        ..Default::default()
    };
    let mut input = FakeInput::default();

    let rescued = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(rescued.decision, "input_unconfirmed");
    assert!(!rescued.block_cooldown_active);
    assert!(!rescued.cooldown_rescue_sent);
    assert_eq!(input.external2_parries, 1);
    assert_eq!(input.last_key, Some(settings.game_parry_key));
    assert_eq!(engine.cooldown_rescue_generation, None);
    assert_eq!(engine.fired_generation, Some(110));

}

#[test]
fn external2_uses_f_when_cooldown_cannot_supply_a_rescue() {

    let now = Instant::now();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    for (known, active, allowed, key, previous_rescue) in [
        (true, true, false, Some(__test_rescue_key), None),
        (true, true, true, None, None),
        (false, true, true, Some(__test_rescue_key), None),
        (true, false, true, Some(__test_rescue_key), None),
        (true, true, true, Some(__test_rescue_key), Some(7)),
    ] {

        let mut engine = AutoParryEngine {
            pass_generation: 7,
            pass_phase: PassPhase::Armed,
            block_cooldown_known: known,
            block_cooldown_active: active,
            cooldown_rescue_allowed: allowed,
            cooldown_rescue_key: key,
            tracked_player_model: Some(0x3000),
            parry_sample: Some(idle_parry_sample(now)),
            cooldown_rescue_generation: previous_rescue,
            intent_ready: true,
            ..Default::default()
        };
        let mut input = FakeInput::default();
        let fired = engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
        assert_eq!(fired.decision, "input_unconfirmed");
        assert_eq!(input.external2_parries, 1);
        assert_eq!(input.last_key, Some(settings.game_parry_key));
        assert_eq!(engine.fired_generation, Some(7));
        assert_eq!(engine.pass_phase, PassPhase::Committed);
        assert!(!engine.has_intent());

        engine.block_cooldown_active = false;
        let ready = engine.queue_intent(fired);
        let duplicate = engine.dispatch_ready(ready, &settings, activity, &mut input, now + Duration::from_millis(11));
        assert_eq!(duplicate.decision, "duplicate_generation");
        assert_eq!(input.external2_parries, 1);

    }
    assert!(external2_q_rescue_supported(Some(external2_bounty_image)));
    assert!(!external2_q_rescue_supported(None));
    assert!(external2_q_rescue_allowed(true, Some(0.5)));
    assert!(!external2_q_rescue_allowed(true, Some(0.4)));
    assert!(!external2_q_rescue_allowed(true, Some(0.45449096)));
    assert!(!external2_q_rescue_allowed(true, Some(f32::NAN)));
    assert!(!external2_q_rescue_allowed(true, Some(0.399)));
    assert!(!external2_q_rescue_allowed(false, Some(0.5)));

}

#[test]
fn external2_nearly_finished_cooldown_tries_block_before_one_rescue() {

    let now = Instant::now();
    for active_block in [false, true] {

        let mut sample = idle_parry_sample(now);
        sample.parrying = Some(active_block);
        let mut engine = AutoParryEngine {
            tracked_player_model: Some(0x3000),
            tracked_ball: Some(0x4000),
            pass_generation: 7,
            block_cooldown_known: true,
            block_cooldown_active: true,
            cooldown_rescue_allowed: true,
            cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
            cooldown_rescue_key: Some(__test_rescue_key),
            parry_sample: Some(sample),
            ..Default::default()
        };
        engine.cooldown.block_progress_at = Some(now);
        engine.cooldown.block_ready_at = Some(now + Duration::from_millis(if active_block { 800 } else { 60 }));
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            cooldown_protection: true,
            input_allowed: true,
            ..Default::default()
        };
        let ball = BallTelemetryDto {
            ball_id: Some("0000000000004000".to_string()),
            pass_generation: 7,
            real_ball: true,
            local_alive: true,
            local_target: true,
            snapshot_consistent: true,
            observation_age_ms: Some(4.0),
            closing_speed: Some(200.0),
            conservative_tti_ms: Some(272.53946),
            required_lead_ms: Some(100.0),
            game_fps: Some(60.0),
            return_confirmed: active_block,
            ..Default::default()
        };
        let mut input = FakeInput::default();
        let mut ball = engine.dispatch_ready(ball, &settings, activity, &mut input, now);
        assert_eq!(ball.cooldown_rescue_deferred, !active_block);
        assert_eq!(input.last_key, Some(settings.game_parry_key));
        assert_eq!(engine.cooldown_wait_generation, Some(7));

        let later = now + Duration::from_millis(100);
        engine.parry_sample = Some(idle_parry_sample(later));
        engine.cooldown.block_progress_at = Some(later);
        ball.conservative_tti_ms = Some(80.0);
        engine.refresh_cooldown_rescue(&mut ball, later);
        assert!(engine.cooldown_retry(&ball, later));
        engine.parry_accepted_sequence = engine.last_action_sequence;
        assert!(!engine.cooldown_retry(&ball, later));
        engine.parry_accepted_sequence = None;
        ball.local_target = false;
        assert!(!engine.cooldown_retry(&ball, later));
        ball.local_target = true;
        ball.observation_age_ms = Some(51.0);
        assert!(!engine.cooldown_retry(&ball, later));
        ball.observation_age_ms = Some(4.0);
        ball.cooldown_rescue_retry = true;
        input.sent = Some(0);
        let busy = engine.dispatch_ready(ball.clone(), &settings, activity, &mut input, later);
        assert_eq!(busy.decision, "cooldown_q_busy");
        assert_eq!(busy.input_receipt.unwrap().sent, 0);
        assert_eq!(engine.last_input_receipt.unwrap().sequence, 1);
        assert_eq!(engine.last_input_key, Some(settings.game_parry_key));
        assert!(engine.cooldown_retry(&ball, later));
        input.sent = None;
        ball = engine.dispatch_ready(ball, &settings, activity, &mut input, later);
        assert_eq!(ball.decision, "cooldown_q_sent");
        assert_eq!(input.last_key, Some(__test_rescue_key));
        assert_eq!(input.parries, 3);
        assert!(!engine.cooldown_retry(&ball, later));
        let repeated = engine.dispatch_ready(ball, &settings, activity, &mut input, later);
        assert_eq!(repeated.decision, "cooldown_q_wait");
        assert_eq!(input.parries, 3);

    }

}

#[test]
fn rescue_permission_expires_before_dispatch_when_cooldown_motion_is_stale() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_allowed: true,
        cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
        ..Default::default()
    };
    engine.cooldown.block_progress_at = Some(now);
    let mut ball = BallTelemetryDto::default();
    engine.refresh_cooldown_rescue(&mut ball, now);
    assert!(ball.cooldown_rescue_available);
    let later = now + Duration::from_millis(51);
    engine.parry_sample = Some(idle_parry_sample(later));
    engine.refresh_cooldown_rescue(&mut ball, later);
    assert_eq!(ball.block_input_active, Some(false));
    assert_eq!(ball.block_cooldown_progress_age_ms, None);
    assert!(!ball.cooldown_rescue_available);

}

#[test]
fn a_dark_block_requires_fresh_idle_character_evidence_before_rescue() {

    let now = Instant::now();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let idle = idle_parry_sample(now);
    let active = reader::ParrySample { parrying: Some(true), ..idle };
    let unknown = reader::ParrySample { parrying: None, ..idle };
    let stale = reader::ParrySample { started: now - Duration::from_millis(51), ..idle };
    let other_model = reader::ParrySample { model: 0x4000, ..idle };
    for (sample, predictive) in [None, Some(active), Some(unknown), Some(stale), Some(other_model)]
        .into_iter()
        .flat_map(|sample| [(sample, false), (sample, true)])
    {

        let mut engine = AutoParryEngine {
            pass_generation: 7,
            pass_phase: PassPhase::Armed,
            tracked_player_model: Some(0x3000),
            parry_sample: sample,
            block_cooldown_known: true,
            block_cooldown_active: true,
            cooldown_rescue_allowed: true,
            cooldown: CooldownCache { block_progress_at: Some(now), ..Default::default() },
            cooldown_rescue_key: Some(__test_rescue_key),
            ..Default::default()
        };
        let mut input = FakeInput::default();
        let result = engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
        if sample.is_some_and(|sample| sample.parrying == Some(true)) {

            assert_eq!(input.last_key, None);
            assert_eq!(result.decision, "block_already_active");
            assert_eq!(engine.fired_generation, None);
            let later = now + Duration::from_millis(10);
            engine.parry_sample = Some(reader::ParrySample { parrying: Some(true), ..idle_parry_sample(later) });
            engine.block_cooldown_active = false;
            if !predictive {

                engine.return_confirmed = true;
                engine.arm_next_pass(134.134_95);
                assert_eq!(engine.pass_generation, 8);
                assert!(engine.return_confirmed);

            }
            let resumed = engine.dispatch_ready(
                BallTelemetryDto {
                    return_confirmed: engine.return_confirmed,
                    predictive_return: predictive,
                    ..Default::default()
                },
                &settings,
                activity,
                &mut input,
                later,
            );
            assert_eq!(input.last_key, Some(settings.game_parry_key));
            assert_eq!(resumed.decision, "input_unconfirmed");
            let repeated = engine.dispatch_ready(resumed, &settings, activity, &mut input, later);
            assert_eq!(repeated.decision, "duplicate_generation");
            assert_eq!(input.parries, 1);

        } else {

            assert_eq!(input.last_key, Some(settings.game_parry_key));
            assert_eq!(result.decision, "input_unconfirmed");

        }
        assert!(!result.cooldown_rescue_available);
        assert_eq!(engine.cooldown_rescue_generation, None);

    }

}

#[test]
fn ability_hotkey_text_maps_to_the_windows_virtual_key() {

    assert_eq!(parse_ability_key("7"), Some(0x37));
    assert_eq!(parse_ability_key(" q "), Some(0x51));
    assert_eq!(parse_ability_key("F1"), None);
    assert_eq!(parse_ability_key("?"), None);
    assert_eq!(parse_ability_key(""), None);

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
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    let telemetry = BallTelemetryDto { conservative_tti_ms: Some(300.0), ..Default::default() };
    let mut input = FakeInput::default();

    let fired = engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);

    assert_eq!(fired.decision, "input_unconfirmed");
    assert_eq!(input.external2_parries, 1);
    assert_eq!(engine.fired_generation, Some(7));

}

#[test]
fn external2_dispatch_cannot_repeat_the_primary_generation() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        intent_ready: true,
        ..Default::default()
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    let mut input = FakeInput::default();

    let first = engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
    let repeated = engine.dispatch_ready(first, &settings, activity, &mut input, now + Duration::from_millis(20));

    assert_eq!(input.external2_parries, 1);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(repeated.decision, "duplicate_generation");

}

#[test]
fn external2_cooldown_remains_active_until_the_gradient_finishes() {

    assert!(external2_cooldown_active(0.39));
    assert!(external2_cooldown_active(0.4));
    assert!(external2_cooldown_active(0.43737084));
    assert!(!external2_cooldown_active(0.5));
    assert!(!external2_cooldown_active(f32::NAN));

}

#[test]
fn external2_source_motion_uses_the_physical_sample() {

    let reported = Vec3 { x: 130.0, y: 0.0, z: 0.0 };
    let command = Vec3 { x: 40.0, y: 0.0, z: 0.0 };
    let observed_relative = Vec3 { x: 28.0, y: 0.0, z: 0.0 };
    let command_relative = Vec3 { x: 20.0, y: 0.0, z: 0.0 };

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

    let mut engine = AutoParryEngine { rng_state: 1, ..Default::default() };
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
        now + target_attribute_refresh,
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
    let outbound = estimate(Vec3 { x: 400.0, y: 0.0, z: 0.0 }, -400.0, 4.0, 0.01);
    engine.sync_pass(outbound, false);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    let mut inbound = estimate(Vec3 { x: -450.0, y: 0.0, z: 0.0 }, 450.0, -4.5, 0.01);
    inbound.relative = Vec3 { x: 17.0, y: 0.0, z: 0.0 };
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
    let mut departed = estimate(Vec3 { x: -5.0, y: 0.0, z: 0.0 }, 5.0, 1.0, 0.01);
    departed.relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    engine.sync_pass(departed, false);
    assert_eq!(engine.pass_phase, PassPhase::Committed);

    let mut inbound = estimate(Vec3 { x: -240.0, y: 0.0, z: 0.0 }, 240.0, -2.4, 0.01);
    inbound.relative = Vec3 { x: 7.6, y: 0.0, z: 0.0 };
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
    let mut departed = estimate(Vec3 { x: -5.0, y: 0.0, z: 0.0 }, 5.0, 1.0, 0.01);
    departed.relative = Vec3 { x: 14.0, y: 0.0, z: 0.0 };
    engine.sync_pass(departed, false);
    assert_eq!(engine.pass_phase, PassPhase::Committed);

    let mut inbound = estimate(Vec3 { x: -240.0, y: 0.0, z: 0.0 }, 240.0, -2.4, 0.01);
    inbound.relative = Vec3 { x: 11.6, y: 0.0, z: 0.0 };
    engine.sync_pass(inbound, true);

    assert_eq!(engine.pass_generation, 20);
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(engine.fired_generation, Some(20));

}
use super::*;

fn dispatch_fixture(
    now: Instant,
    rescue: bool,
) -> (AutoParryEngine, BallTelemetryDto, AutoParrySettings, FeatureActivity) {

    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        block_cooldown_known: rescue,
        block_cooldown_active: rescue,
        cooldown_rescue_allowed: rescue,
        cooldown: CooldownCache {
            block_progress_at: rescue.then_some(now),
            ..Default::default()
        },
        cooldown_rescue_key: rescue.then_some(__test_rescue_key),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(idle_parry_sample(now)),
        ..Default::default()
    };
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: rescue,
        ..Default::default()
    };
    let mut ball = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
    assert!(engine.prepare_generation(&mut ball, &settings, false));
    ball = engine.queue_intent(ball);
    (engine, ball, settings, activity)

}

#[test]
fn prepared_primary_waits_for_the_actual_receipt_before_committing() {

    let now = Instant::now();
    for external2_mode in [false, true] {

        let (mut engine, mut ball, settings, mut activity) = dispatch_fixture(now, false);
        activity.external2_mode = external2_mode;
        let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
        assert_eq!(engine.fired_generation, None);
        assert_eq!(engine.last_action_sequence, None);
        assert_eq!(engine.pass_phase, PassPhase::Armed);
        assert!(!engine.has_intent());
        assert!(matches!(dispatch.request, InputRequest::Parry {
            press: InputPress::Hold(duration), parry_type, key, mode
        } if duration == primary_hold && parry_type == settings.parry_type
            && key == settings.game_parry_key
            && mode == if external2_mode { InputMode::External2 } else { InputMode::Normal }));

        let completed = now + Duration::from_millis(3);
        let mut input = FakeInput { completed_at: Some(completed), ..Default::default() };
        let action = input.send_input(dispatch.request);
        let finished = engine.finish_dispatch(ball, dispatch, action, completed + Duration::from_millis(2));
        assert_eq!(input.parries, 1);
        assert_eq!(engine.fired_generation, Some(7));
        assert_eq!(engine.last_action_sequence, Some(1));
        assert_eq!(engine.last_action_at, Some(completed));
        assert_eq!(finished.input_receipt.unwrap().sent, 1);
        assert_eq!(finished.input_key, Some(settings.game_parry_key));
        assert_eq!(finished.decision, if external2_mode { "input_unconfirmed" } else { "fired" });

    }

}

#[test]
fn prepared_rescue_keeps_its_key_and_waits_for_the_actual_receipt() {

    let now = Instant::now();
    let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, true);
    let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
    assert_eq!(engine.fired_generation, None);
    assert_eq!(engine.cooldown_rescue_generation, None);
    assert_eq!(engine.last_action_sequence, None);
    assert_eq!(engine.last_input_key, None);
    assert!(matches!(dispatch.request, InputRequest::Parry {
        press: InputPress::NoHold, mode: InputMode::External2, parry_type: ParryType::Keyboard,
        key: __test_rescue_key
    }));

    let mut input = FakeInput::default();
    let action = input.send_input(dispatch.request);
    let finished = engine.finish_dispatch(ball, dispatch, action, now);
    assert_eq!(input.parries, 1);
    assert_eq!(input.last_key, Some(__test_rescue_key));
    assert_eq!(finished.decision, "cooldown_q_sent");
    assert_eq!(finished.input_receipt.unwrap().sent, 2);
    assert_eq!(engine.last_input_key, Some(__test_rescue_key));
    assert_eq!(engine.cooldown_rescue_generation, Some(7));
    assert_eq!(engine.fired_generation, Some(7));

}

#[test]
fn prepared_completion_accounts_for_a_receipt_without_repeating_pre_send_gates() {

    let now = Instant::now();
    for rescue in [false, true] {

        let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, rescue);
        let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
        let mut input = FakeInput::default();
        let action = input.send_input(dispatch.request);
        engine.fired_generation = Some(7);
        ball.block_input_active = Some(true);

        let finished = engine.finish_dispatch(ball, dispatch, action, now);
        assert_eq!(input.parries, 1);
        assert_eq!(engine.last_action_sequence, Some(1));
        assert!(finished.input_receipt.is_some_and(|receipt| receipt.sent > 0));
        assert_eq!(finished.decision, if rescue { "cooldown_q_sent" } else { "input_unconfirmed" });

    }

}

#[test]
fn prepared_busy_and_cancelled_completions_keep_their_distinct_outcomes() {

    let now = Instant::now();
    for rescue in [false, true] {
        for cancelled in [false, true] {

            let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, rescue);
            let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
            let action = Ok(if cancelled {
                InputDispatchReceipt::Cancelled
            } else {
                InputDispatchReceipt::Busy
            });
            let finished = engine.finish_dispatch(ball, dispatch, action, now);
            assert_eq!(engine.fired_generation, None);
            assert_eq!(engine.last_action_sequence, None);
            assert_eq!(engine.cooldown_rescue_generation, None);
            assert!(finished.input_receipt.is_none());
            assert!(!engine.has_intent());
            assert_eq!(finished.decision, if cancelled { "dispatch_context_changed" } else { "input_busy" });

            if !cancelled {

                let mut retry = engine.queue_intent(finished);
                assert!(engine.has_intent());
                let dispatch = engine.prepare_dispatch(&mut retry, &settings, activity, now).unwrap();
                assert!(!engine.has_intent());
                let mut input = FakeInput::default();
                let action = input.send_input(dispatch.request);
                let retried = engine.finish_dispatch(retry, dispatch, action, now);
                assert_eq!(input.parries, 1);
                assert_eq!(engine.fired_generation, Some(7));
                assert_eq!(engine.last_action_sequence, Some(1));
                assert_eq!(engine.cooldown_rescue_generation, rescue.then_some(7));
                assert!(retried.input_receipt.is_some_and(|receipt| receipt.sent > 0));
                assert_eq!(retried.decision, if rescue { "cooldown_q_sent" } else { "input_unconfirmed" });

            }

        }
    }

}

#[test]
fn prepared_receipt_keeps_the_pre_send_sample_and_replays_later_activation() {

    let now = Instant::now();
    for rescue in [false, true] {

        let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, rescue);
        let original = engine.parry_sample.unwrap();
        let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
        let completed = now + Duration::from_millis(3);
        let current = reader::ParrySample {
            started: completed + Duration::from_millis(1),
            observed: completed + Duration::from_millis(1),
            parrying: Some(true),
            ..original
        };
        engine.observe_parry_input(current);
        assert_eq!(engine.parry_accepted_sequence, None);
        let mut input = FakeInput { completed_at: Some(completed), ..Default::default() };
        let action = input.send_input(dispatch.request);
        let finished = engine.finish_dispatch(ball, dispatch, action, completed + Duration::from_millis(2));
        assert_eq!(engine.parry_baseline.unwrap().parrying, Some(false));
        assert_eq!(engine.parry_baseline.unwrap().observed, original.observed);
        assert_eq!(engine.parry_sample.unwrap().observed, current.observed);
        assert_eq!(engine.parry_sample.unwrap().parrying, Some(true));
        assert_eq!(engine.parry_accepted_sequence, Some(1));
        assert_eq!(finished.input_ack_reason, "local_parry_activated");
        assert_eq!(engine.last_action_at, Some(completed));

    }

}

#[test]
fn delayed_prepared_receipt_does_not_replace_expired_baseline_with_a_new_sample() {

    let now = Instant::now();
    let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, false);
    let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
    let completed = now + Duration::from_millis(51);
    let current = idle_parry_sample(completed);
    engine.observe_parry_input(current);
    let mut input = FakeInput { completed_at: Some(completed), ..Default::default() };
    let action = input.send_input(dispatch.request);
    engine.finish_dispatch(ball, dispatch, action, completed);
    assert!(engine.parry_baseline.is_none());
    assert_eq!(engine.parry_sample.unwrap().observed, current.observed);
    assert_eq!(engine.parry_accepted_sequence, None);

}

#[test]
fn prepared_receipt_cannot_mutate_a_replaced_generation_or_character() {

    let now = Instant::now();
    for changed_model in [false, true] {

        let (mut engine, mut ball, settings, activity) = dispatch_fixture(now, false);
        let dispatch = engine.prepare_dispatch(&mut ball, &settings, activity, now).unwrap();
        if changed_model {
            engine.tracked_player_model = Some(0x4000);
        } else {
            engine.pass_generation += 1;
        }
        engine.intent_ready = true;
        let mut input = FakeInput::default();
        let action = input.send_input(dispatch.request);
        let finished = engine.finish_dispatch(ball, dispatch, action, now);
        assert_eq!(finished.decision, "retired_input_completion");
        assert!(finished.input_receipt.is_some_and(|receipt| receipt.sent > 0));
        assert_eq!(engine.fired_generation, None);
        assert_eq!(engine.last_action_sequence, None);
        assert!(engine.parry_baseline.is_none());
        assert!(engine.intent_ready);

    }

}

#[test]
fn direct_receipt_recording_preserves_the_current_sample_contract() {

    let now = Instant::now();
    let (mut engine, ball, _, _) = dispatch_fixture(now, false);
    let current = idle_parry_sample(now);
    engine.observe_parry_input(current);
    let mut input = FakeInput::default();
    let InputDispatchReceipt::Parry(receipt) = input
        .send_input(InputRequest::Parry {
            press: InputPress::NoHold,
            mode: InputMode::Normal,
            parry_type: ParryType::Keyboard,
            key: 70,
        })
        .unwrap()
    else {
        panic!("wrong receipt");
    };
    let recorded = engine.record_dispatch(ball, Ok(receipt), now, false);
    assert_eq!(engine.parry_baseline.unwrap().observed, current.observed);
    assert_eq!(recorded.decision, "fired");

}
