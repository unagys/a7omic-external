use crate::shared::shared_math::Vec3;

#[derive(Clone, Copy, Debug)]
pub(super) struct ReaderRequest {
    pub(super) data_model: usize,
    pub(super) workspace: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ReaderSignals {
    pub(super) cooldown: bool,
    pub(super) nearest_alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct AlivePlayerObservation {
    pub(super) character: usize,
    pub(super) root_primitive: usize,
    pub(super) position: Vec3,
    pub(super) velocity: Vec3,
    pub(super) distance_to_local: f32,
}

#[derive(Debug)]
pub(super) struct BallSnapshot {
    pub(super) ball: usize,
    pub(super) source: BallSource,
    pub(super) real_ball: bool,
    pub(super) pulsed: Option<bool>,
    pub(super) target: String,
    pub(super) ball_position: Vec3,
    pub(super) ball_velocity: Vec3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BallSource {
    Normal,
    Training,
}

impl BallSource {
    pub(super) fn container_name(self) -> &'static str {
        match self {
            Self::Normal => "Balls",
            Self::Training => "TrainingBalls",
        }
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Training => "training",
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct BallGeneration {
    pub(super) balls: Vec<BallSnapshot>,
    pub(super) local_player: String,
    pub(super) player_position: Vec3,
    pub(super) nearest_alive: Option<AlivePlayerObservation>,
    pub(super) ping_ms: f32,
    pub(super) cooldown_active: Option<bool>,
}
