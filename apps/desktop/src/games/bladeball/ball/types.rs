use serde::Serialize;

use crate::shared::math::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TrajectoryKind {
    #[default]
    Unknown,
    Neutral,
    InboundLinear,
    InboundCurved,
    Outbound,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BallSnapshot {
    pub sequence: u64,
    pub ball_id: String,
    pub ball_name: Option<String>,

    pub target: Option<String>,
    pub local_target: bool,

    pub position: Option<Vec3>,
    pub velocity: Option<Vec3>,
    pub direction: Option<Vec3>,
    pub speed: Option<f32>,

    pub trajectory: TrajectoryKind,
    pub pass_phase: String,
    pub approach_dot: Option<f32>,
    pub curve_score: Option<f32>,
    pub time_to_impact_ms: Option<f32>,

    pub updated_at_ms: u64,
}

pub(crate) struct BallUpdate {
    pub previous: Option<BallSnapshot>,
    pub current: Option<BallSnapshot>,
    pub observed_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct TargetChangedEvent {
    pub ball_id: String,
    pub previous: Option<String>,
    pub current: String,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct TargetTriggerEvent {
    pub ball_id: String,
    pub target: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct TargetLostEvent {
    pub ball_id: String,
    pub previous: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct VelocityChangedEvent {
    pub ball_id: String,
    pub previous: Option<Vec3>,
    pub current: Option<Vec3>,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct DirectionChangedEvent {
    pub ball_id: String,
    pub previous: Option<Vec3>,
    pub current: Option<Vec3>,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct TrajectoryChangedEvent {
    pub ball_id: String,
    pub previous: TrajectoryKind,
    pub current: TrajectoryKind,
    pub previous_phase: String,
    pub current_phase: String,
    pub updated_at_ms: u64,
}
