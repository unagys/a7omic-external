use super::*;

#[test]
fn device_edges_count_completed_clicks_without_counting_releases_twice() {

    let mut device = DeviceCounter::default();
    let start = Instant::now();
    for index in 0..100 {

        let now = start + Duration::from_millis(index * 10);
        device.edge(21, false, now);
        device.edge(21, true, now);

    }
    assert_eq!(device.stats.presses, 100);
    assert_eq!(device.stats.releases, 100);
    assert_eq!(device.stats.completed_clicks, 100);
    assert_eq!(device.stats.cps_last_second, 100);
    assert_eq!(device.stats.last_interval_ms, Some(10));
    device.edge(21, false, start + Duration::from_secs(1));
    device.edge(21, false, start + Duration::from_secs(1));
    assert_eq!(device.stats.repeated_downs, 1);
    assert_eq!(device.stats.cps_last_second, 100);
    device.prune(start + Duration::from_secs(3));
    assert_eq!(device.stats.cps_last_second, 0);

}

#[test]
fn history_counts_only_accepted_edges_and_separates_mouse_and_keyboard() {

    let now = Instant::now();
    let keyboard = [false, true].map(|up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: 0x21,
                dwFlags: if up {
                    KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_SCANCODE
                },
                ..Default::default()
            },
        },
    });
    let mouse = [false, true].map(|up| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if up { MOUSEEVENTF_LEFTUP } else { MOUSEEVENTF_LEFTDOWN },
                ..Default::default()
            },
        },
    });
    let mut history = InputHistory::default();
    history.record(&keyboard, 1, 1, now, now, 1000);
    history.record(&mouse, 2, 2, now, now, 1000);
    let first = history.drain();
    assert_eq!(first.keyboard.presses, 1);
    assert_eq!(first.keyboard.completed_clicks, 0);
    assert_eq!(first.mouse.completed_clicks, 1);
    history.record(&keyboard[1..], 1, 1, now, now, 1000);
    let second = history.drain();
    assert_eq!(second.keyboard.completed_clicks, 1);
    assert_eq!(second.keyboard.releases, 1);
    assert_eq!(second.mouse.presses, 1);

}

#[test]
fn input_history_keeps_releases_and_reports_overflow() {

    let mut history = InputHistory::default();
    let release = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: 0x21,
                dwFlags: KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP,
                ..Default::default()
            },
        },
    };
    for owner in 0..258 {

        let started = Instant::now();
        history.record(&[release], 1, owner, started, started + Duration::from_micros(1200), 7);

    }
    let drained = history.drain();
    assert_eq!(drained.events.len(), 256);
    assert_eq!(drained.dropped, 2);
    assert_eq!(drained.events[0].elapsed_us, 1200);
    assert_eq!(drained.events[0].completed_at_ms, 8);
    assert_eq!(drained.events[0].owner_sequence, 2);
    assert_eq!(drained.events[255].actions[0].scan, Some(0x21));
    assert_ne!(drained.events[255].actions[0].flags & KEYEVENTF_KEYUP.0, 0);
    assert!(history.drain().events.is_empty());

}
