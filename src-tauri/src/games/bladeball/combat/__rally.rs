use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::shared::math::Vec3;

const __MOTION_MINIMUM_SPEED: f32 = 5.0;
const __MOTION_DIRECTION_BREAK: f32 = 0.25;
const __POSITION_EPSILON_SQUARED: f32 = 0.000_1;
const __VELOCITY_EPSILON_SQUARED: f32 = 0.01;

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
pub(super) struct RallySnapshot {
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
            velocity: ball
                .observed_ball_velocity
                .or(ball.velocity)
                .or(ball.command_velocity),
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
            || option_vec_changed(self.position, other.position, __POSITION_EPSILON_SQUARED)
            || option_vec_changed(self.velocity, other.velocity, __VELOCITY_EPSILON_SQUARED)
    }
}

#[derive(Default)]
pub(super) struct RallyTracker {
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
}

impl RallyTracker {
    pub(super) fn observe(&mut self, ball: &BallTelemetryDto, now: Instant) -> RallySnapshot {
        if self.session_epoch == 0 {
            self.session_epoch = 1;
        }
        let signature = ObservationSignature::from_ball(ball);
        self.local_incoming = local_incoming(ball);
        let previous = self.last_signature.as_ref();
        let character_respawned =
            ball.local_alive && previous.is_some_and(|previous| !previous.local_alive);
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

        let ball_changed = previous.is_none_or(|previous| previous.ball_id != signature.ball_id)
            || self.ball_missing;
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
            previous.ball_id == signature.ball_id
                && previous.pass_generation != signature.pass_generation
        });
        let motion_changed = previous.is_some_and(|previous| {
            motion_break(previous.velocity, signature.velocity)
                || radial_break(previous.closing_speed, signature.closing_speed)
        });
        let labels_changed = previous.is_some_and(|previous| {
            previous.target != signature.target || previous.from != signature.from
        });
        if !ball_changed && (pass_changed || motion_changed) {
            self.exchange_id = self.exchange_id.wrapping_add(1).max(1);
            self.motion_epoch = self.motion_epoch.wrapping_add(1).max(1);
        }

        let incoming = self.local_incoming;
        let same_threat = self.current_threat_id.is_some()
            && self.current_threat_pass == Some(ball.pass_generation);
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
            multi_ball_status: "single_ball_adapter",
        }
    }
}

fn local_incoming(ball: &BallTelemetryDto) -> bool {
    ball.local_alive
        && ball.real_ball
        && ball.snapshot_consistent
        && (ball.local_target || ball.predictive_return)
        && (matches!(ball.pass_phase.as_str(), "tracking" | "armed") || accepted_return(ball))
        && (ball
            .closing_speed
            .is_some_and(|value| value.is_finite() && value > 0.0)
            || ball
                .approach_dot
                .is_some_and(|value| value.is_finite() && value > 0.0)
            || (ball.would_fire && ball.swept_contact && ball.time_to_impact_ms == Some(0.0)))
}

fn accepted_return(ball: &BallTelemetryDto) -> bool {
    if ball.pass_phase != "outbound_proof" || !ball.would_fire || !ball.reported_velocity_valid {
        return false;
    }
    let Some((relative, (velocity, player))) = ball
        .relative_position
        .zip(ball.observed_ball_velocity.zip(ball.player_velocity))
    else {
        return false;
    };
    let distance = length(relative);
    let closing_speed = -dot(relative, sub(velocity, player)) / distance;
    // a stale phase must not veto an accepted physical return.
    distance.is_finite()
        && distance > 0.0
        && closing_speed.is_finite()
        && closing_speed > __MOTION_MINIMUM_SPEED
}

fn radial_break(previous: Option<f32>, current: Option<f32>) -> bool {
    let (Some(previous), Some(current)) = (previous, current) else {
        return false;
    };
    previous.is_finite()
        && current.is_finite()
        && ((previous <= -__MOTION_MINIMUM_SPEED && current >= __MOTION_MINIMUM_SPEED)
            || (previous >= __MOTION_MINIMUM_SPEED && current <= -__MOTION_MINIMUM_SPEED))
}

fn motion_break(previous: Option<Vec3>, current: Option<Vec3>) -> bool {
    let (Some(previous), Some(current)) = (previous, current) else {
        return false;
    };
    let previous_length = length(previous);
    let current_length = length(current);
    if previous_length < __MOTION_MINIMUM_SPEED || current_length < __MOTION_MINIMUM_SPEED {
        return false;
    }
    dot(previous, current) / (previous_length * current_length) < __MOTION_DIRECTION_BREAK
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
mod tests {
    use super::*;

    fn ball(target: &str, pass_generation: u64, velocity_x: f32) -> BallTelemetryDto {
        BallTelemetryDto {
            ball_id: Some("ball@1".to_string()),
            target: Some(target.to_string()),
            local_player: Some("local".to_string()),
            real_ball: true,
            local_target: target == "local",
            local_alive: true,
            snapshot_consistent: true,
            position: Some(Vec3 {
                x: pass_generation as f32,
                ..Vec3::default()
            }),
            observed_ball_velocity: Some(Vec3 {
                x: velocity_x,
                ..Vec3::default()
            }),
            closing_speed: (target == "local").then_some(velocity_x.abs()),
            approach_dot: (target == "local").then_some(1.0),
            pass_phase: if target == "local" {
                "armed"
            } else {
                "tracking"
            }
            .to_string(),
            pass_generation,
            ..Default::default()
        }
    }

    #[test]
    fn accepted_swept_contact_keeps_its_primary_permit() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let mut contact = ball("local", 704, 172.29112);
        contact.distance = Some(1.0115982);
        contact.closing_speed = Some(0.0);
        contact.approach_dot = Some(-0.71955055);
        contact.time_to_impact_ms = Some(0.0);
        contact.stationary_fallback = true;
        contact.swept_contact = true;
        assert!(tracker.observe(&contact, now).primary_token().is_none());
        contact.would_fire = true;
        assert!(tracker.observe(&contact, now).primary_token().is_some());
        contact.swept_contact = false;
        assert!(tracker.observe(&contact, now).primary_token().is_none());
    }

    #[test]
    fn outbound_phase_needs_an_accepted_physical_return() {
        for case in 0..8 {
            let mut incoming = ball("local", 54, -218.30956);
            incoming.pass_phase = "outbound_proof".into();
            incoming.would_fire = true;
            incoming.return_confirmed = true;
            incoming.reported_velocity_valid = true;
            incoming.relative_position = Some(Vec3 {
                x: 28.866638,
                ..Vec3::default()
            });
            incoming.player_velocity = Some(Vec3::default());
            match case {
                1 => incoming.would_fire = false,
                2 => incoming.return_confirmed = false,
                3 => {
                    incoming.observed_ball_velocity = Some(Vec3 {
                        x: 218.30956,
                        ..Vec3::default()
                    })
                }
                4 => incoming.observed_ball_velocity = None,
                5 => incoming.snapshot_consistent = false,
                6 => incoming.local_target = false,
                7 => incoming.reported_velocity_valid = false,
                _ => {}
            }
            let mut tracker = RallyTracker::default();
            assert_eq!(
                tracker
                    .observe(&incoming, Instant::now())
                    .primary_token()
                    .is_some(),
                matches!(case, 0 | 2),
                "case {case}"
            );
        }
    }

    #[test]
    fn curve_and_late_labels_keep_the_same_primary_token() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let mut incoming = ball("local", 1, 100.0);
        let first = tracker.observe(&incoming, now).primary_token().unwrap();
        incoming.observed_ball_velocity = Some(Vec3 {
            y: 100.0,
            ..Vec3::default()
        });
        assert_eq!(
            tracker.observe(&incoming, now).primary_token(),
            Some(first.clone())
        );
        incoming.local_target = false;
        incoming.target = Some("other".to_string());
        assert!(tracker.observe(&incoming, now).primary_token().is_none());
        incoming.local_target = true;
        incoming.target = Some("local".to_string());
        assert_eq!(tracker.observe(&incoming, now).primary_token(), Some(first));
    }

    #[test]
    fn proven_predictive_return_does_not_wait_for_target_label() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let mut incoming = ball("other", 1, 100.0);
        incoming.closing_speed = Some(100.0);
        assert!(tracker.observe(&incoming, now).primary_token().is_none());
        incoming.predictive_return = true;
        incoming.would_fire = true;
        let first = tracker.observe(&incoming, now).primary_token();
        assert!(first.is_some());
        incoming.local_target = true;
        incoming.target = Some("local".to_string());
        assert_eq!(tracker.observe(&incoming, now).primary_token(), first);
    }

    #[test]
    fn inconsistent_snapshot_cannot_expose_a_primary_token() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let mut incoming = ball("local", 1, 100.0);
        assert!(tracker.observe(&incoming, now).primary_token().is_some());
        incoming.snapshot_consistent = false;
        assert!(tracker.observe(&incoming, now).primary_token().is_none());
    }

    #[test]
    fn tracks_other_player_exchanges_before_the_local_threat() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let first = tracker.observe(&ball("a", 1, 100.0), now);
        let second = tracker.observe(&ball("b", 2, -100.0), now);
        let local = tracker.observe(&ball("local", 3, 100.0), now);

        assert!(second.exchange_id > first.exchange_id);
        assert!(local.exchange_id > second.exchange_id);
        assert!(local.threat_id.is_some());
    }

    #[test]
    fn duplicate_observations_do_not_increase_revision_or_exchange() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let source = ball("a", 1, 100.0);
        let first = tracker.observe(&source, now);
        let second = tracker.observe(&source, now);

        assert_eq!(second.observation_revision, first.observation_revision);
        assert_eq!(second.exchange_id, first.exchange_id);
        assert_eq!(second.reason, "duplicate_observation");
    }

    #[test]
    fn a_late_label_merges_without_manufacturing_an_exchange() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let first = tracker.observe(&ball("a", 1, 100.0), now);
        let mut late = ball("b", 1, 100.0);
        late.position = Some(Vec3 {
            x: 1.01,
            ..Vec3::default()
        });
        let merged = tracker.observe(&late, now);

        assert_eq!(merged.exchange_id, first.exchange_id);
        assert_eq!(merged.reason, "late_label_merged");
    }

    #[test]
    fn fresh_other_target_never_creates_a_local_threat() {
        let mut tracker = RallyTracker::default();
        let snapshot = tracker.observe(&ball("other", 1, 100.0), Instant::now());

        assert_eq!(snapshot.threat_id, None);
        assert_eq!(snapshot.reason, "watching_other_target");
    }

    #[test]
    fn respawn_changes_character_identity() {
        let now = Instant::now();
        let mut tracker = RallyTracker::default();
        let alive = tracker.observe(&ball("a", 1, 100.0), now);
        let mut dead_ball = ball("a", 1, 100.0);
        dead_ball.local_alive = false;
        tracker.observe(&dead_ball, now);
        let respawned = tracker.observe(&ball("a", 1, 100.0), now);

        assert!(respawned.character_epoch > alive.character_epoch);
    }
}
