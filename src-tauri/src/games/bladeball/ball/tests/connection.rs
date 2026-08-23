use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn dropping_connection_unsubscribes_immediately() {
    let heartbeat = BallHeartbeat::default();
    let target_detector = TargetDetector;
    let motion_detector = MotionDetector;
    let connection = BallConnection::default();
    let updates = Arc::new(AtomicUsize::new(0));
    let subscription = connection.on_ball_update.connect({
        let updates = Arc::clone(&updates);
        move |_| {
            updates.fetch_add(1, Ordering::Relaxed);
        }
    });
    drop(subscription);

    observe(
        &heartbeat,
        &target_detector,
        &motion_detector,
        &connection,
        &telemetry(
            None,
            false,
            Vec3 {
                x: 10.0,
                y: 0.0,
                z: 0.0,
            },
        ),
    );

    assert_eq!(updates.load(Ordering::Relaxed), 0);
}
