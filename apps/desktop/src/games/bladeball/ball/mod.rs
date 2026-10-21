pub(crate) mod connection;
mod heartbeat;
mod motion_detector;
pub(crate) mod service;
mod target_detector;
mod types;

pub(crate) use connection::{BallConnection, SignalConnection};
pub(crate) use heartbeat::BallHeartbeat;
pub(crate) use motion_detector::MotionDetector;
pub(crate) use target_detector::TargetDetector;
pub(crate) use types::{
    BallSnapshot, BallUpdate, DirectionChangedEvent, TargetChangedEvent, TargetLostEvent, TargetTriggerEvent,
    TrajectoryChangedEvent, TrajectoryKind, VelocityChangedEvent,
};

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/ball/tests/mod.rs"]
mod tests;
