#[test]
fn zero_transfer_enters_bounded_backoff() {

    let calls = Arc::new(Mutex::new(FakeCalls { fail: true, ..Default::default() }));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    assert!(dispatcher.begin_tick(now).is_none());
    assert!(
        dispatcher
            .send_input(InputRequest::Parry {
                press: InputPress::NoHold,
                mode: InputMode::Normal,
                parry_type: ParryType::Keyboard,
                key: 70,
            })
            .is_err()
    );
    assert!(dispatcher.blocked());
    assert!(
        dispatcher
            .begin_tick(now + Duration::from_millis(99))
            .is_none()
    );
    assert!(dispatcher.blocked());
    assert!(
        dispatcher
            .begin_tick(now + Duration::from_millis(100))
            .is_none()
    );
    assert!(!dispatcher.blocked());
    assert_eq!(calls.lock().unwrap().single, 1);

}

#[test]
fn camera_failure_does_not_back_off_a_later_primary() {

    let calls = Arc::new(Mutex::new(FakeCalls { camera_error: true, ..Default::default() }));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    assert!(
        dispatcher
            .send_input(InputRequest::MoveMouse { x: 1, y: 0 })
            .is_err()
    );
    assert!(!dispatcher.blocked());
    assert!(matches!(
        dispatcher.send_input(InputRequest::Parry {
            press: InputPress::NoHold,
            mode: InputMode::Normal,
            parry_type: ParryType::Keyboard,
            key: 70,
        }),
        Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sent == 1
    ));
    assert_eq!(calls.lock().unwrap().single, 1);

}

#[test]
fn idle_camera_restore_runs_without_a_new_primary() {

    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    let result = engine.dispatch_owner(
        BallTelemetryDto::default(),
        CombatOwner::None,
        Some((-12, 0)),
        false,
        true,
        Duration::from_millis(500),
        &AppSettings::default(),
        FeatureActivity::default(),
        None,
        now,
    );
    assert_eq!(
        result.auto_curve_restore_result.as_deref(),
        Some("camera_restored")
    );
    assert_eq!(calls.lock().unwrap().camera_moves, 1);
    assert_eq!(calls.lock().unwrap().external2_single, 0);

}

#[test]
fn zero_send_receipt_never_commits_a_single_action() {

    let calls = Arc::new(Mutex::new(FakeCalls { single_sent: Some(0), ..Default::default() }));
    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);

    assert!(matches!(
        engine.dispatch_single(CombatOwner::Triggerbot, ParryType::Keyboard, 70, false,),
        SingleDispatchOutcome::Busy
    ));
    assert_eq!(calls.lock().unwrap().single, 1);
    assert_eq!(engine.state.last_action_source, None);
    assert_eq!(engine.state.last_input_result.as_deref(), Some("sent 0/1"));

}

#[test]
fn cancelled_and_rejected_single_actions_have_distinct_outcomes() {

    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.input.guard = Some(Arc::new(|| false));

    assert!(matches!(
        engine.dispatch_single(CombatOwner::Triggerbot, ParryType::Keyboard, 70, false,),
        SingleDispatchOutcome::Cancelled
    ));
    assert_eq!(calls.lock().unwrap().single, 0);

    engine.input.guard = None;
    calls.lock().unwrap().fail = true;
    assert!(matches!(
        engine.dispatch_single(CombatOwner::Triggerbot, ParryType::Keyboard, 70, false,),
        SingleDispatchOutcome::Rejected(error)
            if error == "SendInput transferred 0/1 parry events"
    ));
    assert_eq!(calls.lock().unwrap().single, 1);

}

#[test]
fn external2_input_uses_the_typed_dispatch_path() {

    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);

    dispatcher
        .send_input(InputRequest::Parry {
            press: InputPress::NoHold,
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key: 70,
        })
        .unwrap();
    dispatcher
        .send_input(InputRequest::Spam {
            mode: InputMode::External2,
            parry_type: ParryType::Mouse,
            key: 70,
            pulses: 3,
            alternate_devices: false,
            press: InputPress::NoHold,
        })
        .unwrap();

    let calls = calls.lock().unwrap();
    assert_eq!(calls.single, 0);
    assert!(calls.spam.is_empty());
    assert_eq!(calls.external2_single, 1);
    assert_eq!(calls.external2_spam, vec![3]);

}

#[test]
fn async_release_failure_enters_bounded_backoff() {

    let calls = Arc::new(Mutex::new(FakeCalls {
        pending_error: Some("SendInput transferred 0/1 release events".to_string()),
        ..Default::default()
    }));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);

    assert_eq!(
        dispatcher.begin_tick(now).as_deref(),
        Some("SendInput transferred 0/1 release events")
    );
    assert!(dispatcher.blocked());
    assert!(calls.lock().unwrap().pending_error.is_none());
    assert!(
        dispatcher
            .begin_tick(now + Duration::from_millis(99))
            .is_none()
    );
    assert!(dispatcher.blocked());
    assert!(
        dispatcher
            .begin_tick(now + Duration::from_millis(100))
            .is_none()
    );
    assert!(!dispatcher.blocked());

}

#[test]
fn clearing_input_releases_the_current_config() {

    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    assert!(!dispatcher.sync_config(ParryType::Keyboard, 70));
    dispatcher.clear();
    assert_eq!(calls.lock().unwrap().releases, 1);

}

#[test]
fn spatial_clash_uses_command_speed_for_its_distance_window() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_target: true,
        snapshot_consistent: true,
        clash_ready: false,
        distance: Some(30.0),
        command_speed: Some(500.0),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert!(spatial_clash_ready(&ball, Some(20.0), windows));
    assert!(!spatial_clash_ready(&ball, None, windows));
    assert!(!spatial_clash_ready(
        &BallTelemetryDto {
            local_target: false,
            ..ball
        },
        Some(20.0),
        windows
    ));

}

#[test]
fn physical_clash_falls_back_for_unlisted_training_targets() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_target: true,
        snapshot_consistent: true,
        clash_ready: true,
        distance: Some(18.0),
        derived_speed: Some(220.0),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert!(physical_clash_ready(&ball, None, windows, true));
    assert!(!physical_clash_ready(&ball, None, windows, false));
    assert!(!physical_clash_ready(&ball, Some(20.0), windows, true));
    assert!(!physical_clash_ready(
        &BallTelemetryDto {
            local_target: false,
            ..ball
        },
        None,
        windows,
        true
    ));

}

#[test]
fn auto_spam_requires_a_real_inbound_reentry() {

    let settings = AppSettings::default();
    let inbound = BallTelemetryDto {
        local_target: true,
        snapshot_consistent: true,
        clash_ready: true,
        distance: Some(18.0),
        derived_speed: Some(220.0),
        closing_speed: Some(205.0),
        approach_dot: Some(0.93),
        pass_phase: "armed".to_string(),
        ..Default::default()
    };
    let windows = auto_spam_windows(&inbound, &settings);

    assert!(auto_spam_ready(&inbound, Some(12.0), windows, true));
    assert!(!auto_spam_ready(&inbound, Some(12.0), windows, false));
    assert!(!auto_spam_ready(
        &BallTelemetryDto {
            pass_phase: "outbound_proof".to_string(),
            closing_speed: Some(205.0),
            ..inbound.clone()
        },
        Some(12.0),
        windows,
        true
    ));
    assert!(!auto_spam_ready(
        &BallTelemetryDto {
            closing_speed: Some(0.0),
            approach_dot: Some(-1.0),
            ..inbound
        },
        Some(12.0),
        windows,
        true
    ));

}

#[test]
fn close_fast_pass_confirms_clash_without_a_one_tick_physics_flag() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(36.0),
        derived_speed: Some(300.0),
        ping_ms: Some(50.0),
        closing_speed: Some(280.0),
        approach_dot: Some(0.95),
        pass_phase: "committed".to_string(),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert!(clash_signal_ready(&ball, Some(20.0), windows, false));
    assert!(clash_signal_ready(&ball, Some(37.0), windows, false));
    assert!(!clash_signal_ready(&ball, Some(61.0), windows, false));
    assert!(!clash_signal_ready(
        &BallTelemetryDto {
            derived_speed: Some(100.0),
            ..ball.clone()
        },
        Some(20.0),
        windows,
        false
    ));
    assert!(clash_signal_ready(
        &BallTelemetryDto {
            derived_speed: Some(100.0),
            ..ball
        },
        Some(20.0),
        windows,
        true
    ));

}
use super::*;

#[test]
fn a_revision_change_between_input_requests_cancels_the_remaining_action() {

    use std::sync::atomic::{AtomicBool, Ordering};
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let current = Arc::new(AtomicBool::new(true));
    let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), Instant::now());
    dispatcher.sync_config(ParryType::Keyboard, 70);
    let guard = current.clone();
    dispatcher.guard = Some(Arc::new(move || guard.load(Ordering::Acquire)));
    dispatcher.send_input(InputRequest::MoveMouse { x: 1, y: 0 }).unwrap();
    current.store(false, Ordering::Release);
    let result = dispatcher.send_input(InputRequest::Parry {
        press: InputPress::NoHold,
        mode: InputMode::External2,
        parry_type: ParryType::Keyboard,
        key: 70,
    });
    assert!(matches!(result, Ok(InputDispatchReceipt::Cancelled)));
    assert_eq!(calls.lock().unwrap().external2_single, 0);
    assert_eq!(calls.lock().unwrap().releases, 1);

}

#[test]
fn a_new_settings_revision_cancels_an_undispatched_intent() {

    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), Instant::now());
    engine.input.sync_config(ParryType::Keyboard, 70);
    engine.set_input_guard(4, Arc::new(|| true));
    engine.auto_parry.queue_intent(BallTelemetryDto::default());
    assert!(engine.auto_parry.has_intent());
    engine.set_input_guard(5, Arc::new(|| true));
    assert!(!engine.auto_parry.has_intent());
    assert_eq!(calls.lock().unwrap().releases, 1);
    engine.set_input_guard(5, Arc::new(|| true));
    assert_eq!(calls.lock().unwrap().releases, 1);

}

#[test]
fn a_cancelled_parry_remains_eligible_after_the_input_scope_recovers() {

    use std::sync::atomic::{AtomicBool, Ordering};
    for rescue in [false, true] {

        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let current = Arc::new(AtomicBool::new(false));
        let mut dispatcher = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        dispatcher.sync_config(ParryType::Keyboard, 70);
        let guard = current.clone();
        dispatcher.guard = Some(Arc::new(move || guard.load(Ordering::Acquire)));
        let mut engine = AutoParryEngine::default();
        engine.pass_generation = 7;
        engine.block_cooldown_known = true;
        engine.block_cooldown_active = rescue;
        engine.cooldown_rescue_allowed = rescue;
        engine.cooldown_rescue_key = rescue.then_some(0x37);
        let settings = AppSettings::default();
        let activity = FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            cooldown_protection: true,
            input_allowed: true,
            ..Default::default()
        };
        let mut ball = BallTelemetryDto { distance: Some(12.0), ..Default::default() };
        assert!(engine.prepare_generation(&mut ball, &settings.auto_parry, false));
        ball = engine.queue_intent(ball);
        ball = engine.dispatch_ready(ball, &settings.auto_parry, activity, &mut dispatcher, now);
        assert_eq!(ball.decision, "dispatch_context_changed");
        assert_eq!(calls.lock().unwrap().external2_single, 0);
        assert_eq!(engine.fired_generation, None);
        assert!(engine.last_input_receipt.is_none());
        assert!(!engine.has_intent());

        current.store(true, Ordering::Release);
        assert!(engine.prepare_generation(&mut ball, &settings.auto_parry, false));
        ball = engine.queue_intent(ball);
        ball = engine.dispatch_ready(ball, &settings.auto_parry, activity, &mut dispatcher, now);
        assert_eq!(calls.lock().unwrap().external2_single, 1);
        assert_eq!(engine.fired_generation, Some(7));
        assert!(!engine.prepare_generation(&mut ball, &settings.auto_parry, false));

    }

}
