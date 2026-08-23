#[test]
fn zero_transfer_enters_bounded_backoff() {
    let calls = Arc::new(Mutex::new(FakeCalls {
        fail: true,
        ..Default::default()
    }));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );
    assert!(dispatcher.begin_tick(now).is_none());
    assert!(
        dispatcher
            .send_input(InputRequest::Parry {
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
fn external2_input_uses_the_typed_dispatch_path() {
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );

    dispatcher
        .send_input(InputRequest::Parry {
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
    let mut dispatcher = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );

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
    let mut dispatcher = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );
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
