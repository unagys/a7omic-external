use super::*;

#[test]
fn jump_flag_uses_a_warm_baseline_and_expires_after_recovery() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    for (index, ping) in [40.0, 42.0, 39.0].into_iter().enumerate() {
        assert_eq!(
            latency.observe_ping(now + Duration::from_millis(index as u64 * 200), Some(ping)),
            None
        );
    }
    let jump = now + Duration::from_millis(450);
    assert_eq!(latency.observe_ping(jump, Some(100.0)), Some(60.0));
    assert_eq!(
        latency.observe_ping(jump + Duration::from_millis(20), Some(44.0)),
        Some(60.0)
    );
    assert_eq!(
        latency.observe_ping(jump + Duration::from_millis(2_001), Some(42.0)),
        None
    );
    assert_eq!(
        latency.observe_ping(jump + Duration::from_secs(6), Some(180.0)),
        None
    );

}
