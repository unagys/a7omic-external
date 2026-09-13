use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn velocity_epsilon_drops_noise_without_time_debounce() {
    let heartbeat = BallHeartbeat::default();
    let target_detector = TargetDetector;
    let motion_detector = MotionDetector;
    let connection = BallConnection::default();
    let changes = Arc::new(AtomicUsize::new(0));
    let _subscription = connection.on_velocity_changed.connect({
        let changes = Arc::clone(&changes);
        move |_| {
            changes.fetch_add(1, Ordering::Relaxed);
        }
    });

    for velocity in [10.0, 10.001, 10.1] {
        observe(
            &heartbeat,
            &target_detector,
            &motion_detector,
            &connection,
            &telemetry(
                None,
                false,
                Vec3 {
                    x: velocity,
                    y: 0.0,
                    z: 0.0,
                },
            ),
        );
    }

    assert_eq!(changes.load(Ordering::Relaxed), 2);
}
