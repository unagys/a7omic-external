use super::*;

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
                .send_input(InputRequest::Parry {
                    mode,
                    parry_type,
                    key: 70,
                    press: InputPress::NoHold,
                })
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
        .dispatch_held(
            Some(scan_code(70).unwrap()),
            Duration::from_secs(5),
            unix_ms(),
            Instant::now(),
        )
        .unwrap();
    assert_eq!(receiver.recv().unwrap(), 1);
    let busy = input
        .dispatch_press(InputPress::NoHold, ParryType::Keyboard, 70)
        .unwrap();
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
        let receipt = input
            .dispatch_spam_hold(ParryType::Keyboard, 70, 1, Duration::from_millis(5))
            .unwrap();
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
        observed
            .lock()
            .unwrap()
            .push((Instant::now(), inputs.len()));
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

    let receipt = input
        .dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 4, false)
        .unwrap();

    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(events_seen.load(Ordering::Relaxed), 8);
    assert_eq!(receipt.completed_pulses, 4);
    assert!(!receipt.emergency_release);
}

#[test]
fn fury_combo_alternates_mouse_and_keyboard_across_batches() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let captured = observed.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut events = InputEvents::default();
    events.send = Some(Arc::new(move |inputs| {
        captured
            .lock()
            .unwrap()
            .extend(inputs.iter().map(|input| input.r#type));
        inputs.len() as u32
    }));
    let mut input = WindowsInput::with_events(AuthService::new(auth), events);

    for pulses in [3, 1] {
        let next_keyboard = input.combo_next_keyboard;
        let releases = input.releases.clone();
        let owned = releases.held.lock();
        let busy = input
            .dispatch_spam(
                InputMode::External2,
                ParryType::Keyboard,
                0x46,
                pulses,
                true,
            )
            .unwrap();
        assert_eq!(busy.completed_pulses, 0);
        assert_eq!(busy.sent_events, 0);
        assert_eq!(input.combo_next_keyboard, next_keyboard);
        drop(owned);

        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            let receipt = input
                .dispatch_spam(
                    InputMode::External2,
                    ParryType::Keyboard,
                    0x46,
                    pulses,
                    true,
                )
                .unwrap();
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

    let receipt = input
        .dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 4, true)
        .unwrap();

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
    let pid: u32 = std::env::var("FATOMIC_INPUT_FIXTURE_PID")
        .unwrap()
        .parse()
        .unwrap();
    let hwnd: usize = std::env::var("FATOMIC_INPUT_FIXTURE_HWND")
        .unwrap()
        .parse()
        .unwrap();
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
    let normal = input
        .dispatch_parry(InputMode::External2, ParryType::Keyboard, 0x46)
        .unwrap();
    assert_eq!(normal.sent, 1);
    thread::sleep(Duration::from_millis(80));
    assert!(is_up(0x46));
    assert!(!input.keyboard_held());
    assert!(focused());
    input.sequence += 1;
    input
        .dispatch_held(
            Some(scan_code(0x51).unwrap()),
            Duration::from_secs(5),
            unix_ms(),
            Instant::now(),
        )
        .unwrap();
    thread::sleep(Duration::from_millis(30));
    assert!(!is_up(0x51));
    input.release(ParryType::Keyboard, 0x46);
    thread::sleep(Duration::from_millis(30));
    assert!(is_up(0x51));
    assert!(focused());
    input.sequence += 1;
    input
        .dispatch_held(
            Some(scan_code(0x46).unwrap()),
            Duration::from_secs(5),
            unix_ms(),
            Instant::now(),
        )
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
    let receipt = input
        .dispatch_parry(InputMode::External2, ParryType::Keyboard, 0x46)
        .unwrap();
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
