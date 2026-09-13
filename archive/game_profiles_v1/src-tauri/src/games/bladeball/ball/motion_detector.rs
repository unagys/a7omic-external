use crate::shared::math::Vec3;

use super::{
    BallConnection, BallUpdate, DirectionChangedEvent, TrajectoryChangedEvent, VelocityChangedEvent,
};

const __VELOCITY_EPSILON_SQUARED: f32 = 0.000_1;
const __DIRECTION_DOT_THRESHOLD: f32 = 0.999_999;

pub(crate) struct MotionDetector;

impl MotionDetector {
    pub(crate) fn detect(&self, update: &BallUpdate, connection: &BallConnection) {
        let Some(current) = update.current.as_ref() else {
            return;
        };
        let previous = update
            .previous
            .as_ref()
            .filter(|previous| previous.ball_id == current.ball_id);
        let velocity_changed = previous
            .is_none_or(|previous| vector_changed(previous.velocity, current.velocity))
            .then(|| VelocityChangedEvent {
                ball_id: current.ball_id.clone(),
                previous: previous.and_then(|previous| previous.velocity),
                current: current.velocity,
                updated_at_ms: current.updated_at_ms,
            });
        let direction_changed = previous
            .is_none_or(|previous| direction_changed(previous.direction, current.direction))
            .then(|| DirectionChangedEvent {
                ball_id: current.ball_id.clone(),
                previous: previous.and_then(|previous| previous.direction),
                current: current.direction,
                updated_at_ms: current.updated_at_ms,
            });
        let trajectory_changed = previous
            .filter(|previous| {
                previous.trajectory != current.trajectory
                    || previous.pass_phase != current.pass_phase
            })
            .map(|previous| TrajectoryChangedEvent {
                ball_id: current.ball_id.clone(),
                previous: previous.trajectory,
                current: current.trajectory,
                previous_phase: previous.pass_phase.clone(),
                current_phase: current.pass_phase.clone(),
                updated_at_ms: current.updated_at_ms,
            });

        if let Some(event) = velocity_changed {
            connection.emit_velocity_changed(&event);
        }
        if let Some(event) = direction_changed {
            connection.emit_direction_changed(&event);
        }
        if let Some(event) = trajectory_changed {
            connection.emit_trajectory_changed(&event);
        }
        connection.emit_ball_update(current);
    }
}

fn vector_changed(previous: Option<Vec3>, current: Option<Vec3>) -> bool {
    match (previous, current) {
        (Some(previous), Some(current)) => {
            length_squared(subtract(previous, current)) > __VELOCITY_EPSILON_SQUARED
        }
        (None, None) => false,
        _ => true,
    }
}

fn direction_changed(previous: Option<Vec3>, current: Option<Vec3>) -> bool {
    match (previous, current) {
        (Some(previous), Some(current)) => dot(previous, current) < __DIRECTION_DOT_THRESHOLD,
        (None, None) => false,
        _ => true,
    }
}

fn subtract(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn dot(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn length_squared(value: Vec3) -> f32 {
    dot(value, value)
}
