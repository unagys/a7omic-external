use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::shared::math::Vec3;

use super::*;

#[path = "connection.rs"]
mod connection;
#[path = "motion.rs"]
mod motion;
#[path = "target.rs"]
mod target;

fn telemetry(target: Option<&str>, local_target: bool, velocity: Vec3) -> BallTelemetryDto {

    let speed = (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
    BallTelemetryDto {
        ball_id: Some("ball-1".to_string()),
        target: target.map(str::to_string),
        real_ball: true,
        local_target,
        local_alive: true,
        snapshot_consistent: true,
        velocity: Some(velocity),
        speed: Some(speed),
        stable_speed: Some(speed),
        closing_speed: Some(velocity.x),
        pass_phase: "tracking".to_string(),
        updated_at_ms: 1,
        ..Default::default()
    }

}

fn observe(
    heartbeat: &BallHeartbeat,
    target_detector: &TargetDetector,
    motion_detector: &MotionDetector,
    connection: &BallConnection,
    telemetry: &BallTelemetryDto,
) {

    let update = heartbeat.update(telemetry);
    target_detector.detect(&update, connection);
    motion_detector.detect(&update, connection);

}
