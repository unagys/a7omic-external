use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn emits_target_edges_and_every_valid_ball_update() {
    let heartbeat = BallHeartbeat::default();
    let target_detector = TargetDetector;
    let motion_detector = MotionDetector;
    let connection = BallConnection::default();
    let changed = Arc::new(AtomicUsize::new(0));
    let triggered = Arc::new(AtomicUsize::new(0));
    let lost = Arc::new(AtomicUsize::new(0));
    let updates = Arc::new(AtomicUsize::new(0));
    let _changed = connection.on_target_changed.connect({
        let changed = Arc::clone(&changed);
        move |_| {
            changed.fetch_add(1, Ordering::Relaxed);
        }
    });
    let _triggered = connection.on_target_trigger.connect({
        let triggered = Arc::clone(&triggered);
        move |_| {
            triggered.fetch_add(1, Ordering::Relaxed);
        }
    });
    let _lost = connection.on_target_lost.connect({
        let lost = Arc::clone(&lost);
        move |_| {
            lost.fetch_add(1, Ordering::Relaxed);
        }
    });
    let _updates = connection.on_ball_update.connect({
        let updates = Arc::clone(&updates);
        move |_| {
            updates.fetch_add(1, Ordering::Relaxed);
        }
    });

    observe(
        &heartbeat,
        &target_detector,
        &motion_detector,
        &connection,
        &telemetry(
            Some("local"),
            true,
            Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            },
        ),
    );
    observe(
        &heartbeat,
        &target_detector,
        &motion_detector,
        &connection,
        &telemetry(
            None,
            false,
            Vec3 {
                x: -20.0,
                y: 0.0,
                z: 0.0,
            },
        ),
    );

    assert_eq!(changed.load(Ordering::Relaxed), 1);
    assert_eq!(triggered.load(Ordering::Relaxed), 1);
    assert_eq!(lost.load(Ordering::Relaxed), 1);
    assert_eq!(updates.load(Ordering::Relaxed), 2);
}
