use std::collections::VecDeque;
use std::time::Instant;

use crate::shared::math::Vec3;

const __HISTORY_SIZE: usize = 4;
const __MIN_SPEED: f32 = 0.001;
const __EXTERNAL2_TURN_ANGLE: f32 = 0.035;
const __EXTERNAL2_TURN_RATE: f32 = 0.75;

#[derive(Clone, Copy, Debug, Default)]
pub struct CurveResult {
    pub curved: bool,
    pub rejected: bool,
    pub dot: f32,
    pub score: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CurveObservation {
    pub ball: usize,
    pub velocity: Vec3,
    pub distance: f32,
    pub ball_position: Vec3,
    pub player_position: Vec3,
    pub ping_ms: f32,
    pub now: Instant,
}

#[derive(Debug, Default)]
pub struct CurveTracker {
    ball: Option<usize>,
    started_at: Option<Instant>,
    last_warping: Option<Instant>,
    lerp_radians: f32,
    velocity_history: VecDeque<Vec3>,
    external2_ball: Option<usize>,
    external2_target: Option<String>,
    external2_direction: Option<Vec3>,
    external2_observed_at: Option<Instant>,
    external2_turn_rate: f32,
}

impl CurveTracker {
    pub fn reset(&mut self, ball: usize, now: Instant) {
        self.ball = Some(ball);
        self.started_at = Some(now);
        self.last_warping = None;
        self.lerp_radians = 0.0;
        self.velocity_history.clear();
        self.external2_ball = None;
        self.external2_target = None;
        self.external2_direction = None;
        self.external2_observed_at = None;
        self.external2_turn_rate = 0.0;
    }

    pub fn observe(&mut self, observation: CurveObservation) -> CurveResult {
        let CurveObservation {
            ball,
            velocity,
            distance,
            ball_position,
            player_position,
            ping_ms,
            now,
        } = observation;
        if self.ball != Some(ball) {
            self.reset(ball, now);
        }
        if !valid_vec(velocity)
            || !valid_vec(ball_position)
            || !valid_vec(player_position)
            || !distance.is_finite()
        {
            return CurveResult::default();
        }

        let speed = length(velocity);
        if speed < __MIN_SPEED {
            return CurveResult {
                curved: false,
                rejected: false,
                dot: 0.0,
                score: 0.0,
            };
        }

        let ball_direction = normalized(velocity);
        let direction = normalized(sub(player_position, ball_position));
        let approach_dot = dot(direction, ball_direction).clamp(-1.0, 1.0);
        let dot_threshold = 0.5 - ping_ms.max(0.0) / 1_000.0;
        let reach_time = distance / speed - ping_ms.max(0.0) / 1_000.0;
        let speed_threshold = (speed / 100.0).min(40.0);
        let mut distance_threshold = 15.0 - (distance / 1_000.0).min(15.0) + speed_threshold;

        self.velocity_history.push_back(velocity);
        while self.velocity_history.len() > __HISTORY_SIZE {
            self.velocity_history.pop_front();
        }

        if speed > 160.0 && reach_time > ping_ms.max(0.0) / 10.0 + 1.0 / 33.33 {
            distance_threshold = if speed < 300.0 {
                (distance_threshold - 15.0).max(15.0)
            } else if speed < 600.0 {
                (distance_threshold - 16.0).max(16.0)
            } else if speed < 1_000.0 {
                (distance_threshold - 17.0).max(17.0)
            } else if speed < 1_500.0 {
                (distance_threshold - 19.0).max(19.0)
            } else {
                (distance_threshold - 20.0).max(20.0)
            };
        }

        if distance < distance_threshold {
            return CurveResult {
                curved: false,
                rejected: false,
                dot: approach_dot,
                score: (dot_threshold - approach_dot).max(0.0),
            };
        }

        let adjusted_reach = reach_time + 1.0 / 33.33;
        let curve_divisor = if speed < 300.0 {
            1.2
        } else if speed < 450.0 {
            1.21
        } else if speed < 600.0 {
            1.335
        } else {
            1.5
        };
        if elapsed(self.started_at, now) < adjusted_reach / curve_divisor {
            return CurveResult {
                curved: true,
                rejected: false,
                dot: approach_dot,
                score: 1.0,
            };
        }

        let direction_difference = normalized(sub(ball_direction, velocity));
        let direction_similarity = dot(direction, direction_difference);
        let dot_difference = approach_dot - direction_similarity;
        if dot_difference < dot_threshold {
            return CurveResult {
                curved: true,
                rejected: false,
                dot: approach_dot,
                score: dot_threshold - dot_difference,
            };
        }

        let radians = approach_dot.asin().to_degrees();
        self.lerp_radians += (radians - self.lerp_radians) * 0.8;
        let warp_limit = if speed < 300.0 { 0.02 } else { 0.018 };
        if self.lerp_radians < warp_limit {
            self.last_warping = Some(now);
        }
        let warp_divisor = if speed < 300.0 { 1.19 } else { 1.5 };
        if elapsed(self.last_warping, now) < adjusted_reach / warp_divisor {
            return CurveResult {
                curved: true,
                rejected: false,
                dot: approach_dot,
                score: 1.0,
            };
        }

        if self.velocity_history.len() >= __HISTORY_SIZE {
            for old in self.velocity_history.iter().take(2) {
                let intended_difference = normalized(sub(ball_direction, normalized(*old)));
                let intended_dot = dot(direction, intended_difference);
                if approach_dot - intended_dot < dot_threshold {
                    return CurveResult {
                        curved: true,
                        rejected: false,
                        dot: approach_dot,
                        score: dot_threshold - (approach_dot - intended_dot),
                    };
                }
            }
        }

        let horizontal_direction = normalized(Vec3 {
            x: player_position.x - ball_position.x,
            y: 0.0,
            z: player_position.z - ball_position.z,
        });
        let horizontal_ball = normalized(Vec3 {
            x: ball_direction.x,
            y: 0.0,
            z: ball_direction.z,
        });
        let backwards_angle = (-dot(horizontal_direction, horizontal_ball))
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        let backwards = length(horizontal_direction) > 0.0
            && length(horizontal_ball) > 0.0
            && backwards_angle < 60.0;
        let curved = approach_dot < dot_threshold || backwards;
        CurveResult {
            curved,
            rejected: false,
            dot: approach_dot,
            score: if curved {
                (dot_threshold - approach_dot).max((60.0 - backwards_angle) / 60.0)
            } else {
                0.0
            },
        }
    }

    pub fn observe_external2(
        &mut self,
        observation: CurveObservation,
        target: &str,
        dot_protection: bool,
    ) -> CurveResult {
        let CurveObservation {
            ball,
            velocity,
            distance,
            ball_position,
            player_position,
            ping_ms,
            now,
        } = observation;
        if self.external2_ball != Some(ball) || self.external2_target.as_deref() != Some(target) {
            self.external2_ball = Some(ball);
            self.external2_target = Some(target.to_string());
            self.external2_direction = None;
            self.external2_observed_at = None;
            self.external2_turn_rate = 0.0;
        }
        if !valid_vec(velocity)
            || !valid_vec(ball_position)
            || !valid_vec(player_position)
            || !distance.is_finite()
            || !ping_ms.is_finite()
        {
            return CurveResult::default();
        }

        let speed = length(velocity);
        if speed < __MIN_SPEED {
            self.external2_direction = None;
            self.external2_observed_at = Some(now);
            self.external2_turn_rate = 0.0;
            return CurveResult::default();
        }
        let velocity_direction = normalized(velocity);
        let direction_to_player = normalized(sub(player_position, ball_position));
        let ball_dot = dot(velocity_direction, direction_to_player).clamp(-1.0, 1.0);
        let turn_angle = self
            .external2_direction
            .zip(self.external2_observed_at)
            .and_then(|(previous, observed_at)| {
                let elapsed = now.checked_duration_since(observed_at)?.as_secs_f32();
                (0.001..=0.25)
                    .contains(&elapsed)
                    .then(|| dot(previous, velocity_direction).clamp(-1.0, 1.0).acos())
            })
            .unwrap_or_default();
        let instantaneous_turn_rate = self
            .external2_observed_at
            .and_then(|observed_at| now.checked_duration_since(observed_at))
            .map(|elapsed| elapsed.as_secs_f32())
            .filter(|elapsed| (0.001..=0.25).contains(elapsed))
            .map(|elapsed| turn_angle / elapsed)
            .unwrap_or_default();
        self.external2_turn_rate = if self.external2_direction.is_some() {
            self.external2_turn_rate * 0.55 + instantaneous_turn_rate * 0.45
        } else {
            0.0
        };
        self.external2_direction = Some(velocity_direction);
        self.external2_observed_at = Some(now);

        let ping_seconds = ping_ms.max(0.0) / 1_000.0;
        let inbound_threshold = (0.35 - ping_seconds * 0.4).clamp(0.2, 0.35);
        let close_override = speed > 100.0 && ball_dot > 0.82 && distance < 30.0;
        let curved = turn_angle >= __EXTERNAL2_TURN_ANGLE
            && self.external2_turn_rate >= __EXTERNAL2_TURN_RATE;
        let rejected = dot_protection && ball_dot < inbound_threshold && !close_override;
        let inbound_score = ((inbound_threshold - ball_dot) / 1.35).clamp(0.0, 1.0);
        let turn_score = (self.external2_turn_rate / 8.0).clamp(0.0, 1.0);
        CurveResult {
            curved,
            rejected,
            dot: ball_dot,
            score: inbound_score.max(turn_score),
        }
    }
}

#[cfg(test)]
pub fn speed_divisor_multiplier(accuracy: f32) -> f32 {
    0.7 + (finite(accuracy) - 0.8) * (0.35 / 99.0)
}

pub fn legacy_accuracy_percent(multiplier: f32) -> u8 {
    (((finite(multiplier) - 0.7) / (0.35 / 99.0)) + 0.8)
        .round()
        .clamp(0.0, 100.0) as u8
}

pub fn parry_distance(speed: f32, ping_ms: Option<f32>, accuracy_multiplier: f32) -> f32 {
    let speed = finite(speed).max(0.0);
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0) / 10.0;
    let ping_threshold = (ping / 10.0).clamp(5.0, 17.0);
    let capped_speed = (speed - 9.5).clamp(0.0, 650.0);
    let divisor = (2.4 + capped_speed * 0.002) * finite(accuracy_multiplier).clamp(0.0, 2.0);
    ping_threshold + (speed / divisor.max(0.001)).max(9.5)
}

pub fn external2_parry_distance(speed: f32, ping_ms: Option<f32>, accuracy_multiplier: f32) -> f32 {
    let speed = finite(speed).max(0.0);
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0);
    let accuracy_multiplier = finite(accuracy_multiplier).clamp(0.0, 2.0);
    let capped_speed = (speed - 9.5).clamp(0.0, 820.0);
    let speed_divisor = (2.4 + capped_speed * 0.002) * accuracy_multiplier;
    let speed_distance = (speed / speed_divisor.max(0.001)).max(9.5);
    let minimum = if speed > 50.0 { 25.0 } else { 20.0 };
    (speed_distance + ping / 10.0).max(minimum)
}

pub fn auto_spam_target_check(speed: f32, ping_ms: Option<f32>) -> f32 {
    let speed = finite(speed).max(0.0);
    if ping_ms.is_none() {
        return (speed / 5.0).floor().max(30.3).clamp(30.3, 70.0);
    }
    let ping = finite(ping_ms.unwrap_or_default()).max(0.0) / 10.0;
    let ping_factor = ping / 500.0;
    if ping > 0.0 && ping < 130.0 {
        return (speed / 5.0 + ping_factor)
            .floor()
            .max(26.0)
            .clamp(26.0, 70.0);
    }
    if ping > 131.0 && ping < 160.0 {
        return (speed / 4.65 + ping_factor)
            .floor()
            .max(27.25)
            .clamp(27.25, 70.0);
    }
    if ping > 161.0 && ping < 225.0 {
        return (speed / 4.25 + ping_factor)
            .floor()
            .max(29.5)
            .clamp(29.5, 70.0);
    }
    if ping > 226.0 && ping < 500.0 {
        return (speed / 4.0 + ping_factor)
            .floor()
            .max(32.5)
            .clamp(32.5, 80.0);
    }
    30.3
}

fn elapsed(start: Option<Instant>, now: Instant) -> f32 {
    start
        .and_then(|value| now.checked_duration_since(value))
        .map_or(f32::INFINITY, |value| value.as_secs_f32())
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn valid_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn sub(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn dot(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn length(value: Vec3) -> f32 {
    dot(value, value).sqrt()
}

fn normalized(value: Vec3) -> Vec3 {
    let magnitude = length(value);
    if !magnitude.is_finite() || magnitude < __MIN_SPEED {
        return Vec3::default();
    }
    Vec3 {
        x: value.x / magnitude,
        y: value.y / magnitude,
        z: value.z / magnitude,
    }
}
