use super::*;

fn captured_turn() -> (BallTelemetryDto, f32) {
    #[derive(Deserialize)]
    struct Capture {
        ball: BallTelemetryDto,
        closest_player_distance: f32,
    }
    let capture: Capture = serde_json::from_str(include_str!("__clash_turn.json")).unwrap();
    (capture.ball, capture.closest_player_distance)
}

#[test]
fn a_new_clash_turn_can_belong_to_auto_spam_before_auto_parry_fires() {
    let (ball, _) = captured_turn();
    assert_eq!(ball.pass_phase, "armed");
    assert_eq!(ball.decision, "awaiting_physical_turn");
    assert!(auto_spam_can_own(true, false, &ball));
}

#[test]
fn captured_clash_uses_one_shared_input_and_waits_for_a_new_pass() {
    let (ball, closest) = captured_turn();
    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.auto_parry.pass_generation = ball.pass_generation;
    engine.auto_parry.block_cooldown_known = true;
    engine.input = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 10;
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut decision = SourceSpamDecision::default();
    engine.spam_turn(&mut decision, &ball, Some(closest), &settings);
    assert!(decision.ready);
    assert_eq!(decision.reason, "clash_return");
    assert!(!engine.auto_parry.has_intent());
    let sent = engine.dispatch_auto_spam(
        ball.clone(),
        &settings,
        activity,
        Some(closest),
        now,
        __SOURCE_PARRY_WINDOW,
    );
    assert_eq!(sent.decision, "clash_spam");
    assert_eq!(engine.state.last_action_source, Some(CombatOwner::AutoSpam));
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(engine.auto_rate.value(now), 1.0);
    assert_eq!(
        engine.auto_parry.fired_generation,
        Some(ball.pass_generation)
    );

    for acknowledged in [false, true] {
        if acknowledged {
            engine.auto_parry.block_cooldown_active = true;
            engine
                .auto_parry
                .update_input_ack(now + Duration::from_millis(30));
            engine.auto_parry.block_cooldown_active = false;
        }
        engine.spam_turn(&mut decision, &ball, Some(closest), &settings);
        assert!(!decision.ready);
        engine.dispatch_auto_spam(
            ball.clone(),
            &settings,
            activity,
            Some(closest),
            now + Duration::from_millis(50),
            __SOURCE_PARRY_WINDOW,
        );
        let mut copy = ball.clone();
        assert!(
            !engine
                .auto_parry
                .prepare_generation(&mut copy, &settings.auto_parry, false)
        );
    }
    assert_eq!(calls.lock().unwrap().external2_single, 1);

    engine.auto_parry.target_departed = true;
    engine.auto_parry.arm_next_pass(ball.distance.unwrap());
    let next = BallTelemetryDto {
        pass_generation: engine.auto_parry.pass_generation,
        ..ball
    };
    engine.spam_turn(&mut decision, &next, Some(closest), &settings);
    assert!(decision.ready);
    engine.auto_parry.queue_intent(next.clone());
    engine.dispatch_auto_spam(
        next.clone(),
        &settings,
        activity,
        Some(closest),
        now + Duration::from_millis(80),
        __SOURCE_PARRY_WINDOW,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(engine.auto_parry.fired_generation, None);
    engine.dispatch_auto_spam(
        next,
        &settings,
        activity,
        Some(closest),
        now + Duration::from_millis(120),
        __SOURCE_PARRY_WINDOW,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 2);
}

#[test]
fn clash_handoff_keeps_target_motion_cooldown_and_input_guards() {
    let (ball, closest) = captured_turn();
    let settings = AppSettings::default();
    let mut engine = CombatEngine::default();
    engine.auto_parry.block_cooldown_known = true;
    for invalid in [
        BallTelemetryDto {
            local_target: false,
            ..ball.clone()
        },
        BallTelemetryDto {
            local_alive: false,
            ..ball.clone()
        },
        BallTelemetryDto {
            real_ball: false,
            ..ball.clone()
        },
        BallTelemetryDto {
            snapshot_consistent: false,
            ..ball.clone()
        },
        BallTelemetryDto {
            closing_speed: Some(-100.0),
            ..ball.clone()
        },
        BallTelemetryDto {
            approach_dot: Some(-1.0),
            ..ball.clone()
        },
        BallTelemetryDto {
            time_to_impact_ms: Some(300.0),
            ..ball.clone()
        },
        BallTelemetryDto {
            pulse_active: true,
            ..ball.clone()
        },
    ] {
        let mut decision = SourceSpamDecision::default();
        engine.spam_turn(&mut decision, &invalid, Some(closest), &settings);
        assert!(!decision.ready);
    }
    engine.auto_parry.block_cooldown_known = false;
    engine.auto_parry.block_cooldown_active = false;
    let mut decision = SourceSpamDecision::default();
    engine.spam_turn(&mut decision, &ball, Some(closest), &settings);
    assert!(!decision.ready);
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    let mut decision = SourceSpamDecision::default();
    engine.spam_turn(&mut decision, &ball, Some(closest), &settings);
    assert!(!decision.ready);
    assert_eq!(decision.reason, "spam_blocked_by_cooldown");
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = false;
    engine.auto_parry.pass_generation = ball.pass_generation;
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    engine.input = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );
    engine.input.guard = Some(Arc::new(|| false));
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    engine.dispatch_auto_spam(
        ball.clone(),
        &settings,
        activity,
        Some(closest),
        now,
        __SOURCE_PARRY_WINDOW,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 0);
    assert_eq!(engine.auto_parry.fired_generation, None);
    engine.input.guard = Some(Arc::new(|| true));
    engine.dispatch_auto_spam(
        ball,
        &settings,
        activity,
        Some(closest),
        now,
        __SOURCE_PARRY_WINDOW,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);
}
