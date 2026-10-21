use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
use crate::shared::math::Vec3;

#[test]
fn confirmed_incoming_intent_survives_an_outbound_label_once() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 54;
    let settings = AppSettings::default();
    let activity = FeatureActivity {
        input_allowed: true,
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        ball_id: Some("ball-a".into()),
        target: Some("local".into()),
        local_player: Some("local".into()),
        from: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        return_confirmed: true,
        would_fire: true,
        pass_generation: 54,
        pass_phase: "outbound_proof".into(),
        target_state: "outbound".into(),
        distance: Some(28.866638),
        closing_speed: Some(192.38867),
        approach_dot: Some(0.976867),
        relative_position: Some(Vec3 { x: 27.923218, y: -1.7788372, z: -7.100174 }),
        observed_ball_velocity: Some(Vec3 { x: -218.30956, y: 15.693445, z: 54.567352 }),
        player_velocity: Some(Vec3::default()),
        reported_velocity_valid: true,
        conservative_tti_ms: Some(74.8755),
        required_lead_ms: Some(107.0569),
        ..Default::default()
    };
    for attempt in 0..2 {

        let ready = engine.auto_parry.queue_intent(ball.clone());
        let sent = engine.dispatch_owner(
            ready,
            CombatOwner::AutoParry,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            activity,
            Some(0.80485445),
            now + Duration::from_millis(attempt * 5),
        );
        assert_eq!(
            calls.lock().unwrap().external2_single,
            1,
            "attempt {attempt}: {}",
            sent.decision
        );
        if attempt == 1 {
            assert_eq!(sent.decision, "primary_already_submitted");
        }

    }

}

#[test]
fn incoming_intent_without_return_flag_reaches_the_writer_once() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 39;
    let settings = AppSettings::default();
    let activity = FeatureActivity {
        input_allowed: true,
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        ball_id: Some("ball-a".into()),
        target: Some("local".into()),
        local_player: Some("local".into()),
        from: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        return_confirmed: false,
        would_fire: true,
        pass_generation: 39,
        pass_phase: "outbound_proof".into(),
        target_state: "outbound".into(),
        distance: Some(12.304918),
        closing_speed: Some(126.99749),
        approach_dot: Some(0.83869535),
        relative_position: Some(Vec3 { x: -10.910782, y: -1.5531979, z: 5.472973 }),
        observed_ball_velocity: Some(Vec3 { x: 39.10236, y: -3.5519001, z: -24.073824 }),
        player_velocity: Some(Vec3::default()),
        reported_velocity_valid: true,
        conservative_tti_ms: Some(20.028297),
        required_lead_ms: Some(108.057),
        ..Default::default()
    };
    for attempt in 0..2 {

        let ready = engine.auto_parry.queue_intent(ball.clone());
        let sent = engine.dispatch_owner(
            ready,
            CombatOwner::AutoParry,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            activity,
            Some(13.7386875),
            now + Duration::from_millis(attempt * 5),
        );
        assert_eq!(
            calls.lock().unwrap().external2_single,
            1,
            "attempt {attempt}: {}",
            sent.decision
        );
        if attempt == 1 {
            assert_eq!(sent.decision, "primary_already_submitted");
        }

    }

}

#[test]
fn auto_parry_uses_the_next_pass_during_cooldown_without_duplicating_it() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    let settings = AppSettings::default();
    let activity = FeatureActivity {
        external2_mode: true,
        cooldown_protection: true,
        ..Default::default()
    };
    let mut ball = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        local_player: Some("local".to_string()),
        target: Some("local".to_string()),
        from: Some("other".to_string()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 5,
        pass_phase: "tracking".to_string(),
        closing_speed: Some(500.0),
        ..Default::default()
    };
    engine.auto_parry.pass_generation = 5;
    ball = engine.auto_parry.queue_intent(ball);
    let first = engine.dispatch_owner(
        ball,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(
        engine.state.last_action_source,
        Some(CombatOwner::AutoParry)
    );

    let mut returning = first;
    returning.pass_generation = 6;
    returning.pass_phase = "tracking".to_string();
    engine.auto_parry.pass_generation = 6;
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    engine.auto_parry.cooldown_rescue_allowed = false;
    for attempt in 0..4 {

        // replay the same incoming observation, not the committed dispatch output.
        returning.pass_phase = "tracking".to_string();
        returning = engine.auto_parry.queue_intent(returning);
        returning = engine.dispatch_owner(
            returning,
            CombatOwner::AutoParry,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            activity,
            None,
            now,
        );
        assert_eq!(
            returning.decision,
            if attempt == 0 {
                "input_unconfirmed"
            } else {
                "primary_already_submitted"
            }
        );
        assert_eq!(calls.lock().unwrap().external2_single, 2);

    }
    engine.auto_parry.block_cooldown_active = false;
    returning.pass_phase = "tracking".to_string();
    returning = engine.auto_parry.queue_intent(returning);
    returning = engine.dispatch_owner(
        returning,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(returning.decision, "primary_already_submitted");
    assert_eq!(calls.lock().unwrap().external2_single, 2);

    returning.pass_phase = "tracking".to_string();
    returning.observed_ball_velocity = Some(Vec3 { y: 500.0, ..Vec3::default() });
    engine.dispatch_owner(
        returning,
        CombatOwner::Triggerbot,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 2);

}

#[test]
fn arbiter_uses_priority_and_falls_through_inactive_intents() {

    assert_eq!(
        choose_owner(true, true, true, true, true, true, false),
        CombatOwner::ManualSpam
    );
    assert_eq!(
        choose_owner(false, true, true, true, true, true, false),
        CombatOwner::AutoParry
    );
    assert_eq!(
        choose_owner(false, false, true, true, true, true, false),
        CombatOwner::AbilityTriggerbot
    );
    assert_eq!(
        choose_owner(false, false, false, true, true, true, false),
        CombatOwner::Triggerbot
    );
    assert_eq!(
        choose_owner(false, false, false, false, false, true, false),
        CombatOwner::AutoParry
    );
    assert_eq!(
        choose_owner(false, false, false, false, true, true, false),
        CombatOwner::KillPreParry
    );
    assert_eq!(
        choose_owner(false, true, false, false, true, true, false),
        CombatOwner::AutoParry
    );
    assert_eq!(
        choose_owner(false, true, false, false, false, false, false),
        CombatOwner::AutoSpam
    );
    assert_eq!(
        choose_owner(false, false, false, false, false, false, false),
        CombatOwner::None
    );

}

#[test]
fn passive_triggerbot_never_blocks_an_auto_parry_deadline() {

    assert!(!triggerbot_can_override_auto_parry(false, true, true));
    assert!(!triggerbot_can_override_auto_parry(true, false, true));
    assert!(!triggerbot_can_override_auto_parry(true, true, false));
    assert!(triggerbot_can_override_auto_parry(true, true, true));

}

#[test]
fn preparry_owns_the_first_input_before_automatic_spam() {

    assert_eq!(choose_owner(false, true, false, false, false, false, true), CombatOwner::AutoParry);
    assert_eq!(choose_owner(false, false, false, false, false, false, true), CombatOwner::AutoParry);
    assert_eq!(choose_owner(false, true, false, false, false, true, false), CombatOwner::AutoParry);
    assert_eq!(choose_owner(true, true, false, false, false, false, true), CombatOwner::ManualSpam);
    assert_eq!(choose_owner(false, true, false, false, false, false, false), CombatOwner::AutoSpam);

}

#[test]
fn triggerbot_primary_commits_the_shared_approach() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 5,
        pass_phase: "tracking".to_string(),
        closing_speed: Some(500.0),
        ..Default::default()
    };
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 5;

    engine.dispatch_owner(
        ball.clone(),
        CombatOwner::Triggerbot,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now,
    );

    assert_eq!(calls.lock().unwrap().single, 1);
    assert_eq!(engine.auto_parry.fired_generation, Some(5));
    assert!(
        !engine
            .auto_parry
            .prepare_generation(&mut ball.clone(), &settings.auto_parry, false,)
    );

}

#[test]
fn zero_send_triggerbot_keeps_the_same_edge_retryable() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { single_sent: Some(0), ..Default::default() }));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.triggerbot = TriggerLatch {
        active: true,
        gate_open: true,
        ball_id: Some("ball-a".to_string()),
        fired: true,
        armed: false,
        pending_at: None,
    };

    engine.dispatch_owner(
        BallTelemetryDto {
            ball_id: Some("ball-a".to_string()),
            real_ball: true,
            local_target: true,
            local_alive: true,
            snapshot_consistent: true,
            pass_generation: 5,
            pass_phase: "tracking".to_string(),
            closing_speed: Some(500.0),
            ..Default::default()
        },
        CombatOwner::Triggerbot,
        None,
        false,
        false,
        Duration::from_millis(500),
        &AppSettings::default(),
        FeatureActivity::default(),
        None,
        now,
    );

    assert_eq!(calls.lock().unwrap().single, 1);
    assert!(!engine.triggerbot.fired);
    assert!(engine.triggerbot.armed);
    assert_eq!(engine.triggerbot.pending_at, Some(now));
    assert_eq!(engine.auto_parry.fired_generation, None);

}

#[test]
fn auto_spam_yields_when_auto_parry_can_rescue_an_active_cooldown() {

    let rescue = BallTelemetryDto {
        block_cooldown_active: true,
        cooldown_rescue_available: true,
        ..Default::default()
    };

    assert!(auto_spam_yields_to_cooldown_rescue(true, true, &rescue));
    assert!(!auto_spam_yields_to_cooldown_rescue(false, true, &rescue));
    assert!(!auto_spam_yields_to_cooldown_rescue(true, false, &rescue));
    assert!(!auto_spam_yields_to_cooldown_rescue(
        true,
        true,
        &BallTelemetryDto {
            cooldown_rescue_available: false,
            ..rescue
        },
    ));

}

#[test]
fn automatic_target_guard_requires_a_real_local_consistent_ball() {

    let valid = BallTelemetryDto {
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        ..Default::default()
    };

    assert_eq!(automatic_target_guard(&valid), None);
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            real_ball: false,
            ..valid.clone()
        }),
        Some("no_real_ball")
    );
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            local_target: false,
            ..valid.clone()
        }),
        Some("wrong_target")
    );
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            snapshot_consistent: false,
            ..valid
        }),
        Some("replication_transition")
    );

}

#[test]
fn predictive_return_only_bypasses_the_auto_parry_target_guard() {

    let predicted = BallTelemetryDto {
        real_ball: true,
        local_target: false,
        predictive_return: true,
        snapshot_consistent: true,
        ..Default::default()
    };
    assert_eq!(auto_parry_target_guard(&predicted), None);
    assert_eq!(automatic_target_guard(&predicted), Some("wrong_target"));
    assert_eq!(
        auto_parry_target_guard(&BallTelemetryDto {
            snapshot_consistent: false,
            ..predicted
        }),
        Some("replication_transition")
    );

}

#[test]
fn non_target_real_ball_cannot_dispatch_any_automatic_input() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: Arc::clone(&calls) }), now),
        ..Default::default()
    };
    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        real_ball: true,
        local_target: false,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 3,
        pass_phase: "armed".to_string(),
        ..Default::default()
    };
    engine.auto_parry.queue_intent(ball.clone());

    let parry = engine.dispatch_owner(
        ball.clone(),
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() },
        None,
        now,
    );
    let _spam = engine.dispatch_owner(
        ball,
        CombatOwner::AutoSpam,
        None,
        true,
        true,
        Duration::from_millis(500),
        &settings,
        FeatureActivity { external2_mode: true, ..Default::default() },
        None,
        now,
    );
    let calls = calls.lock().unwrap();

    assert_eq!(parry.decision, "wrong_target");
    assert_eq!(calls.single, 0);
    assert_eq!(calls.external2_single, 0);
    assert!(calls.spam.is_empty());
    assert!(calls.external2_spam.is_empty());

}

#[test]
fn external_auto_spam_preserves_the_user_selected_rate() {

    assert_eq!(external_auto_spam_rps(30), 30);
    assert_eq!(external_auto_spam_rps(300), 300);

}

#[test]
fn ability_triggerbot_always_dispatches_keyboard_q() {

    assert_eq!(ability_trigger_input(), (ParryType::Keyboard, 0x51));

}

#[test]
fn kill_pre_parry_owns_one_input_and_commits_the_generation() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: Arc::clone(&calls) }), now),
        ..Default::default()
    };
    let victim = |health, sequence, updated_at_ms| PlayerSnapshot {
        key: PlayerKey { player_address: 2, generation: 1 },
        address: 2,
        character_address: 3,
        name: "Victim".to_string(),
        health,
        max_health: 100.0,
        updated_at_ms,
        sequence,
        ..Default::default()
    };
    let hit = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        target: Some("Victim".to_string()),
        from: Some("Local".to_string()),
        local_player: Some("Local".to_string()),
        real_ball: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 4,
        ..Default::default()
    };
    engine.kill_pre_parry.observe(
        true,
        1,
        &PlayerRosterSnapshot {
            sequence: 1,
            updated_at_ms: 10_000,
            sample_time: None,
            players: Arc::from(vec![victim(100.0, 1, 10_000)]),
        },
        &hit,
        10_000,
        now,
    );
    engine.kill_pre_parry.observe(
        true,
        1,
        &PlayerRosterSnapshot {
            sequence: 2,
            updated_at_ms: 10_010,
            sample_time: None,
            players: Arc::from(vec![victim(0.0, 2, 10_010)]),
        },
        &hit,
        10_010,
        now + Duration::from_millis(10),
    );
    let ball = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 5,
        pass_phase: "tracking".to_string(),
        closing_speed: Some(500.0),
        stable_speed: Some(500.0),
        ..Default::default()
    };
    assert!(engine.kill_pre_parry.ready(&ball, 150.0, false, None, now));
    engine.auto_parry.pass_generation = 5;

    let result = engine.dispatch_owner(
        ball.clone(),
        CombatOwner::KillPreParry,
        None,
        false,
        false,
        Duration::from_millis(500),
        &AppSettings::default(),
        FeatureActivity::default(),
        None,
        now,
    );

    assert_eq!(result.decision, "kill_pre_parry_fired");
    assert_eq!(calls.lock().unwrap().single, 1);
    assert_eq!(engine.auto_parry.fired_generation, Some(5));
    assert!(!engine.kill_pre_parry.armed());
    assert!(!engine.kill_pre_parry.ready(&ball, 150.0, false, None, now));

}

#[test]
fn anti_phantom_response_is_one_shot_and_teleport_requires_a_real_ball() {

    let mut engine = CombatEngine::default();
    let marker_only = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        ..Default::default()
    };

    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &marker_only, true),
        None
    );
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &marker_only, true,),
        Some(AntiPhantomMode::UseAbility)
    );
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &marker_only, true,),
        None
    );
    assert_eq!(
        engine.next_anti_phantom(
            true,
            AntiPhantomMode::UseAbility,
            &BallTelemetryDto::default(),
            true,
        ),
        None
    );
    let real_ball = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        real_ball: true,
        position: Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &real_ball, true),
        Some(AntiPhantomMode::Teleport)
    );

}

#[test]
fn failed_anti_phantom_teleport_keeps_the_primary_intent_retryable() {

    let mut engine = CombatEngine::default();
    let ball = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        real_ball: true,
        position: Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    engine.auto_parry.pass_generation = 7;
    engine.auto_parry.intent_ready = true;

    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &ball, true),
        Some(AntiPhantomMode::Teleport)
    );
    engine.record_anti_phantom_teleport(Err("teleport rejected".to_string()));
    assert!(engine.auto_parry.has_intent());
    assert_eq!(engine.auto_parry.fired_generation, None);
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &ball, true),
        Some(AntiPhantomMode::Teleport)
    );

    engine.auto_parry.pass_generation = 8;
    engine.auto_parry.intent_ready = true;
    engine.record_anti_phantom_teleport(Ok(()));
    assert!(engine.auto_parry.has_intent());
    assert_eq!(engine.auto_parry.fired_generation, None);

}

#[test]
fn successful_current_anti_phantom_teleport_consumes_the_primary_intent() {

    let mut engine = CombatEngine::default();
    let ball = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        real_ball: true,
        position: Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        pass_generation: 7,
        ..Default::default()
    };
    engine.auto_parry.pass_generation = 7;
    engine.auto_parry.intent_ready = true;

    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &ball, true),
        Some(AntiPhantomMode::Teleport)
    );

    engine.record_anti_phantom_teleport(Ok(()));
    assert!(!engine.auto_parry.has_intent());
    assert_eq!(engine.auto_parry.fired_generation, Some(7));

}

#[test]
fn manual_spam_starts_immediately_refreshes_cps_and_never_catches_up() {

    let now = Instant::now();
    let mut manual = ManualPulseAccumulator::default();

    assert_eq!(manual.tick(true, 1_000, now), 1);
    assert_eq!(
        manual.tick(true, 1_000, now + Duration::from_micros(500)),
        0
    );
    assert_eq!(manual.tick(true, 1_000, now + Duration::from_millis(1)), 1);
    assert_eq!(
        manual.tick(true, 1_000, now + Duration::from_millis(100)),
        1
    );
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(500)), 1);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(550)), 0);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(600)), 1);
    assert_eq!(manual.tick(false, 10, now + Duration::from_millis(601)), 0);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(602)), 1);

}

#[test]
fn auto_spam_cannot_double_the_auto_parry_generation() {

    let rescue = ClashRescue { generation: Some(9), ..Default::default() };

    assert!(same_generation_spam_blocked(rescue, 9));
    assert!(!same_generation_spam_blocked(rescue, 10));

}

#[test]
fn auto_spam_can_take_a_new_inbound_pass() {

    let armed = BallTelemetryDto {
        local_target: true,
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        closing_speed: Some(120.0),
        pass_phase: "armed".to_string(),
        ..Default::default()
    };
    let committed = BallTelemetryDto {
        local_target: true,
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        closing_speed: Some(120.0),
        pass_phase: "committed".to_string(),
        ..Default::default()
    };
    let outbound = BallTelemetryDto {
        closing_speed: Some(-120.0),
        pass_phase: "outbound_proof".to_string(),
        ..committed.clone()
    };
    let delayed_target = BallTelemetryDto { local_target: false, ..committed.clone() };
    let cooldown = BallTelemetryDto { block_cooldown_active: true, ..committed.clone() };

    assert!(auto_spam_can_own(true, false, &armed));
    assert!(auto_spam_can_own(true, false, &committed));
    assert!(!auto_spam_can_own(true, false, &outbound));
    assert!(!auto_spam_can_own(true, false, &delayed_target));
    assert!(!auto_spam_can_own(true, false, &cooldown));
    assert!(!auto_spam_can_own(true, true, &cooldown));
    assert!(auto_spam_can_own(false, false, &armed));

}

#[test]
fn auto_spam_waits_for_the_auto_parry_commit_window() {

    let now = Instant::now();
    let ball = BallTelemetryDto {
        local_target: true,
        pass_generation: 9,
        pass_phase: "committed".to_string(),
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(9),
        action_at: Some(now),
        seeded: true,
        completed_generation: None,
    };

    assert!(!post_parry_spam_ready(
        true,
        &ball,
        rescue,
        false,
        now + Duration::from_millis(17),
    ));
    assert!(post_parry_spam_ready(
        true,
        &ball,
        rescue,
        false,
        now + Duration::from_millis(18),
    ));
    assert!(post_parry_spam_ready(
        true,
        &ball,
        rescue,
        true,
        now + Duration::from_millis(18),
    ));
    assert!(!post_parry_spam_ready(
        true,
        &BallTelemetryDto {
            local_target: false,
            ..ball.clone()
        },
        rescue,
        true,
        now + Duration::from_millis(19),
    ));
    assert!(!post_parry_spam_ready(
        true,
        &ball,
        ClashRescue {
            seeded: false,
            ..rescue
        },
        false,
        now + Duration::from_millis(100),
    ));

}
use super::*;
