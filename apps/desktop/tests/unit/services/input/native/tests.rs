use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

#[test]
fn keyboard_requests_do_not_construct_or_call_a_mouse_hit_test() {

    for mode in [InputMode::Normal, InputMode::External2] {
        for press in [InputPress::NoHold, InputPress::Hold(Duration::from_millis(5))] {
            for request in [
                InputRequest::Parry { mode, press, parry_type: ParryType::Keyboard, key: 70 },
                InputRequest::Spam {
                    mode,
                    press,
                    parry_type: ParryType::Keyboard,
                    key: 70,
                    pulses: 1,
                    alternate_devices: false,
                },
            ] {

                let hit_tests = Arc::new(AtomicU64::new(0));
                let observed = hit_tests.clone();
                let valid = input_guard(&request, Some(Arc::new(|| true)), move || {

                    observed.fetch_add(1, Ordering::Relaxed);
                    Arc::new(|| false)

                });
                assert_eq!(hit_tests.load(Ordering::Relaxed), 0, "{request:?}");
                assert!(valid.unwrap()(), "keyboard focus cannot depend on a pointer hit test");

            }
        }
    }

}

#[test]
fn pointer_requests_recheck_ownership_and_focus_before_each_send() {

    let requests = [
        InputRequest::MoveMouse { x: 1, y: 2 },
        InputRequest::CurvedParry {
            mode: InputMode::Normal,
            parry_type: ParryType::Keyboard,
            key: 70,
            x: 1,
            y: 2,
        },
        InputRequest::MouseButton { pressed: true },
        InputRequest::TimedClick { release_ms: 5 },
        InputRequest::Parry {
            mode: InputMode::Normal,
            parry_type: ParryType::Mouse,
            key: 70,
            press: InputPress::NoHold,
        },
        InputRequest::Spam {
            mode: InputMode::External2,
            parry_type: ParryType::Mouse,
            key: 70,
            pulses: 1,
            alternate_devices: false,
            press: InputPress::NoHold,
        },
        InputRequest::Spam {
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key: 70,
            pulses: 2,
            alternate_devices: true,
            press: InputPress::NoHold,
        },
    ];
    for request in requests {

        let focus = Arc::new(AtomicBool::new(true));
        let owner = Arc::new(AtomicBool::new(true));
        let queries = Arc::new(AtomicU64::new(0));
        let current_focus = focus.clone();
        let current_owner = owner.clone();
        let queried = queries.clone();
        let valid = input_guard(&request, Some(Arc::new(move || current_focus.load(Ordering::Acquire))), move || {
            Arc::new(move || {

                queried.fetch_add(1, Ordering::Relaxed);
                current_owner.load(Ordering::Acquire)

            })
        })
        .unwrap();
        assert!(valid(), "{request:?}");
        owner.store(false, Ordering::Release);
        assert!(!valid());
        owner.store(true, Ordering::Release);
        focus.store(false, Ordering::Release);
        assert!(!valid());
        assert_eq!(queries.load(Ordering::Relaxed), 2, "revoked focus must fail before querying the pointer");

    }

}

#[test]
fn revoked_focus_guard_releases_owned_controls_without_authentication() {

    let sent = Arc::new(Mutex::new(Vec::new()));
    let observed = sent.clone();
    let mut input = WindowsInput::with_events(
        AuthService::new(AuthControl::default()),
        InputEvents {
            send: Some(Arc::new(move |inputs| {

                for input in inputs {

                    // the input tag selects the initialized union member.
                    let released = unsafe {
                        if input.r#type == INPUT_KEYBOARD {
                            input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP)
                        } else {
                            input.Anonymous.mi.dwFlags.contains(MOUSEEVENTF_LEFTUP)
                        }
                    };
                    observed.lock().unwrap().push(released);

                }
                inputs.len() as u32

            })),
            ..Default::default()
        },
    );
    {

        let mut held = input.releases.held.lock();
        held.keyboard = Some(HeldInput {
            sequence: 1,
            scan: scan_code(0x51).unwrap(),
            release_at: None,
        });
        held.mouse = Some(HeldInput { sequence: 1, scan: 0, release_at: None });

    }
    assert!(matches!(input.send_guarded(InputRequest::MoveMouse { x: 1, y: 2 }, Some(Arc::new(|| false))).unwrap(), InputDispatchReceipt::Cancelled));
    assert!(!input.keyboard_held());
    assert!(input.releases.held.lock().mouse.is_none());
    assert_eq!(*sent.lock().unwrap(), vec![true, true]);

}

#[test]
fn focus_lost_after_a_press_releases_the_key_before_returning() {

    let focused = Arc::new(AtomicBool::new(true));
    let current = focused.clone();
    let edges = Arc::new(Mutex::new(Vec::new()));
    let observed = edges.clone();
    let auth = AuthControl::default();
    auth.enable_dev_bypass();
    let mut input = WindowsInput::with_events(
        AuthService::new(auth),
        InputEvents {
            send: Some(Arc::new(move |inputs| {

                for input in inputs {

                    // this fixture only dispatches keyboard input.
                    assert_eq!(input.r#type, INPUT_KEYBOARD);
                    let released = unsafe { input.Anonymous.ki.dwFlags.contains(KEYEVENTF_KEYUP) };
                    observed.lock().unwrap().push(released);
                    if !released {
                        current.store(false, Ordering::Release);
                    }

                }
                inputs.len() as u32

            })),
            ..Default::default()
        },
    );
    let current = focused.clone();
    let result = input.send_guarded(
        InputRequest::Parry {
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key: 0x46,
            press: InputPress::Hold(Duration::from_secs(60)),
        },
        Some(Arc::new(move || current.load(Ordering::Acquire))),
    );
    assert!(matches!(result.unwrap(), InputDispatchReceipt::Cancelled));
    assert!(!input.keyboard_held());
    assert_eq!(*edges.lock().unwrap(), vec![false, true]);

}

#[test]
fn diagnostics_contention_cannot_delay_input_completion() {

    let events = InputEvents {
        send: Some(Arc::new(|inputs| inputs.len() as u32)),
        ..Default::default()
    };
    let history = events.history.lock();
    let sender = events.clone();
    let (completed, receipt) = mpsc::channel();
    let worker = thread::spawn(move || {
        completed.send(sender.send(&[keyboard_input(0x21, false)], 1)).unwrap();
    });
    let result = receipt.recv_timeout(Duration::from_millis(100));
    drop(history);
    worker.join().unwrap();
    assert_eq!(
        result.unwrap(),
        1,
        "telemetry delayed an already submitted input"
    );
    assert_eq!(events.history_dropped.load(Ordering::Relaxed), 1);
    assert!(events.history.lock().drain().events.is_empty());

}

#[test]
fn shutdown_clears_a_held_keyboard_pulse() {

    let input = WindowsInput::with_events(
        AuthService::new(AuthControl::default()),
        InputEvents {
            send: Some(Arc::new(|inputs| inputs.len() as u32)),
            ..Default::default()
        },
    );
    input.releases.held.lock().keyboard = Some(HeldInput {
        sequence: 0,
        scan: scan_code(0x46).unwrap(),
        release_at: None,
    });
    let pressed = input.releases.clone();
    drop(input);
    assert!(pressed.held.lock().keyboard.is_none());

}

#[test]
fn cancellation_releases_the_actual_ability_key_and_mouse() {

    let sent = Arc::new(Mutex::new(Vec::new()));
    let observed = sent.clone();
    let events = InputEvents {
        send: Some(Arc::new(move |inputs| {

            for input in inputs {

                // the tag determines which union field is initialized.
                let scan = if input.r#type == INPUT_KEYBOARD {
                    unsafe { input.Anonymous.ki.wScan }
                } else {
                    0
                };
                observed.lock().unwrap().push(scan);

            }
            inputs.len() as u32

        })),
        ..Default::default()
    };
    let mut input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
    let ability_scan = scan_code(0x51).unwrap();
    {

        let mut held = input.releases.held.lock();
        held.keyboard = Some(HeldInput { sequence: 0, scan: ability_scan, release_at: None });
        held.mouse = Some(HeldInput { sequence: 0, scan: 0, release_at: None });

    }
    input.release(ParryType::Keyboard, 0x46);
    drop(input);
    assert_eq!(*sent.lock().unwrap(), vec![ability_scan, 0]);

}

#[test]
fn failed_release_retains_ownership_until_a_confirmed_release() {

    let accepted = Arc::new(AtomicBool::new(false));
    let observed = accepted.clone();
    let events = InputEvents {
        send: Some(Arc::new(move |inputs| {
            if observed.load(Ordering::Acquire) {
                inputs.len() as u32
            } else {
                0
            }
        })),
        ..Default::default()
    };
    let mut input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
    input.releases.held.lock().keyboard = Some(HeldInput {
        sequence: 0,
        scan: scan_code(0x51).unwrap(),
        release_at: None,
    });
    input.release(ParryType::Keyboard, 0x46);
    assert!(input.keyboard_held());
    assert!(input.take_error().unwrap().contains("input remains held"));
    accepted.store(true, Ordering::Release);
    input.release(ParryType::Keyboard, 0x46);
    assert!(!input.keyboard_held());
    assert!(input.take_error().is_none());

}

#[test]
fn a_long_mouse_hold_does_not_queue_keyboard_release_behind_it() {

    let (sender, receiver) = mpsc::channel();
    let events = InputEvents {
        send: Some(Arc::new(move |inputs| {

            for input in inputs {
                if input.r#type == INPUT_KEYBOARD {
                    let _ = sender.send(());
                }
            }
            inputs.len() as u32

        })),
        ..Default::default()
    };
    let input = WindowsInput::with_events(AuthService::new(AuthControl::default()), events);
    {

        let mut held = input.releases.held.lock();
        held.mouse = Some(HeldInput {
            sequence: 0,
            scan: 0,
            release_at: Some(Instant::now() + Duration::from_secs(5)),
        });
        held.keyboard = Some(HeldInput {
            sequence: 0,
            scan: scan_code(0x46).unwrap(),
            release_at: Some(Instant::now()),
        });

    }
    input.wake_releases().unwrap();
    receiver.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(!input.keyboard_held());
    assert!(input.releases.held.lock().mouse.is_some());

}
