use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::shared::math::{Mat3, Vec3};

const __HISTORY_CAPACITY: usize = 32;
const __HISTORY_WINDOW: Duration = Duration::from_millis(320);
const __MIN_SEGMENT: Duration = Duration::from_millis(3);
const __MAX_SEGMENT: Duration = Duration::from_millis(80);
const __MIN_MOVEMENT: f32 = 0.01;
const __MIN_SPEED: f32 = 5.0;
pub(crate) const __EXTREME_SPEED: f32 = 420.0;
const __CURVE_STEP: f32 = 0.004;
const __CURVE_HORIZON: f32 = 0.250;
const __LINEAR_HORIZON: f32 = 1.0;
const __ACCELERATION_MIN_WINDOW: Duration = Duration::from_millis(24);
const __ACCELERATION_MAX_WINDOW: Duration = Duration::from_millis(80);
const __ACCELERATION_FORECAST: f32 = 0.048;
const __RAW_ALIGNMENT: f32 = 0.906_307_8;
const __PACED_MIN_WINDOW: Duration = Duration::from_millis(40);
const __PACED_MAX_WINDOW: Duration = Duration::from_millis(128);
const __RECENT_SPEED_RATIO: f32 = 1.75;
const __RECENT_SPEED_MARGIN: f32 = 25.0;

mod collision;
mod estimate;
mod motion;
mod motion_helpers;
#[cfg(test)]
mod tests;
mod trajectory;

pub use collision::{CollisionGeometry, bounded_recent_velocity, predict, valid_rotation};
use estimate::*;
use motion::Segment;
#[cfg(test)]
pub(crate) use motion::SegmentEvidence;
pub use motion::{MotionEstimate, MotionTracker};
use motion_helpers::{latest_ball_velocity, paced_velocity, replication_interval};
use trajectory::*;
