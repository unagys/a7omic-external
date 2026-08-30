use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::shared::shared_math::Vec3;

#[derive(Clone, Copy, Debug)]
pub(super) struct BallObservation<'a> {
    pub(super) ball: usize,
    pub(super) real_ball: bool,
    pub(super) target: &'a str,
    pub(super) local_player: &'a str,
    pub(super) ball_position: Vec3,
    pub(super) ball_velocity: Vec3,
    pub(super) player_position: Vec3,
    pub(super) ping_ms: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CoreSettings {
    pub(super) curve_multiplier: f32,
    pub(super) dot_protection: bool,
    pub(super) stationary_ball_protection: bool,
    pub(super) randomized_curve_multiplier: bool,
    pub(super) min_curve_multiplier: f32,
    pub(super) max_curve_multiplier: f32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum CoreDecisionStatus {
    #[default]
    InvalidObservation,
    Latched,
    Outbound,
    CurveHold,
    Tracking,
    Ready,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CoreDecision {
    pub(super) status: CoreDecisionStatus,
    pub(super) speed: Option<f32>,
    pub(super) distance: Option<f32>,
    pub(super) approach_dot: Option<f32>,
    pub(super) curve_multiplier: Option<f32>,
    pub(super) trigger_distance: Option<f32>,
    pub(super) curve_rejected: bool,
    pub(super) stationary_ball_bypass: bool,
}

const __REARM_AFTER: Duration = Duration::from_nanos(999_999_999);
const __EPSILON: f32 = 0.000_001;

#[derive(Debug, Default)]
struct CurveRuntime {
    smoothed_angle: f32,
    last_low_angle: Option<Instant>,
    other_warp_event: Option<Instant>,
}

#[derive(Debug, Default)]
struct BallRuntime {
    target: String,
    dispatched_at: Option<Instant>,
    seen_generation: u64,
}

#[derive(Debug)]
pub(super) struct AutoParryCore {
    balls: HashMap<usize, BallRuntime>,
    generation: u64,
    curve: CurveRuntime,
    rng_state: u64,
}

impl Default for AutoParryCore {
    fn default() -> Self {
        Self {
            balls: HashMap::new(),
            generation: 0,
            curve: CurveRuntime::default(),
            rng_state: 0xA7_0C_1C_21_7B_41_1D,
        }
    }
}

impl AutoParryCore {
    pub(super) fn evaluate(
        &mut self,
        observation: BallObservation<'_>,
        settings: CoreSettings,
        now: Instant,
    ) -> CoreDecision {
        let mut decision = CoreDecision::default();
        if !observation.real_ball
            || observation.local_player.is_empty()
            || observation.target != observation.local_player
            || !valid_vec(observation.ball_position)
            || !valid_vec(observation.ball_velocity)
            || !valid_vec(observation.player_position)
            || !observation.ping_ms.is_finite()
        {
            return decision;
        }

        self.observe_ball(observation.ball, observation.target, now);
        let expired = self
            .balls
            .get(&observation.ball)
            .and_then(|state| state.dispatched_at)
            .is_some_and(|dispatched| now.saturating_duration_since(dispatched) > __REARM_AFTER);
        if expired && let Some(state) = self.balls.get_mut(&observation.ball) {
            state.dispatched_at = None;
        }
        let latched = self
            .balls
            .get(&observation.ball)
            .is_some_and(|state| state.dispatched_at.is_some());

        let speed = length(observation.ball_velocity);
        let distance = observation
            .ball_position
            .distance(observation.player_position);
        let approach_dot = dot(
            normalized(observation.ball_velocity),
            normalized(sub(observation.player_position, observation.ball_position)),
        );
        decision.speed = speed.is_finite().then_some(speed);
        decision.distance = distance.is_finite().then_some(distance);
        decision.approach_dot = approach_dot.is_finite().then_some(approach_dot);
        if latched {
            decision.status = CoreDecisionStatus::Latched;
            return decision;
        }
        let stationary_ball_bypass = settings.stationary_ball_protection && speed == 0.0;
        decision.stationary_ball_bypass = stationary_ball_bypass;
        if !speed.is_finite()
            || !distance.is_finite()
            || !approach_dot.is_finite()
            || (!stationary_ball_bypass && (speed <= __EPSILON || approach_dot <= 0.0))
        {
            decision.status = CoreDecisionStatus::Outbound;
            return decision;
        }

        let Some(multiplier) = self.choose_multiplier(settings) else {
            return decision;
        };
        let trigger_distance = parry_distance(speed, observation.ping_ms, multiplier);
        if !trigger_distance.is_finite() {
            return decision;
        }
        let curve_rejected = !stationary_ball_bypass
            && self.curve_rejected(
                observation,
                settings.dot_protection,
                speed,
                distance,
                approach_dot,
                now,
            );
        decision.curve_multiplier = Some(multiplier);
        decision.trigger_distance = Some(trigger_distance);
        decision.curve_rejected = curve_rejected;
        if curve_rejected {
            decision.status = CoreDecisionStatus::CurveHold;
        } else if distance <= trigger_distance {
            decision.status = CoreDecisionStatus::Ready;
        } else {
            decision.status = CoreDecisionStatus::Tracking;
        }
        decision
    }

    pub(super) fn begin_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1).max(1);
    }

    pub(super) fn finish_generation(&mut self) {
        let generation = self.generation;
        self.balls
            .retain(|_, state| state.seen_generation == generation);
    }

    #[cfg(test)]
    pub(super) fn should_parry(
        &mut self,
        observation: BallObservation<'_>,
        curve_multiplier: f32,
        now: Instant,
    ) -> bool {
        self.evaluate(
            observation,
            CoreSettings {
                curve_multiplier,
                dot_protection: false,
                stationary_ball_protection: false,
                randomized_curve_multiplier: false,
                min_curve_multiplier: curve_multiplier,
                max_curve_multiplier: curve_multiplier,
            },
            now,
        )
        .status
            == CoreDecisionStatus::Ready
    }

    pub(super) fn mark_dispatched(&mut self, observation: BallObservation<'_>, now: Instant) {
        self.observe_ball(observation.ball, observation.target, now);
        if let Some(state) = self.balls.get_mut(&observation.ball) {
            state.dispatched_at = Some(now);
        }
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    fn observe_ball(&mut self, ball: usize, target: &str, now: Instant) {
        let state = self.balls.entry(ball).or_default();
        state.seen_generation = self.generation;
        if state.target != target {
            state.target.clear();
            state.target.push_str(target);
            state.dispatched_at = None;
            self.curve.last_low_angle = Some(now);
            self.curve.other_warp_event = Some(now);
        }
    }

    fn choose_multiplier(&mut self, settings: CoreSettings) -> Option<f32> {
        if !settings.randomized_curve_multiplier {
            return valid_multiplier(settings.curve_multiplier);
        }
        let left = valid_multiplier(settings.min_curve_multiplier)?;
        let right = valid_multiplier(settings.max_curve_multiplier)?;
        let minimum = left.min(right);
        let maximum = left.max(right);
        Some(minimum + (maximum - minimum) * self.random_unit())
    }

    fn random_unit(&mut self) -> f32 {
        let mut value = self.rng_state;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.rng_state = value;
        (value >> 40) as f32 / ((1_u64 << 24) - 1) as f32
    }

    fn curve_rejected(
        &mut self,
        observation: BallObservation<'_>,
        dot_protection: bool,
        speed: f32,
        distance: f32,
        ball_dot: f32,
        now: Instant,
    ) -> bool {
        if dot_protection && speed > 100.0 && ball_dot > 0.82 && distance < 30.0 {
            return false;
        }

        let ping_seconds = observation.ping_ms.max(0.0) / 1_000.0;
        let time_to_reach = distance / speed - ping_seconds;
        let mut distance_gate = 15.0 - (distance / 1_000.0).min(15.0)
            + ball_dot.max(0.0) * 7.0
            + (speed / 100.0).min(40.0);
        let velocity_direction = normalized(observation.ball_velocity);
        let direction_to_player =
            normalized(sub(observation.player_position, observation.ball_position));
        let velocity_delta_direction =
            normalized(sub(velocity_direction, observation.ball_velocity));
        let dot_delta = ball_dot - dot(velocity_delta_direction, direction_to_player);
        let dot_threshold = 0.5 - ping_seconds;
        if observation.ping_ms / 10.0 < time_to_reach {
            distance_gate = (distance_gate - 15.0).max(15.0);
        }
        if distance < distance_gate {
            return false;
        }

        let mut curved = true;
        if dot_delta >= dot_threshold {
            let angle = ball_dot.clamp(-1.0, 1.0).asin();
            self.curve.smoothed_angle += (angle - self.curve.smoothed_angle) * 0.8;
            if self.curve.smoothed_angle < 0.018 {
                self.curve.last_low_angle = Some(now);
            }
            let warp_window = time_to_reach / 1.5;
            let since_low_angle = elapsed_seconds(now, self.curve.last_low_angle);
            let since_other = elapsed_seconds(now, self.curve.other_warp_event);
            if warp_window <= since_low_angle && warp_window <= since_other {
                curved = ball_dot < dot_threshold;
            }
        }
        curved && ball_dot < dot_delta
    }
}

pub(super) fn parry_distance(speed: f32, ping_ms: f32, curve_multiplier: f32) -> f32 {
    let speed = finite(speed).max(0.0);
    let ping_ms = finite(ping_ms).max(0.0);
    let curve_multiplier = finite(curve_multiplier).max(0.0);
    let capped_speed = (speed - 9.5).clamp(0.0, 820.0);
    let speed_distance = (speed / (2.4 + capped_speed * 0.002)).max(9.5);
    let minimum = if speed > 50.0 { 25.0 } else { 20.0 };
    ((speed_distance + ping_ms / 10.0) * curve_multiplier).max(minimum)
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn length(value: Vec3) -> f32 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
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

fn normalized(value: Vec3) -> Vec3 {
    let magnitude = length(value);
    if !magnitude.is_finite() || magnitude <= __EPSILON {
        return Vec3::default();
    }
    Vec3 {
        x: value.x / magnitude,
        y: value.y / magnitude,
        z: value.z / magnitude,
    }
}

fn valid_multiplier(value: f32) -> Option<f32> {
    value
        .is_finite()
        .then_some(value)
        .filter(|value| *value > 0.0)
}

fn elapsed_seconds(now: Instant, then: Option<Instant>) -> f32 {
    then.map(|then| now.saturating_duration_since(then).as_secs_f32())
        .unwrap_or_default()
}

fn valid_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod core_tests;
