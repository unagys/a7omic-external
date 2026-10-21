use super::*;

#[test]
fn sixty_fps_keeps_headroom_above_the_default_floor() {

    let now = Instant::now();
    let mut previous = 0.0;
    for fps in [240.0, 144.0, 120.0, 90.0, 60.0, 30.0] {

        let mut latency = LatencyTracker::default();
        let lead = latency.required_lead(now, Some(15.0), Some(fps), 0.0, false);
        assert!(
            lead >= previous,
            "fps={fps}, lead={lead}, previous={previous}"
        );
        if fps >= 120.0 {
            assert!((lead - 0.070).abs() < 0.000_1);
        }
        if fps == 60.0 {
            assert!(lead > 0.086 && lead < 0.087);
        }
        previous = lead;

    }

}

#[test]
fn fps_drop_updates_the_deadline_before_the_next_history_sample() {

    let start = Instant::now();
    let mut latency = LatencyTracker::default();
    for index in 0..64 {
        latency.required_lead(start + Duration::from_millis(index * 16), Some(15.0), Some(240.0), 0.0, false);
    }
    let now = start + Duration::from_millis(1_009);
    let count = latency.frame.count;
    let fast = latency.required_lead(now, Some(15.0), Some(240.0), 0.0, false);
    let slow = latency.required_lead(now, Some(15.0), Some(60.0), 0.0, false);
    assert_eq!(latency.frame.count, count);
    assert_eq!(
        latency.last_frame_sample,
        Some(start + Duration::from_millis(1_008))
    );
    assert!(slow > fast + 0.016, "fast={fast}, slow={slow}");

}

#[test]
fn invalid_or_missing_fps_cannot_reuse_only_the_fast_history() {

    let now = Instant::now();
    for fps in [None, Some(f32::NAN), Some(f32::INFINITY), Some(0.0), Some(-60.0)] {

        let mut latency = LatencyTracker::default();
        for _ in 0..64 {
            latency.frame.push(1_000.0 / 240.0);
        }
        let lead = latency.required_lead(now, Some(15.0), fps, 0.0, false);
        assert!(lead > 0.086 && lead < 0.087, "fps={fps:?}, lead={lead}");

    }

}

#[test]
fn frame_reserve_respects_normal_and_lag_acceptance_limits() {

    let now = Instant::now();
    let tuning = AutoParryTuningSettings::default();
    for lag in [false, true] {

        let limit = if lag {
            tuning.lag_maximum_lead_ms
        } else {
            tuning.maximum_lead_ms
        };
        for fps in [60.0, 30.0, 10.0, 2.0] {

            let mut latency = LatencyTracker::default();
            let lead = latency.required_lead(now, Some(1_000.0), Some(fps), 180.0, lag);
            assert!(lead.is_finite() && lead * 1_000.0 <= limit + 0.001);
            assert!(latency.last_floor_ms.unwrap() <= limit);

        }

    }

}

#[test]
fn low_fps_input_headroom_does_not_expand_the_physical_turn_guard() {

    let now = Instant::now();
    let tuning = AutoParryTuningSettings::default();
    let mut latency = LatencyTracker::default();
    let input = latency.required_lead(now, Some(15.0), Some(60.0), 0.0, false);
    let guard = latency.turn_guard_lead_with_tuning(now, Some(15.0), Some(60.0), &tuning);
    assert!(input > guard + 0.016);
    assert!((guard - 0.070).abs() < 0.000_1);

}

#[test]
fn recovered_fps_releases_the_low_frame_reserve_after_history_recovers() {

    let start = Instant::now();
    let mut latency = LatencyTracker::default();
    let slow = latency.required_lead(start, Some(15.0), Some(60.0), 0.0, false);
    let mut fast = slow;
    for index in 1..=64 {
        fast = latency.required_lead(start + Duration::from_millis(index * 16), Some(15.0), Some(240.0), 0.0, false);
    }
    assert!(slow > fast + 0.016);
    assert!((fast - 0.070).abs() < 0.000_1);

}
