use super::*;
use super::super::RuntimeCadence;

#[test]
#[ignore = "requires an active physical Windows display"]
fn display_clock_waits_for_physical_frames_without_busy_polling() {

    let mut clock = DisplayClock::new();
    clock.wait().unwrap();
    let started = Instant::now();
    let frames = 120;
    for _ in 0..frames {
        clock.wait().unwrap();
    }
    let measured_hz = frames as f32 / started.elapsed().as_secs_f32();
    let expected_hz = RuntimeCadence::for_system().refresh_hz();
    eprintln!("physical display clock: measured_hz={measured_hz:.3} expected_hz={expected_hz}");
    assert!((measured_hz - expected_hz).abs() <= expected_hz * 0.05, "clock={measured_hz} display={expected_hz}");

}

#[test]
fn stalled_display_clock_returns_an_error_until_a_fresh_tick_arrives() {

    let shared = Arc::new((Mutex::new(DisplayClockState::default()), Condvar::new(), Condvar::new()));
    let mut clock = DisplayClock {
        shared: shared.clone(),
        discovery: None,
        thread: None,
        last_tick: 0,
    };
    let started = Instant::now();

    assert_eq!(clock.wait().unwrap_err(), "display clock stopped signaling frames");
    assert!(started.elapsed() >= display_clock_timeout);
    assert!(shared.0.lock().clock_error.is_some());
    assert!(clock.wait().is_err());

    {

        let mut state = shared.0.lock();
        state.tick = 1;
        state.clock_error = None;

    }
    assert!(clock.wait().is_ok());
    assert_eq!(clock.last_tick, 1);

}
