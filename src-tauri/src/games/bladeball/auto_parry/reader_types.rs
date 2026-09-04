use serde::Serialize;

use crate::shared::shared_math::Vec3;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BallSource {
    #[default]
    Balls,
    TrainingBalls,
}

impl BallSource {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Balls => "Balls",
            Self::TrainingBalls => "TrainingBalls",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ReaderRequest {
    pub(super) data_model: usize,
    pub(super) workspace: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ReaderSignals {
    pub(super) cooldown: bool,
    pub(super) auto_spam: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct BallSnapshot {
    pub(super) ball: usize,
    pub(super) source: BallSource,
    pub(super) container: usize,
    pub(super) real_ball: bool,
    pub(super) target: String,
    pub(super) ball_position: Vec3,
    pub(super) ball_velocity: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NearestPlayer {
    pub(super) character: usize,
    pub(super) root: usize,
    pub(super) position: Vec3,
    pub(super) pulsed: bool,
}

#[derive(Debug, Default)]
pub(super) struct BallGeneration {
    pub(super) balls: Vec<BallSnapshot>,
    pub(super) normal_children: Option<Vec<usize>>,
    pub(super) normal_local_balls: Vec<usize>,
    pub(super) spam_ball: Option<BallSnapshot>,
    pub(super) trigger_ball: Option<BallSnapshot>,
    pub(super) nearest: Option<NearestPlayer>,
    pub(super) nearest_error: Option<String>,
    pub(super) local_player: String,
    pub(super) local_character: usize,
    pub(super) player_position: Vec3,
    pub(super) ping_ms: f32,
    pub(super) singularity_active: Option<bool>,
    pub(super) cooldown_active: Option<bool>,
}
