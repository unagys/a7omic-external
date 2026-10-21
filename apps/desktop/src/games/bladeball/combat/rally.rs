#![allow(non_upper_case_globals)]

use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::shared::math::Vec3;

const motion_minimum_speed: f32 = 5.0;
const motion_direction_break: f32 = 0.25;
const position_epsilon_squared: f32 = 0.000_1;
const velocity_epsilon_squared: f32 = 0.01;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SampleQuality {
    Verified,
    Inferred,
    Conflicting,
    #[default]
    Missing,
    Unsupported,
}

impl SampleQuality {
    pub(super) fn as_str(self) -> &'static str {

        match self {

            Self::Verified => "verified",
            Self::Inferred => "inferred",
            Self::Conflicting => "conflicting",
            Self::Missing => "missing",
            Self::Unsupported => "unsupported",

        }

    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct PrimaryThreatToken {
    pub(super) session_epoch: u64,
    pub(super) ball_lifecycle: u64,
    pub(super) character_epoch: u64,
    pub(super) threat_id: u64,
}

#[derive(Clone, Debug)]
pub(in crate::games::bladeball) struct RallySnapshot {
    pub(super) session_epoch: u64,
    pub(super) round_epoch: Option<u64>,
    pub(super) ball_lifecycle: u64,
    pub(super) character_epoch: u64,
    pub(super) observation_revision: u64,
    pub(super) observation_quality: SampleQuality,
    pub(super) exchange_id: u64,
    pub(super) motion_epoch: u64,
    pub(super) threat_id: Option<u64>,
    pub(super) reason: &'static str,
    pub(super) multi_ball_status: &'static str,
}

impl RallySnapshot {
    pub(super) fn primary_token(&self) -> Option<PrimaryThreatToken> {

        if !matches!(
            self.observation_quality,
            SampleQuality::Verified | SampleQuality::Inferred
        ) {
            return None;
        }
        self.threat_id.map(|threat_id| PrimaryThreatToken {
            session_epoch: self.session_epoch,
            ball_lifecycle: self.ball_lifecycle,
            character_epoch: self.character_epoch,
            threat_id,
        })

    }
}

#[derive(Clone, Debug, PartialEq)]
struct ObservationSignature {
    ball_id: Option<String>,
    target: Option<String>,
    from: Option<String>,
    position: Option<Vec3>,
    velocity: Option<Vec3>,
    closing_speed: Option<f32>,
    pass_generation: u64,
    local_target: bool,
    local_alive: bool,
    real_ball: bool,
    snapshot_consistent: bool,
}

impl ObservationSignature {
    fn from_ball(ball: &BallTelemetryDto) -> Self {

        Self {
            ball_id: ball.ball_id.clone(),
            target: ball.target.clone(),
            from: ball.from.clone(),
            position: ball.position,
            velocity: ball.observed_ball_velocity.or(ball.velocity).or(ball.command_velocity),
            closing_speed: ball.closing_speed,
            pass_generation: ball.pass_generation,
            local_target: ball.local_target,
            local_alive: ball.local_alive,
            real_ball: ball.real_ball,
            snapshot_consistent: ball.snapshot_consistent,
        }

    }

    fn materially_differs(&self, other: &Self) -> bool {

        self.ball_id != other.ball_id
            || self.target != other.target
            || self.from != other.from
            || self.pass_generation != other.pass_generation
            || self.local_target != other.local_target
            || self.local_alive != other.local_alive
            || self.real_ball != other.real_ball
            || self.snapshot_consistent != other.snapshot_consistent
            || option_float_changed(self.closing_speed, other.closing_speed, 0.01)
            || option_vec_changed(self.position, other.position, position_epsilon_squared)
            || option_vec_changed(self.velocity, other.velocity, velocity_epsilon_squared)

    }
}

#[derive(Default)]
pub(in crate::games::bladeball) struct RallyTracker {
    session_epoch: u64,
    ball_lifecycle: u64,
    character_epoch: u64,
    observation_revision: u64,
    exchange_id: u64,
    motion_epoch: u64,
    next_threat_id: u64,
    current_threat_id: Option<u64>,
    current_threat_pass: Option<u64>,
    local_incoming: bool,
    last_signature: Option<ObservationSignature>,
    ball_missing: bool,
    last_observed_at: Option<Instant>,
    active_ball_count: u16,
}

impl RallyTracker {
    pub(in crate::games::bladeball) fn observe(&mut self, ball: &BallTelemetryDto, now: Instant) -> RallySnapshot {

        if self.session_epoch == 0 {
            self.session_epoch = 1;
        }
        let signature = ObservationSignature::from_ball(ball);
        self.active_ball_count = ball.active_ball_count;
        self.local_incoming = local_incoming(ball);
        let previous = self.last_signature.as_ref();
        let character_respawned = ball.local_alive && previous.is_some_and(|previous| !previous.local_alive);
        if self.character_epoch == 0 && ball.local_alive || character_respawned {

            self.character_epoch = self.character_epoch.wrapping_add(1).max(1);
            self.current_threat_id = None;
            self.current_threat_pass = None;

        }

        if !ball.real_ball || ball.ball_id.is_none() {

            self.ball_missing = true;
            self.current_threat_id = None;
            self.current_threat_pass = None;
            self.last_signature = Some(signature);
            self.last_observed_at = Some(now);
            return self.snapshot(SampleQuality::Missing, "ball_missing");

        }
        if !ball.snapshot_consistent {

            self.last_observed_at = Some(now);
            return self.snapshot(SampleQuality::Conflicting, "snapshot_inconsistent");

        }

        let ball_changed = previous.is_none_or(|previous| previous.ball_id != signature.ball_id) || self.ball_missing;
        let distinct = previous.is_none_or(|previous| signature.materially_differs(previous));
        if distinct {
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
        }
        if ball_changed {

            self.ball_lifecycle = self.ball_lifecycle.wrapping_add(1).max(1);
            self.exchange_id = self.exchange_id.wrapping_add(1).max(1);
            self.motion_epoch = self.motion_epoch.wrapping_add(1).max(1);
            self.current_threat_id = None;
            self.current_threat_pass = None;

        }
        self.ball_missing = false;

        let pass_changed = previous.is_some_and(|previous| {
            previous.ball_id == signature.ball_id && previous.pass_generation != signature.pass_generation
        });
        let motion_changed = previous.is_some_and(|previous| {
            motion_break(previous.velocity, signature.velocity)
                || radial_break(previous.closing_speed, signature.closing_speed)
        });
        let labels_changed =
            previous.is_some_and(|previous| {
            previous.target != signature.target || previous.from != signature.from
        });
        if !ball_changed && (pass_changed || motion_changed) {

            self.exchange_id = self.exchange_id.wrapping_add(1).max(1);
            self.motion_epoch = self.motion_epoch.wrapping_add(1).max(1);

        }

        let incoming = self.local_incoming;
        let same_threat = self.current_threat_id.is_some() && self.current_threat_pass == Some(ball.pass_generation);
        if incoming && !same_threat {

            self.next_threat_id = self.next_threat_id.wrapping_add(1).max(1);
            self.current_threat_id = Some(self.next_threat_id);
            self.current_threat_pass = Some(ball.pass_generation);

        }

        let reason = if !distinct {
            "duplicate_observation"
        } else if incoming {
            "local_threat"
        } else if ball.local_target {
            "local_target_motion_unavailable"
        } else if labels_changed && !motion_changed && !pass_changed {
            "late_label_merged"
        } else {
            "watching_other_target"
        };
        self.last_signature = Some(signature);
        self.last_observed_at = Some(now);
        self.snapshot(SampleQuality::Verified, reason)

    }

    fn snapshot(&self, quality: SampleQuality, reason: &'static str) -> RallySnapshot {

        RallySnapshot {
            session_epoch: self.session_epoch,
            round_epoch: None,
            ball_lifecycle: self.ball_lifecycle,
            character_epoch: self.character_epoch,
            observation_revision: self.observation_revision,
            observation_quality: quality,
            exchange_id: self.exchange_id,
            motion_epoch: self.motion_epoch,
            threat_id: self.current_threat_id.filter(|_| self.local_incoming),
            reason,
            multi_ball_status: if self.active_ball_count > 1 {
                "per_ball_tracking"
            } else {
                "single_ball"
            },
        }

    }
}

fn local_incoming(ball: &BallTelemetryDto) -> bool {

    ball.local_alive
        && ball.real_ball
        && ball.snapshot_consistent
        && (ball.local_target || ball.predictive_return)
        && (matches!(ball.pass_phase.as_str(), "tracking" | "armed") || accepted_return(ball))
        && (ball.closing_speed.is_some_and(|value| value.is_finite() && value > 0.0)
            || ball.approach_dot.is_some_and(|value| value.is_finite() && value > 0.0)
            || (ball.would_fire && ball.current_contact && ball.time_to_impact_ms == Some(0.0)))

}

fn accepted_return(ball: &BallTelemetryDto) -> bool {

    if ball.pass_phase != "outbound_proof" || !ball.would_fire || !ball.reported_velocity_valid {
        return false;
    }
    let Some((relative, (velocity, player))) =
        ball.relative_position.zip(ball.observed_ball_velocity.zip(ball.player_velocity))
    else {
        return false;
    };
    let distance = length(relative);
    let closing_speed = -dot(relative, sub(velocity, player)) / distance;
    // a stale phase must not veto an accepted physical return.
    distance.is_finite() && distance > 0.0 && closing_speed.is_finite() && closing_speed > motion_minimum_speed

}

fn radial_break(previous: Option<f32>, current: Option<f32>) -> bool {

    let (Some(previous), Some(current)) = (previous, current) else {
        return false;
    };
    previous.is_finite()
        && current.is_finite()
        && ((previous <= -motion_minimum_speed && current >= motion_minimum_speed)
            || (previous >= motion_minimum_speed && current <= -motion_minimum_speed))

}

fn motion_break(previous: Option<Vec3>, current: Option<Vec3>) -> bool {

    let (Some(previous), Some(current)) = (previous, current) else {
        return false;
    };
    let previous_length = length(previous);
    let current_length = length(current);
    if previous_length < motion_minimum_speed || current_length < motion_minimum_speed {
        return false;
    }
    dot(previous, current) / (previous_length * current_length) < motion_direction_break

}

fn option_vec_changed(left: Option<Vec3>, right: Option<Vec3>, epsilon_squared: f32) -> bool {

    match (left, right) {

        (Some(left), Some(right)) => length_squared(sub(left, right)) > epsilon_squared,
        (None, None) => false,
        _ => true,

    }

}

fn option_float_changed(left: Option<f32>, right: Option<f32>, epsilon: f32) -> bool {

    match (left, right) {

        (Some(left), Some(right)) => (left - right).abs() > epsilon,
        (None, None) => false,
        _ => true,

    }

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

    length_squared(value).sqrt()

}

fn length_squared(value: Vec3) -> f32 {

    dot(value, value)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/rally/inline_tests.rs"]
mod tests;
