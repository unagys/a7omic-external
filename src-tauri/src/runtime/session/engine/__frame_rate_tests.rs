use super::*;
use std::time::{Duration, Instant};

#[test]
fn frame_samples_survive_repeated_reads_of_the_same_source() {
    let start = Instant::now();
    let mut tracker = FrameRateTracker::default();
    for sample in 0..20 {
        let result = tracker.update(
            0x100,
            1000 + sample * 36,
            start + Duration::from_millis(sample as u64 * 100),
        );
        if sample >= 4 {
            assert!((result.unwrap() - 360.0).abs() < 0.01);
        }
    }
}

#[test]
fn replacing_the_render_source_discards_its_previous_frame_window() {
    let start = Instant::now();
    let mut tracker = FrameRateTracker::default();
    assert_eq!(tracker.update(0x100, 1000, start), None);
    assert_eq!(
        tracker.update(0x100, 1144, start + Duration::from_millis(400)),
        Some(360.0)
    );
    assert_eq!(
        tracker.update(0x200, 1180, start + Duration::from_millis(500)),
        None
    );
    assert_eq!(
        tracker.update(0x200, 1228, start + Duration::from_millis(900)),
        Some(120.0)
    );
}
