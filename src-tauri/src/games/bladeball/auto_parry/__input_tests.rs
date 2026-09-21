use super::*;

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

    input
        .dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 3, true)
        .unwrap();
    input
        .dispatch_spam(InputMode::External2, ParryType::Keyboard, 0x46, 1, true)
        .unwrap();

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
