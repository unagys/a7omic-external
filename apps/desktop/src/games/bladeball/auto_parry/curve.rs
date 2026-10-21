#![allow(non_upper_case_globals)]

use std::time::Instant;

use crate::shared::math::Vec3;

const min_speed: f32 = 0.001;
const max_gap: f32 = 0.250;
const fresh_ms: f32 = 80.0;
const filter_seconds: f32 = 0.032;
const turn_enter: f32 = 0.90;
const turn_exit: f32 = 0.45;
const dot_enter: f32 = 0.20;
const dot_exit: f32 = 0.35;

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

#[derive(Clone, Copy, Debug)]
pub(crate) struct CurveUrgency {
    pub(crate) target_valid: bool,
    pub(crate) snapshot_consistent: bool,
    pub(crate) distinct_segments: usize,
    pub(crate) observation_age_ms: f32,
    pub(crate) closing_speed: f32,
    pub(crate) latest_inbound: bool,
    pub(crate) distance: f32,
    pub(crate) contact_radius: f32,
    pub(crate) conservative_tti: Option<f32>,
    pub(crate) send_deadline: f32,
}

impl CurveResult {
    pub(crate) fn hold(self, enabled: bool, observed_contact: bool, physical_tti: Option<f32>, hard_lead: f32) -> bool {

        let imminent = self.valid
            && self.sample_age_ms <= fresh_ms
            && self.dot > dot_exit
            && hard_lead.is_finite()
            && self.sample_age_ms >= 0.0
            && physical_tti.is_some_and(|time| {
                time.is_finite() && time >= self.sample_age_ms / 1_000.0 && time <= hard_lead.max(0.0)
            });
        enabled && self.rejected && !observed_contact && !imminent

    }

    pub(crate) fn urgent_inbound(self, urgency: CurveUrgency) -> bool {

        let window = urgency.send_deadline.min(0.28);
        let near_contact = urgency.conservative_tti.is_some_and(|tti| {
            tti.is_finite() && tti <= 0.14 && urgency.distance <= urgency.contact_radius + urgency.closing_speed * 0.14
        });
        urgency.target_valid
            && urgency.snapshot_consistent
            && urgency.distinct_segments >= 2
            && urgency.latest_inbound
            && self.valid
            && self.sample_age_ms.is_finite()
            && (0.0..=25.0).contains(&self.sample_age_ms)
            && self.dot.is_finite()
            && (self.dot >= 0.70 || (self.dot >= 0.55 && near_contact))
            && urgency.observation_age_ms.is_finite()
            && (0.0..=35.0).contains(&urgency.observation_age_ms)
            && urgency.closing_speed.is_finite()
            && urgency.closing_speed > 5.0
            && (urgency.closing_speed >= 300.0 || near_contact)
            && urgency.distance.is_finite()
            && urgency.distance >= 0.0
            && urgency.contact_radius.is_finite()
            && urgency.contact_radius >= 0.0
            && urgency.send_deadline.is_finite()
            && window.is_finite()
            && window >= 0.0
            && urgency.distance <= urgency.contact_radius + urgency.closing_speed * window
            && urgency.conservative_tti.is_some_and(|tti| tti.is_finite() && (0.0..=window).contains(&tti))

    }

    pub(crate) fn hold_estimated(
        self,
        enabled: bool,
        observed_contact: bool,
        physical_tti: Option<f32>,
        hard_lead: f32,
        urgency: CurveUrgency,
    ) -> bool {

        // a fresh physical return can hit before the straight ray intersects the body.
        self.hold(enabled, observed_contact, physical_tti, hard_lead) && !self.urgent_inbound(urgency)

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

        let CurveObservation { ball, target, relative, velocity, radius, coherent, now } = observation;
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
            same(sample.relative, relative) && (velocity.is_none() || same_optional(sample.reported, velocity))
        });
        if duplicate {

            // a missing velocity is not evidence that the turn stopped.
            let age_ms = elapsed.unwrap_or_default() * 1_000.0;
            let fresh = age_ms <= fresh_ms;
            return CurveResult {
                sample_age_ms: age_ms,
                valid: self.result.valid && fresh,
                rejected: self.result.rejected || !fresh,
                ..self.result
            };

        }
        if elapsed.is_some_and(|elapsed| elapsed == 0.0 || elapsed > max_gap) {
            self.clear_motion();
        }
        // position can reveal a curve before the reported direction changes.
        let physical = self.sample.zip(elapsed).and_then(|(sample, dt)| {

            if !(0.003..=0.080).contains(&dt) || length(sub(relative, sample.relative)) < 0.01 {
                return None;
            }
            let measured = scale(sub(relative, sample.relative), 1.0 / dt);
            let reported = velocity?;
            let measured_speed = length(measured);
            let reported_speed = length(reported);
            (valid(measured)
                && measured_speed >= min_speed
                && reported_speed >= min_speed
                && (0.5..=2.0).contains(&(measured_speed / reported_speed))
                && dot(measured, reported) < measured_speed * reported_speed * 0.90)
                .then_some(measured)

        });
        let measured = physical.or(velocity).filter(|value| length(*value) >= min_speed).or_else(|| {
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
        let moving = speed >= min_speed;
        let previous = self.sample;
        let mut turn_rate = 0.0;
        if moving
            && let Some((previous, elapsed)) = previous.zip(elapsed)
            && elapsed > 0.0
            && length(previous.direction) > 0.5
        {

            let angle =
                length(cross(previous.direction, direction)).atan2(dot(previous.direction, direction).clamp(-1.0, 1.0));
            let weight = -(-elapsed / filter_seconds).exp_m1();
            turn_rate = self.result.turn_rate + (angle / elapsed - self.result.turn_rate) * weight;
            self.approach_rate += ((approach - previous.dot) / elapsed - self.approach_rate) * weight;

        } else {
            self.approach_rate = 0.0;
        }
        let curved = moving && turn_rate >= if self.result.curved { turn_exit } else { turn_enter };
        let horizon = (distance / speed.max(min_speed)).clamp(0.0, fresh_ms / 1_000.0);
        let forecast_dot = (approach + self.approach_rate * horizon).clamp(-1.0, 1.0);
        let forecast_miss = distance * (1.0 - forecast_dot.max(0.0).powi(2)).max(0.0).sqrt();
        let turning_away = curved && self.approach_rate < -0.15 && forecast_miss > radius * 1.25;
        let directional_limit = if self.result.rejected { dot_exit } else { dot_enter };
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
    if magnitude >= min_speed && magnitude.is_finite() {
        scale(value, 1.0 / magnitude)
    } else {
        Vec3::default()
    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/tests/curve.rs"]
mod tests;
