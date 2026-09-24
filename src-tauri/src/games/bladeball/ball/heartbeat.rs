use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::shared::math::Vec3;

use super::{BallSnapshot, BallUpdate, TrajectoryKind};

const __CURVE_THRESHOLD: f32 = 0.08;

#[derive(Clone, Default)]
pub(crate) struct BallHeartbeat {
    latest: Arc<Mutex<Option<BallSnapshot>>>,
    sequence: Arc<AtomicU64>,
}

impl BallHeartbeat {
    pub(crate) fn update(&self, telemetry: &BallTelemetryDto) -> BallUpdate {
        let current = build_snapshot(
            telemetry,
            self.sequence
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1),
        );
        let previous = {
            let mut latest = self.latest.lock();
            std::mem::replace(&mut *latest, current.clone())
        };
        BallUpdate {
            previous,
            current,
            observed_at_ms: telemetry.updated_at_ms,
        }
    }
}

fn build_snapshot(telemetry: &BallTelemetryDto, sequence: u64) -> Option<BallSnapshot> {
    if !telemetry.real_ball || !telemetry.snapshot_consistent {
        return None;
    }
    let ball_id = telemetry.ball_id.clone()?;
    let velocity = telemetry.velocity.or_else(|| {
        telemetry
            .command_velocity_valid
            .then_some(telemetry.command_velocity)
            .flatten()
    });
    let direction = velocity.and_then(normalize);
    let speed = telemetry
        .stable_speed
        .or(telemetry.derived_speed)
        .or(telemetry.speed)
        .or_else(|| velocity.map(length));
    Some(BallSnapshot {
        sequence,
        ball_id,
        ball_name: telemetry.ball_name.clone(),
        target: telemetry.target.clone(),
        local_target: telemetry.local_target,
        position: telemetry.position,
        velocity,
        direction,
        speed,
        trajectory: trajectory_kind(telemetry),
        pass_phase: telemetry.pass_phase.clone(),
        approach_dot: telemetry.approach_dot,
        curve_score: telemetry.curve_score,
        time_to_impact_ms: telemetry
            .conservative_tti_ms
            .or(telemetry.time_to_impact_ms),
        updated_at_ms: telemetry.updated_at_ms,
    })
}

fn trajectory_kind(telemetry: &BallTelemetryDto) -> TrajectoryKind {
    if telemetry.pass_phase == "outbound_proof"
        || telemetry.closing_speed.is_some_and(|speed| speed < -0.01)
    {
        return TrajectoryKind::Outbound;
    }
    if telemetry.local_target && telemetry.closing_speed.is_some_and(|speed| speed > 0.01) {
        if telemetry
            .curve_score
            .is_some_and(|score| score.abs() >= __CURVE_THRESHOLD)
        {
            TrajectoryKind::InboundCurved
        } else {
            TrajectoryKind::InboundLinear
        }
    } else if telemetry.velocity.is_some() {
        TrajectoryKind::Neutral
    } else {
        TrajectoryKind::Unknown
    }
}

fn normalize(value: Vec3) -> Option<Vec3> {
    let magnitude = length(value);
    (magnitude > f32::EPSILON).then(|| Vec3 {
        x: value.x / magnitude,
        y: value.y / magnitude,
        z: value.z / magnitude,
    })
}

fn length_squared(value: Vec3) -> f32 {
    value.x * value.x + value.y * value.y + value.z * value.z
}

fn length(value: Vec3) -> f32 {
    length_squared(value).sqrt()
}
