use super::*;
use crate::games::bladeball::auto_parry::{AutoParryEngine, BallTelemetryDto, FeatureActivity};
use crate::settings::AutoParrySettings;

const primary_hold: Duration = Duration::from_millis(24);

#[test]
fn expired_primary_does_not_block_the_next_parry_or_spam() {

    for keyboard in [false, true] {
        for spam in [false, true] {

            let edges = Arc::new(Mutex::new(Vec::new()));
            let captured = edges.clone();
            let auth = AuthControl::default();
            auth.enable_dev_bypass();
            let mut events = InputEvents::default();
            events.send = Some(Arc::new(move |inputs| {

                for input in inputs {

                    // the input tag selects the matching union field.
                    let released = unsafe {
                        if input.r#type == INPUT_KEYBOARD {
                            input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP)
                        } else {
                            input.Anonymous.mi.dwFlags.contains(MOUSEEVENTF_LEFTUP)
                        }
                    };
                    captured.lock().unwrap().push(released);

                }
                inputs.len() as u32

            }));
            let mut input = WindowsInput::with_events(AuthService::new(auth), events);
            let old = HeldInput {
                scan: scan_code(70).unwrap(),
                sequence: 77,
                release_at: Some(Instant::now() - Duration::from_millis(1)),
            };
            // the idle worker has no notification for this already expired ownership.
            {

                let mut held = input.releases.held.lock();
                if keyboard {
                    held.keyboard = Some(old);
                } else {
                    held.mouse = Some(old);
                }

            }
            let parry_type = if keyboard {
                ParryType::Keyboard
            } else {
                ParryType::Mouse
            };
            if spam {

                let receipt = input.dispatch_spam(InputMode::External2, parry_type, 70, 1, false).unwrap();
                assert_eq!(receipt.completed_pulses, 1, "keyboard={keyboard}");
                assert_eq!(*edges.lock().unwrap(), vec![true, false, true]);

            } else {

                let receipt = input.dispatch_press(InputPress::Hold(primary_hold), parry_type, 70).unwrap();
                assert_eq!(receipt.sent, 1, "keyboard={keyboard}");
                assert!(edges.lock().unwrap().starts_with(&[true, false]));

            }

        }
    }

}

#[test]
fn pending_or_failed_release_keeps_spam_blocked() {

    for release_at in [Some(Instant::now() + Duration::from_secs(60)), None] {

        let auth = AuthControl::default();
        auth.enable_dev_bypass();
        let mut events = InputEvents::default();
        events.send = Some(Arc::new(|inputs| inputs.len() as u32));
        let mut input = WindowsInput::with_events(AuthService::new(auth), events);
        input.releases.held.lock().keyboard =
            Some(HeldInput { scan: scan_code(70).unwrap(), sequence: 77, release_at });
        let receipt = input.dispatch_spam(InputMode::External2, ParryType::Keyboard, 70, 1, false).unwrap();
        assert_eq!(receipt.sent_events, 0);
        assert!(input.keyboard_held());

    }

}

#[test]
fn camera_steps_keep_relative_motion_and_allow_message_coalescing() {

    let input = mouse_move_input(16, -3);
    // mouse_move_input initializes the mouse member selected by this tag.
    assert_eq!(input.r#type, INPUT_MOUSE);
    let mouse = unsafe { input.Anonymous.mi };
    assert_eq!((mouse.dx, mouse.dy), (16, -3));
    assert_eq!(mouse.dwFlags, MOUSEEVENTF_MOVE);

}

#[test]
fn curve_preparation_separates_camera_steps_from_the_native_parry_edges() {

    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        let tags = inputs.iter().map(|input| input.r#type).collect::<Vec<_>>();
        captured.lock().unwrap().push(tags);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    for mode in [false, true] {

        calls.lock().unwrap().clear();
        let mut engine = AutoParryEngine::default();
        engine.pass_generation = 7;
        let now = Instant::now();
        let mut telemetry = BallTelemetryDto {
            conservative_tti_ms: Some(400.0),
            preferred_lead_ms: Some(200.0),
            ..Default::default()
        };
        for elapsed in [0, 25, 50, 75, 100, 125] {

            telemetry.conservative_tti_ms = Some(400.0 - elapsed as f32 * 1.35);
            engine.prepare_curve(
                &mut telemetry,
                &AutoParrySettings::default(),
                &mut input,
                Some((1, 1, -1)),
                true,
                now + Duration::from_millis(elapsed),
            );

        }
        let result = engine.dispatch_ready(
            telemetry,
            &AutoParrySettings::default(),
            FeatureActivity {
                auto_parry: true,
                auto_curve: true,
                external2_mode: mode,
                input_allowed: true,
                ..Default::default()
            },
            &mut input,
            now + Duration::from_millis(140),
        );
        assert_eq!(result.input_receipt.unwrap().sent, 1);
        assert_eq!(
            result.auto_curve_result.as_deref(),
            Some("camera_prepared_before_parry")
        );
        let deadline = Instant::now() + Duration::from_millis(200);
        while calls.lock().unwrap().iter().filter(|batch| **batch == vec![INPUT_KEYBOARD]).count() < 2
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(1));
        }
        let batches = calls.lock().unwrap();
        assert!(batches.len() >= 4, "mode={mode}");
        assert!(
            batches[..batches.len() - 2]
                .iter()
                .all(|batch| *batch == vec![INPUT_MOUSE]),
            "mode={mode}"
        );
        assert_eq!(
            &batches[batches.len() - 2..],
            &[vec![INPUT_KEYBOARD], vec![INPUT_KEYBOARD]],
            "mode={mode}"
        );

    }

}

#[test]
fn curved_primary_recovers_from_a_camera_only_transfer() {

    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        let mut calls = captured.lock().unwrap();
        calls.push(inputs.len());
        if calls.len() == 1 { 1 } else { inputs.len() as u32 }

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    let (receipt, camera_moved) = input.dispatch_curved_press(ParryType::Keyboard, 70, 120, 0).unwrap();
    assert_eq!(*calls.lock().unwrap(), vec![3, 2]);
    assert!(camera_moved);
    assert_eq!(receipt.sent, 2);
    assert!(!input.keyboard_held());

}

#[test]
fn curved_primary_releases_a_partially_transferred_key() {

    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        let mut calls = captured.lock().unwrap();
        calls.push(inputs.len());
        if calls.len() == 1 { 2 } else { inputs.len() as u32 }

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    let (receipt, camera_moved) = input.dispatch_curved_press(ParryType::Keyboard, 70, -120, 0).unwrap();
    assert_eq!(*calls.lock().unwrap(), vec![3, 1]);
    assert!(camera_moved);
    assert_eq!(receipt.sent, 1);
    assert!(receipt.partial);
    assert!(!input.keyboard_held());

}

#[test]
fn no_hold_submits_both_edges_together_for_parry_and_spam() {

    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        // each input tag selects its initialized union member.
        let edges: Vec<_> = inputs
            .iter()
            .map(|input| unsafe {
                if input.r#type == INPUT_KEYBOARD {
                    input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP)
                } else {
                    input.Anonymous.mi.dwFlags.contains(MOUSEEVENTF_LEFTUP)
                }
            })
            .collect();
        captured.lock().unwrap().push(edges);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    for mode in [InputMode::Normal, InputMode::External2] {
        for parry_type in [ParryType::Keyboard, ParryType::Mouse] {

            let InputDispatchReceipt::Parry(receipt) = input
                .send_input(InputRequest::Parry { mode, parry_type, key: 70, press: InputPress::NoHold })
                .unwrap()
            else {
                panic!("wrong receipt")
            };
            assert_eq!(receipt.sent, 2);
            assert!(!receipt.partial);
            input
                .send_input(InputRequest::Spam {
                    mode,
                    parry_type,
                    key: 70,
                    pulses: 2,
                    alternate_devices: false,
                    press: InputPress::NoHold,
                })
                .unwrap();
            assert!(!input.keyboard_held());
            assert!(input.releases.held.lock().mouse.is_none());

        }
    }
    drop(input);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 8);
    for pair in calls.chunks_exact(2) {

        assert_eq!(pair[0], vec![false, true]);
        assert_eq!(pair[1], vec![false, true, false, true]);

    }

}

#[test]
fn no_hold_preserves_an_existing_hold_until_explicit_release() {

    let (sender, receiver) = std::sync::mpsc::channel();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        sender.send(inputs.len()).unwrap();
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    input
        .dispatch_held(Some(scan_code(70).unwrap()), Duration::from_secs(5), unix_ms(), Instant::now())
        .unwrap();
    assert_eq!(receiver.recv().unwrap(), 1);
    let busy = input.dispatch_press(InputPress::NoHold, ParryType::Keyboard, 70).unwrap();
    assert_eq!(busy.sent, 0);
    assert!(receiver.try_recv().is_err());
    input.release(ParryType::Keyboard, 70);
    assert_eq!(receiver.recv().unwrap(), 1);
    assert!(!input.keyboard_held());
    drop(input);
    assert!(receiver.try_recv().is_err());

}

#[test]
fn repeated_spam_has_distinct_press_and_release_edges() {

    let (sender, receiver) = std::sync::mpsc::channel();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        for input in inputs {

            assert_eq!(input.r#type, INPUT_KEYBOARD);
            // the input type was checked before reading its keyboard field.
            let released = unsafe { input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP) };
            sender.send((Instant::now(), released)).unwrap();

        }
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    let mut widths = Vec::new();
    for _ in 0..64 {

        let receipt = input.dispatch_spam_hold(ParryType::Keyboard, 70, 1, Duration::from_millis(5)).unwrap();
        assert_eq!(receipt.sent_events, 1);
        let (down, released) = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(!released);
        let (up, released) = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(released);
        assert!(!input.keyboard_held());
        let width = up.duration_since(down).as_micros();
        assert!(width >= 5_000);
        widths.push(width);

    }
    widths.sort_unstable();
    println!(
        "5 ms key pulse: p50={} us p95={} us max={} us",
        widths[32], widths[60], widths[63]
    );
    assert!(receiver.try_recv().is_err());

}

#[test]
fn external2_spam_preserves_a_key_down_interval() {

    let captured = Arc::new(Mutex::new(Vec::new()));
    let observed = captured.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        observed.lock().unwrap().push((Instant::now(), inputs.len()));
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    input
        .send_input(InputRequest::Spam {
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key: 70,
            pulses: 1,
            alternate_devices: false,
            press: InputPress::Hold(Duration::from_millis(5)),
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_millis(100);
    while captured.lock().unwrap().len() < 2 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    let calls = captured.lock().unwrap();
    assert_eq!(calls.len(), 2, "down and up must be separate submissions");
    assert_eq!((calls[0].1, calls[1].1), (1, 1));
    assert!(calls[1].0.duration_since(calls[0].0) >= Duration::from_millis(5));

}

#[test]
fn primary_mouse_press_spans_a_sixty_fps_sample() {

    let (sender, receiver) = std::sync::mpsc::channel();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        sender.send((Instant::now(), inputs.len())).unwrap();
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    let receipt = input.dispatch_press(InputPress::Hold(primary_hold), ParryType::Mouse, 70).unwrap();
    assert_eq!((receipt.requested, receipt.sent), (1, 1));
    let (down_at, down_count) = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
    let (up_at, up_count) = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!((down_count, up_count), (1, 1));
    assert!(up_at.duration_since(down_at) >= primary_hold);
    assert!(input.releases.held.lock().mouse.is_none());

}

#[test]
fn primary_press_falls_back_to_a_pulse_when_the_release_worker_is_missing() {

    let (sender, receiver) = std::sync::mpsc::channel();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        sender.send(inputs.len()).unwrap();
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    let worker = input.release_worker.take().unwrap();
    let receipt = input.dispatch_press(InputPress::Hold(primary_hold), ParryType::Mouse, 70).unwrap();
    assert_eq!((receipt.requested, receipt.sent), (2, 2));
    assert_eq!(receiver.recv_timeout(Duration::from_secs(1)).unwrap(), 2);
    assert!(receiver.try_recv().is_err());
    assert!(input.releases.held.lock().mouse.is_none());
    input.releases.held.lock().stopped = true;
    input.wake_releases().unwrap();
    worker.join().unwrap();

}

#[test]
fn spam_submits_every_click_pair_in_one_batch() {

    use std::sync::atomic::{AtomicU64, Ordering};

    let calls = Arc::new(AtomicU64::new(0));
    let events_seen = Arc::new(AtomicU64::new(0));
    let observed_calls = calls.clone();
    let observed_events = events_seen.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        observed_calls.fetch_add(1, Ordering::Relaxed);
        observed_events.fetch_add(inputs.len() as u64, Ordering::Relaxed);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    let receipt = input.dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 4, false).unwrap();

    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(events_seen.load(Ordering::Relaxed), 8);
    assert_eq!(receipt.completed_pulses, 4);
    assert!(!receipt.emergency_release);

}

#[test]
fn spam_sends_only_requested_pairs_and_caps_large_bursts() {

    use std::sync::atomic::{AtomicU64, Ordering};

    let calls = Arc::new(AtomicU64::new(0));
    let events_seen = Arc::new(AtomicU64::new(0));
    let observed_calls = calls.clone();
    let observed_events = events_seen.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        assert!(inputs.len() <= 8 && inputs.len().is_multiple_of(2));
        for pair in inputs.chunks_exact(2) {
            assert_eq!(pair[0].r#type, pair[1].r#type);
        }
        observed_calls.fetch_add(1, Ordering::Relaxed);
        observed_events.fetch_add(inputs.len() as u64, Ordering::Relaxed);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    for mode in [InputMode::Normal, InputMode::External2] {
        for parry_type in [ParryType::Keyboard, ParryType::Mouse] {
            for alternate_devices in [false, true] {

                if mode == InputMode::Normal && parry_type == ParryType::Keyboard && !alternate_devices {
                    continue;
                }
                for requested in [0, 1, 2, 3, 4, 5, u32::MAX] {

                    calls.store(0, Ordering::Relaxed);
                    events_seen.store(0, Ordering::Relaxed);
                    let pulses = requested.min(4);
                    let deadline = Instant::now() + Duration::from_secs(1);
                    let receipt = loop {

                        let receipt = input.dispatch_spam(mode, parry_type, 70, requested, alternate_devices).unwrap();
                        if pulses == 0 || receipt.sent_events > 0 {
                            break receipt;
                        }
                        assert!(Instant::now() < deadline, "{receipt:?}");
                        thread::yield_now();

                    };
                    assert_eq!(receipt.requested_pulses, pulses);
                    assert_eq!(receipt.completed_pulses, pulses);
                    assert_eq!(receipt.requested_events, pulses * 2);
                    assert_eq!(receipt.sent_events, pulses * 2);
                    assert_eq!(calls.load(Ordering::Relaxed), u64::from(pulses > 0));
                    assert_eq!(events_seen.load(Ordering::Relaxed), u64::from(pulses * 2));
                    assert!(!receipt.emergency_release);

                }

            }
        }
    }

}

#[test]
fn fury_combo_alternates_mouse_and_keyboard_across_batches() {

    let observed = Arc::new(Mutex::new(Vec::new()));
    let captured = observed.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().extend(inputs.iter().map(|input| input.r#type));
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    for pulses in [3, 1] {

        let next_keyboard = input.combo_next_keyboard;
        let releases = input.releases.clone();
        let owned = releases.held.lock();
        let busy = input.dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, pulses, true).unwrap();
        assert_eq!(busy.completed_pulses, 0);
        assert_eq!(busy.sent_events, 0);
        assert_eq!(input.combo_next_keyboard, next_keyboard);
        drop(owned);

        let deadline = Instant::now() + Duration::from_secs(1);
        loop {

            let receipt = input.dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, pulses, true).unwrap();
            if receipt.completed_pulses > 0 {

                assert_eq!(receipt.completed_pulses, pulses);
                assert_eq!(receipt.sent_events, pulses * 2);
                assert!(!receipt.emergency_release);
                break;

            }
            assert_eq!(receipt.requested_events, 0, "{receipt:?}");
            assert_eq!(receipt.sent_events, 0, "{receipt:?}");
            assert_eq!(input.combo_next_keyboard, next_keyboard);
            assert!(Instant::now() < deadline, "{receipt:?}");
            thread::yield_now();

        }

    }

    assert_eq!(
        *observed.lock().unwrap(),
        vec![
            INPUT_MOUSE,
            INPUT_MOUSE,
            INPUT_KEYBOARD,
            INPUT_KEYBOARD,
            INPUT_MOUSE,
            INPUT_MOUSE,
            INPUT_KEYBOARD,
            INPUT_KEYBOARD,
        ]
    );

}

#[test]
fn spam_batch_never_schedules_delayed_input() {

    use std::sync::atomic::{AtomicU64, Ordering};

    let calls = Arc::new(AtomicU64::new(0));
    let observed = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        observed.fetch_add(1, Ordering::Relaxed);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    let receipt = input.dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 4, true).unwrap();

    assert_eq!(receipt.completed_pulses, 4);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    thread::sleep(Duration::from_millis(20));
    assert_eq!(calls.load(Ordering::Relaxed), 1);

}

#[test]
fn cancellation_does_not_release_a_key_we_never_pressed() {

    use std::sync::atomic::{AtomicU64, Ordering};
    let sent = Arc::new(AtomicU64::new(0));
    let observed = sent.clone();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        observed.fetch_add(inputs.len() as u64, Ordering::Relaxed);
        inputs.len() as u32

    }));
    let mut input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
    input.release(ParryType::Keyboard, 0x46);
    drop(input);
    assert_eq!(sent.load(Ordering::Relaxed), 0);

}

#[test]
#[ignore = "requires the focused task-owned native input fixture"]
fn native_keyboard_release_fixture() {

    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let pid: u32 = std::env::var("FATOMIC_INPUT_FIXTURE_PID").unwrap().parse().unwrap();
    let hwnd: usize = std::env::var("FATOMIC_INPUT_FIXTURE_HWND").unwrap().parse().unwrap();
    let focused = || {

        // the harness window and process must still match before each test input.
        let window = unsafe { GetForegroundWindow() };
        let mut current_pid = 0;
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut current_pid));
        }
        window.0 as usize == hwnd && current_pid == pid

    };
    let is_up = |key| unsafe { GetAsyncKeyState(key) >= 0 };
    assert!(
        focused(),
        "focus the task-owned fixture before running this test"
    );
    assert!(is_up(0x46) && is_up(0x51), "a test key is already held");
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut input = WindowsInput::with_auth(AuthService::new(auth));
    let normal = input.dispatch_parry(InputMode::External2, ParryType::Keyboard, 0x46).unwrap();
    assert_eq!(normal.sent, 1);
    thread::sleep(Duration::from_millis(80));
    assert!(is_up(0x46));
    assert!(!input.keyboard_held());
    assert!(focused());
    input.sequence += 1;
    input
        .dispatch_held(Some(scan_code(0x51).unwrap()), Duration::from_secs(5), unix_ms(), Instant::now())
        .unwrap();
    thread::sleep(Duration::from_millis(30));
    assert!(!is_up(0x51));
    input.release(ParryType::Keyboard, 0x46);
    thread::sleep(Duration::from_millis(30));
    assert!(is_up(0x51));
    assert!(focused());
    input.sequence += 1;
    input
        .dispatch_held(Some(scan_code(0x46).unwrap()), Duration::from_secs(5), unix_ms(), Instant::now())
        .unwrap();
    thread::sleep(Duration::from_millis(30));
    assert!(!is_up(0x46));
    drop(input);
    thread::sleep(Duration::from_millis(30));
    assert!(is_up(0x46) && is_up(0x51));

}

#[test]
fn a_release_in_flight_cannot_block_a_new_parry() {

    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut input = WindowsInput::with_auth(AuthService::new(auth));
    let releases = input.releases.clone();
    let owned = releases.held.lock();
    let receipt = input.dispatch_parry(InputMode::External2, ParryType::Keyboard, 0x46).unwrap();
    assert_eq!(receipt.sent, 0);
    assert!(receipt.partial);
    assert_eq!(receipt.send_us, 0);
    drop(owned);

}

#[test]
fn external2_keyboard_uses_a_held_pulse() {

    assert_eq!(
        parry_dispatch(InputMode::External2, ParryType::Keyboard),
        ParryDispatch::HeldKeyboard
    );

}

#[test]
fn more_even_primary_mouse_uses_a_held_pulse() {

    assert_eq!(
        parry_dispatch(InputMode::Normal, ParryType::Mouse),
        ParryDispatch::HeldMouse
    );
    assert_eq!(
        parry_dispatch(InputMode::External2, ParryType::Mouse),
        ParryDispatch::HeldMouse
    );

}

fn right_mouse_flags(inputs: &[INPUT]) -> Vec<u32> {

    inputs
        .iter()
        .map(|input| {

            assert_eq!(input.r#type, INPUT_MOUSE);
            // the mouse tag selects the initialized union member.
            unsafe { input.Anonymous.mi.dwFlags.0 }

        })
        .collect()

}

#[test]
fn right_mouse_click_submits_both_edges_without_a_hold() {

    let calls = Arc::new(Mutex::new(Vec::<Vec<u32>>::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().push(right_mouse_flags(inputs));
        inputs.len() as u32

    }));

    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    assert!(input.send_right_mouse().is_ok());
    assert_eq!(*calls.lock().unwrap(), vec![vec![MOUSEEVENTF_RIGHTDOWN.0, MOUSEEVENTF_RIGHTUP.0]]);
    assert!(input.releases.held.lock().right_mouse.is_none());

}

#[test]
fn partial_right_mouse_click_releases_the_transferred_down_edge() {

    let calls = Arc::new(Mutex::new(Vec::<Vec<u32>>::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().push(right_mouse_flags(inputs));
        1

    }));

    let mut input = WindowsInput::with_events(AuthService::new(auth), events);
    assert_eq!(input.send_right_mouse().unwrap_err(), "SendInput transferred 1/2 right mouse events");
    assert_eq!(*calls.lock().unwrap(), vec![
        vec![MOUSEEVENTF_RIGHTDOWN.0, MOUSEEVENTF_RIGHTUP.0],
        vec![MOUSEEVENTF_RIGHTUP.0],
    ]);
    assert!(input.releases.held.lock().right_mouse.is_none());
    assert!(input.take_error().is_none());

}

#[test]
fn rejected_right_mouse_release_keeps_ownership_and_blocks_replay() {

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let calls = Arc::new(Mutex::new(Vec::<Vec<u32>>::new()));
    let captured = calls.clone();
    let accepted = Arc::new(AtomicBool::new(false));
    let release_allowed = accepted.clone();
    let pairs = Arc::new(AtomicUsize::new(0));
    let pair_count = pairs.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().push(right_mouse_flags(inputs));
        if inputs.len() == 2 {
            if pair_count.fetch_add(1, Ordering::AcqRel) == 0 {
                1
            } else {
                2
            }
        } else {
            u32::from(release_allowed.load(Ordering::Acquire))
        }

    }));

    let mut input = WindowsInput::with_events(AuthService::new(auth.clone()), events);
    assert_eq!(input.send_right_mouse().unwrap_err(), "SendInput transferred 1/2 right mouse events; right mouse release remains pending");
    assert!(input.releases.held.lock().right_mouse.is_some());
    assert!(input.diagnostics().mouse_held);
    assert_eq!(input.send_right_mouse().unwrap_err(), "right mouse release remains pending");
    assert_eq!(pairs.load(Ordering::Acquire), 1);

    input.auth = AuthService::new(AuthControl::default());
    accepted.store(true, Ordering::Release);
    assert_eq!(input.send_right_mouse().unwrap_err(), "previous right mouse release recovered; retry action");
    assert!(input.releases.held.lock().right_mouse.is_none());
    assert!(!input.diagnostics().mouse_held);
    assert_eq!(pairs.load(Ordering::Acquire), 1);
    input.auth = AuthService::new(auth);
    assert!(input.send_right_mouse().is_ok());
    assert_eq!(pairs.load(Ordering::Acquire), 2);
    assert_eq!(calls.lock().unwrap().last(), Some(&vec![MOUSEEVENTF_RIGHTDOWN.0, MOUSEEVENTF_RIGHTUP.0]));

}

#[test]
fn zero_right_mouse_events_do_not_claim_ownership() {

    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = calls.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().push(inputs.len());
        0

    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    assert_eq!(input.send_right_mouse().unwrap_err(), "SendInput transferred 0/2 right mouse events");
    assert!(input.releases.held.lock().right_mouse.is_none());
    drop(input);
    assert_eq!(*calls.lock().unwrap(), vec![2]);

}

#[test]
fn shutdown_releases_a_pending_right_mouse_without_touching_left_mouse() {

    let calls = Arc::new(Mutex::new(Vec::<u32>::new()));
    let captured = calls.clone();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {

        captured.lock().unwrap().extend(right_mouse_flags(inputs));
        inputs.len() as u32

    }));
    let input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
    let releases = input.releases.clone();
    releases.held.lock().right_mouse = Some(HeldInput { scan: 0, sequence: 7, release_at: None });

    drop(input);
    let held = releases.held.lock();
    assert!(held.right_mouse.is_none());
    assert!(held.mouse.is_none());
    assert_eq!(*calls.lock().unwrap(), vec![MOUSEEVENTF_RIGHTUP.0]);

}
