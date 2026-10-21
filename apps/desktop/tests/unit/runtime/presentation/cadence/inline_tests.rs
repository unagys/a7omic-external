use std::time::Duration;

use super::*;

#[test]
fn cadence_tracks_a_479_hz_display_without_a_16_ms_plateau() {

    let cadence = RuntimeCadence::for_refresh_hz(479.0);

    assert!(cadence.render_interval() <= Duration::from_micros(2_100));
    assert_eq!(
        cadence.control_interval(false, true, false, None),
        cadence.render_interval()
    );

}

#[test]
fn cadence_uses_the_highest_active_display_refresh() {

    let refresh_hz = highest_refresh_hz([60.0, 144.0, 479.0, 240.0]);

    assert_eq!(refresh_hz, 479.0);
    assert_eq!(
        RuntimeCadence::for_refresh_hz(refresh_hz).render_interval(),
        Duration::from_nanos(2_087_683)
    );

}

#[test]
fn invalid_display_modes_do_not_override_a_real_refresh_rate() {

    assert_eq!(highest_refresh_hz([0.0, 1.0, f32::NAN, 240.0]), 240.0);

}

#[test]
fn bladeball_deadlines_only_use_the_urgent_interval_when_needed() {

    let cadence = RuntimeCadence::for_refresh_hz(479.0);

    assert_eq!(
        cadence.control_interval(true, false, false, Some(200.0)),
        Duration::from_millis(4)
    );
    assert_eq!(
        cadence.control_interval(true, false, false, Some(80.0)),
        Duration::from_millis(2)
    );
    assert_eq!(
        cadence.control_interval(true, false, false, Some(20.0)),
        Duration::from_micros(500)
    );

}

#[test]
fn invalid_refresh_rates_use_a_safe_240_hz_fallback() {

    let cadence = RuntimeCadence::for_refresh_hz(0.0);

    assert_eq!(cadence.refresh_hz(), 240.0);
    assert_eq!(cadence.render_interval(), Duration::from_nanos(4_166_667));

}

#[test]
fn cached_cadence_reads_do_not_repeat_display_discovery() {

    let baseline_started = Instant::now();
    let baseline_before = display_discovery_calls.with(std::cell::Cell::get);
    for _ in 0..16 {
        system_highest_refresh_hz();
    }
    let baseline_calls = display_discovery_calls.with(std::cell::Cell::get) - baseline_before;
    let baseline_elapsed = baseline_started.elapsed();
    assert_eq!(baseline_calls, 16);

    let _ = RuntimeCadence::for_system();
    let cached_before = display_discovery_calls.with(std::cell::Cell::get);
    let cached_started = Instant::now();
    for _ in 0..16 {

        assert!(RuntimeCadence::for_system().refresh_hz() >= 30.0);
        assert!(!crate::runtime::display_frame_interval().is_zero());

    }
    let cached_elapsed = cached_started.elapsed();
    let cached_calls = display_discovery_calls.with(std::cell::Cell::get) - cached_before;
    eprintln!(
        "display cadence reads: baseline_calls={baseline_calls} baseline_elapsed={baseline_elapsed:?} cached_calls={cached_calls} cached_elapsed={cached_elapsed:?}"
    );
    assert_eq!(cached_calls, 0);

}

#[test]
fn cancelled_runtime_does_not_leave_a_cadence_polling_worker_running() {

    let state = SharedState::default();
    state.cancel();
    let worker = start_cadence_updates(state);
    assert!(worker.join().is_ok());

}
