use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionSample {
    pub(crate) at: Instant,
    pub(crate) ball_position: Vec3,
    pub(crate) player_position: Vec3,
    pub(crate) reported_ball_velocity: Vec3,
    pub(crate) ball_update: bool,
}

impl MotionSample {
    pub(crate) fn relative(self) -> Vec3 {

        sub(self.ball_position, self.player_position)

    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Segment {
    pub(crate) at: Option<Instant>,
    pub(crate) dt: f32,
    pub(crate) relative_velocity: Vec3,
    pub(crate) ball_velocity: Vec3,
    pub(crate) player_velocity: Vec3,
    pub(crate) closing: f32,
    pub(crate) distance_delta: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SegmentEvidence {
    pub velocity: Vec3,
    pub speed: f32,
    pub closing: f32,
    pub distance_delta: f32,
    pub dt: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct MotionEstimate {
    pub relative: Vec3,
    pub previous_relative: Option<Vec3>,
    pub paced_velocity: Vec3,
    pub latest_velocity: Vec3,
    pub fast_velocity: Vec3,
    pub raw_velocity: Option<Vec3>,
    pub player_velocity: Vec3,
    pub observed_ball_velocity: Vec3,
    pub derived_speed: f32,
    pub relative_speed: f32,
    pub closing_speed: f32,
    pub closing_high: f32,
    pub sigma_velocity: f32,
    pub observation_age_ms: f32,
    pub replication_interval_ms: f32,
    pub confidence: f32,
    pub distinct_segments: usize,
    pub span_ms: f32,
    pub reported_trusted: bool,
    pub latest: SegmentEvidence,
    pub lateral_acceleration: Vec3,
    pub closing_acceleration_high: f32,
}

impl MotionEstimate {
    pub fn incoming(self) -> bool {

        (self.distinct_segments >= 2 || (self.distinct_segments >= 1 && self.relative_speed >= extreme_speed))
            && self.closing_high > min_speed

    }
}

pub struct MotionTracker {
    samples: VecDeque<MotionSample>,
    ball_address: Option<usize>,
    raw_trust_run: u8,
    reported_trusted: bool,
}

impl Default for MotionTracker {
    fn default() -> Self {

        Self {
            samples: VecDeque::with_capacity(history_capacity),
            ball_address: None,
            raw_trust_run: 0,
            reported_trusted: false,
        }

    }
}

mod tracker;
