use std::time::Instant;

use crate::shared::math::Vec3;

const __MIN_SPEED: f32 = 0.001;
const __MAX_GAP: f32 = 0.250;
const __FRESH_MS: f32 = 80.0;
const __FILTER_SECONDS: f32 = 0.032;
const __TURN_ENTER: f32 = 0.90;
const __TURN_EXIT: f32 = 0.45;
const __DOT_ENTER: f32 = 0.20;
const __DOT_EXIT: f32 = 0.35;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CurveResult {
    pub(crate) curved: bool,
    pub(crate) rejected: bool,
    pub(crate) dot: f32,
    pub(crate) score: f32,
    pub(crate) turn_rate: f32,
    pub(crate) sample_age_ms: f32,
    pub(crate) valid: bool,
    pub(crate) velocity: Option<Vec3>,
}

impl CurveResult {
    pub(crate) fn hold(
        self,
        enabled: bool,
        observed_contact: bool,
        physical_tti: Option<f32>,
        hard_lead: f32,
    ) -> bool {
        let imminent = self.valid
            && self.sample_age_ms <= __FRESH_MS
            && self.dot > __DOT_EXIT
            && hard_lead.is_finite()
            && self.sample_age_ms >= 0.0
            && physical_tti.is_some_and(|time| {
                time.is_finite()
                    && time >= self.sample_age_ms / 1_000.0
                    && time <= hard_lead.max(0.0)
            });
        enabled && self.rejected && !observed_contact && !imminent
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CurveObservation<'a> {
    pub(crate) ball: usize,
    pub(crate) target: &'a str,
    pub(crate) relative: Vec3,
    pub(crate) velocity: Option<Vec3>,
    pub(crate) radius: f32,
    pub(crate) coherent: bool,
    pub(crate) now: Instant,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    at: Instant,
    relative: Vec3,
    reported: Option<Vec3>,
    direction: Vec3,
    dot: f32,
}

#[derive(Debug, Default)]
pub(crate) struct CurveTracker {
    ball: Option<usize>,
    target: String,
    sample: Option<Sample>,
    approach_rate: f32,
    result: CurveResult,
}

impl CurveTracker {
    pub(crate) fn reset(&mut self, ball: usize, _now: Instant) {
        self.ball = Some(ball);
        self.target.clear();
        self.clear_motion();
    }

    fn clear_motion(&mut self) {
        self.sample = None;
        self.approach_rate = 0.0;
        self.result = CurveResult::default();
    }

    pub(crate) fn observe(&mut self, observation: CurveObservation<'_>) -> CurveResult {
        let CurveObservation {
            ball,
            target,
            relative,
            velocity,
            radius,
            coherent,
            now,
        } = observation;
        if self.ball != Some(ball) || self.target != target {
            self.reset(ball, now);
            self.target.push_str(target);
        }
        if !coherent
            || !valid(relative)
            || velocity.is_some_and(|value| !valid(value))
            || !radius.is_finite()
            || radius <= 0.0
        {
            self.clear_motion();
            self.result.rejected = true;
            return self.result;
        }
        let elapsed = match self.sample {
            Some(sample) => match now.checked_duration_since(sample.at) {
                Some(elapsed) => Some(elapsed.as_secs_f32()),
                None => {
                    self.clear_motion();
                    self.result.rejected = true;
                    return self.result;
                }
            },
            None => None,
        };
        let duplicate = self.sample.is_some_and(|sample| {
            same(sample.relative, relative)
                && (velocity.is_none() || same_optional(sample.reported, velocity))
        });
        if duplicate {
            // a missing velocity is not evidence that the turn stopped.
            let age_ms = elapsed.unwrap_or_default() * 1_000.0;
            let fresh = age_ms <= __FRESH_MS;
            return CurveResult {
                sample_age_ms: age_ms,
                valid: self.result.valid && fresh,
                rejected: self.result.rejected || !fresh,
                ..self.result
            };
        }
        if elapsed.is_some_and(|elapsed| elapsed == 0.0 || elapsed > __MAX_GAP) {
            self.clear_motion();
        }
        let measured = velocity
            .filter(|value| length(*value) >= __MIN_SPEED)
            .or_else(|| {
                self.sample.zip(elapsed).and_then(|(sample, elapsed)| {
                    (elapsed > 0.0).then(|| scale(sub(relative, sample.relative), 1.0 / elapsed))
                })
            });
        let distance = length(relative);
        let speed = measured.map(length).unwrap_or_default();
        if !distance.is_finite() || !speed.is_finite() {
            self.clear_motion();
            self.result.rejected = true;
            return self.result;
        }
        let direction = measured.map(normalized).unwrap_or_default();
        let approach = dot(scale(normalized(relative), -1.0), direction).clamp(-1.0, 1.0);
        let moving = speed >= __MIN_SPEED;
        let previous = self.sample;
        let mut turn_rate = 0.0;
        if moving
            && let Some((previous, elapsed)) = previous.zip(elapsed)
            && elapsed > 0.0
            && length(previous.direction) > 0.5
        {
            let angle = length(cross(previous.direction, direction))
                .atan2(dot(previous.direction, direction).clamp(-1.0, 1.0));
            let weight = -(-elapsed / __FILTER_SECONDS).exp_m1();
            turn_rate = self.result.turn_rate + (angle / elapsed - self.result.turn_rate) * weight;
            self.approach_rate +=
                ((approach - previous.dot) / elapsed - self.approach_rate) * weight;
        } else {
            self.approach_rate = 0.0;
        }
        let curved = moving
            && turn_rate
                >= if self.result.curved {
                    __TURN_EXIT
                } else {
                    __TURN_ENTER
                };
        let horizon = (distance / speed.max(__MIN_SPEED)).clamp(0.0, __FRESH_MS / 1_000.0);
        let forecast_dot = (approach + self.approach_rate * horizon).clamp(-1.0, 1.0);
        let forecast_miss = distance * (1.0 - forecast_dot.max(0.0).powi(2)).max(0.0).sqrt();
        let turning_away = curved && self.approach_rate < -0.15 && forecast_miss > radius * 1.25;
        let directional_limit = if self.result.rejected {
            __DOT_EXIT
        } else {
            __DOT_ENTER
        };
        let rejected = moving && (approach < directional_limit || turning_away);
        self.sample = Some(Sample {
            at: now,
            relative,
            reported: velocity,
            direction,
            dot: approach,
        });
        self.result = CurveResult {
            curved,
            rejected,
            dot: approach,
            score: if moving {
                ((1.0 - approach) * 0.5).max(if turning_away {
                    (forecast_miss / radius - 1.0).clamp(0.0, 1.0)
                } else {
                    0.0
                })
            } else {
                0.0
            },
            turn_rate,
            sample_age_ms: 0.0,
            valid: moving,
            velocity: measured.filter(|_| moving),
        };
        self.result
    }
}

fn same_optional(left: Option<Vec3>, right: Option<Vec3>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same(left, right),
        (None, None) => true,
        _ => false,
    }
}

fn same(left: Vec3, right: Vec3) -> bool {
    left.x == right.x && left.y == right.y && left.z == right.z
}

fn valid(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn sub(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

fn dot(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }
}

fn length(value: Vec3) -> f32 {
    dot(value, value).sqrt()
}

fn normalized(value: Vec3) -> Vec3 {
    let magnitude = length(value);
    if magnitude >= __MIN_SPEED && magnitude.is_finite() {
        scale(value, 1.0 / magnitude)
    } else {
        Vec3::default()
    }
}

#[cfg(test)]
#[path = "tests/__curve.rs"]
mod tests;
