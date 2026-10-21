#![allow(non_upper_case_globals)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::shared::math::{Mat3, Vec3};

const history_capacity: usize = 32;
const history_window: Duration = Duration::from_millis(320);
const min_segment: Duration = Duration::from_millis(3);
const max_segment: Duration = Duration::from_millis(80);
const min_movement: f32 = 0.01;
const min_speed: f32 = 5.0;
pub(crate) const extreme_speed: f32 = 420.0;
const curve_step: f32 = 0.004;
const curve_horizon: f32 = 0.250;
const linear_horizon: f32 = 1.0;
const acceleration_min_window: Duration = Duration::from_millis(24);
const acceleration_max_window: Duration = Duration::from_millis(80);
const acceleration_forecast: f32 = 0.048;
const raw_alignment: f32 = 0.906_307_8;
const paced_min_window: Duration = Duration::from_millis(40);
const paced_max_window: Duration = Duration::from_millis(128);
const recent_speed_ratio: f32 = 1.75;
const recent_speed_margin: f32 = 25.0;

mod collision;
mod estimate;
mod motion;
mod motion_helpers;
#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/physics/tests.rs"]
mod tests;
mod trajectory;

pub use collision::{CollisionGeometry, bounded_recent_velocity, predict, valid_rotation};
use estimate::*;
use motion::Segment;
#[cfg(test)]
pub(crate) use motion::SegmentEvidence;
pub use motion::{MotionEstimate, MotionTracker};
use motion_helpers::{latest_ball_velocity, paced_velocity, replication_interval};
pub(crate) use trajectory::acceleration_adjusted_toi;
use trajectory::*;
