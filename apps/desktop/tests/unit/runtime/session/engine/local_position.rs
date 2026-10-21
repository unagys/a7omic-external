use super::*;
use std::time::{Duration, Instant};

fn sample_time(id: u64, at: Instant, unix_ms: u64) -> SampleTime {

    SampleTime { id, at, unix_ms }

}

#[test]
fn missing_sample_blocks_input_without_erasing_the_last_position() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    let position = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
    local.sample(Some(position), sample_time(1, at, 100));
    assert!(local.is_fresh(at, Duration::from_millis(20)));

    local.sample(None, sample_time(2, at + Duration::from_millis(1), 101));

    assert!(!local.is_fresh(at + Duration::from_millis(1), Duration::from_millis(20)));
    assert_eq!(local.position, position);
    assert_eq!(local.sample_time.unwrap().id, 2);
    assert_eq!(local.sampled_at(), None);

}

#[test]
fn older_success_cannot_revive_a_newer_failed_sample() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    local.sample(None, sample_time(2, at, 100));
    local.sample(Some(Vec3::default()), sample_time(1, at, 100));

    assert!(!local.is_fresh(at, Duration::from_millis(20)));
    assert_eq!(local.sample_time.unwrap().id, 2);

}

#[test]
fn older_failure_cannot_invalidate_a_newer_successful_sample() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    local.sample(Some(Vec3::default()), sample_time(2, at, 100));
    local.sample(None, sample_time(1, at, 100));

    assert!(local.is_fresh(at, Duration::from_millis(20)));
    assert_eq!(local.sample_time.unwrap().id, 2);

}

#[test]
fn current_success_recovers_availability_after_read_failure() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    local.sample(None, sample_time(1, at, 100));
    local.sample(Some(Vec3::default()), sample_time(2, at, 100));

    assert!(local.is_fresh(at, Duration::from_millis(20)));

}

#[test]
fn default_and_expired_samples_cannot_authorize_input() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    assert!(!local.is_fresh(at, Duration::ZERO));
    local.sample(Some(Vec3::default()), sample_time(1, at, 100));

    assert!(local.is_fresh(at + Duration::from_millis(20), Duration::from_millis(20)));
    assert!(!local.is_fresh(at + Duration::from_millis(21), Duration::from_millis(20)));

}

#[test]
fn a_wall_clock_rollback_cannot_rejuvenate_or_reorder_samples() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    let newer = at + Duration::from_millis(30);
    let position = Vec3 { x: 5.0, y: 0.0, z: 0.0 };
    local.sample(Some(Vec3::default()), sample_time(1, at, 100));

    assert!(!local.is_fresh(newer, Duration::from_millis(20)));

    local.sample(Some(position), sample_time(2, newer, 50));
    local.sample(Some(Vec3::default()), sample_time(1, at, 100));

    assert!(local.is_fresh(newer, Duration::from_millis(20)));
    assert_eq!(local.position, position);
    assert_eq!(local.sample_time.unwrap().unix_ms, 50);
    assert!(!local.is_fresh(newer + Duration::from_millis(21), Duration::from_millis(20)));

}

#[test]
fn nonfinite_coordinates_invalidate_the_current_sample() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    local.sample(Some(Vec3::default()), sample_time(1, at, 100));
    local.sample(Some(Vec3 { x: f32::NAN, y: 0.0, z: 0.0 }), sample_time(2, at, 101));

    assert!(!local.is_fresh(at, Duration::from_millis(20)));
    assert_eq!(local.position, Vec3::default());

}

#[test]
fn replayed_capture_cannot_change_availability() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    let sample = sample_time(1, at, 100);
    local.sample(None, sample);
    local.sample(Some(Vec3::default()), sample);

    assert!(!local.is_fresh(at, Duration::from_millis(20)));
    assert_eq!(local.sampled_at(), None);

}

#[test]
fn future_monotonic_sample_cannot_authorize_input() {

    let mut local = LocalPosition::default();
    let at = Instant::now();
    local.sample(Some(Vec3::default()), sample_time(1, at + Duration::from_millis(1), 100));

    assert!(!local.is_fresh(at, Duration::from_millis(20)));

}
