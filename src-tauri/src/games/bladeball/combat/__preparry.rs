mod __dispatch;
mod __prediction;

use super::__action_ledger::PrimaryReservation;
use super::*;
use crate::games::bladeball::auto_parry::physics::CollisionGeometry;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::shared::math::Vec3;

const __MAX_DISTANCE: f32 = 8.0;
const __MIN_SPEED: f32 = 250.0;
const __MAX_AGE_MS: f32 = 50.0;
const __HORIZON: f32 = 0.250;

#[derive(Clone)]
pub(super) struct PreparryContext {
    pub(super) target: String,
    pub(super) opponent: PlayerKey,
    pub(super) character: usize,
    pub(super) ball_id: String,
    pub(super) local_model: usize,
    pub(super) encounter: u64,
    pub(super) opponent_position: Vec3,
    pub(super) opponent_velocity: Vec3,
    pub(super) velocity: Vec3,
    pub(super) ball_position: Vec3,
    pub(super) geometry: CollisionGeometry,
    pub(super) sampled_at: Instant,
    pub(super) deadline: Instant,
    pub(super) contact_ms: f32,
    pub(super) return_ms: f32,
    pub(super) lead_ms: f32,
}

#[derive(Clone)]
struct Sample {
    target: PlayerKey,
    position: Vec3,
    opponent_position: Vec3,
    velocity: Vec3,
    at: Instant,
    encounter: u64,
}

#[derive(Default)]
pub(super) struct Preparry {
    context: Option<(u64, usize, String)>,
    sample: Option<Sample>,
    next_encounter: u64,
    pub(super) pending: Option<PreparryContext>,
    consumed: Option<(PreparryContext, PrimaryReservation)>,
    saw_local: bool,
    last_motion: Option<(Vec3, Vec3)>,
    pub(super) reason: &'static str,
    pub(super) contact_ms: Option<f32>,
    pub(super) return_ms: Option<f32>,
}

impl Preparry {
    pub(super) fn publish(&self, state: &mut CombatStateDto) {
        let context = self
            .pending
            .as_ref()
            .or_else(|| self.consumed.as_ref().map(|(context, _)| context));
        state.preparry_reason = self.reason.to_string();
        state.preparry_target = context.map(|context| context.target.clone());
        state.preparry_contact_ms = self
            .contact_ms
            .or_else(|| context.map(|context| context.contact_ms));
        state.preparry_return_ms = self
            .return_ms
            .or_else(|| context.map(|context| context.return_ms));
        state.preparry_submitted = self.blocks();
    }

    pub(super) fn cancel(&mut self, reason: &'static str) {
        self.pending = None;
        self.sample = None;
        self.contact_ms = None;
        self.return_ms = None;
        self.reason = if self.blocks() {
            "already_submitted"
        } else {
            reason
        };
    }

    pub(super) fn observe_lifecycle(
        &mut self,
        ball: &BallTelemetryDto,
        model: Option<usize>,
        rally: &RallySnapshot,
    ) {
        let context = model
            .zip(ball.ball_id.clone())
            .map(|(model, ball)| (rally.session_epoch, model, ball));
        // missing reads cannot erase an input which might already be down.
        if context.is_some() && self.context != context {
            self.cancel("context_changed");
            self.consumed = None;
            self.saw_local = false;
            self.last_motion = None;
            self.context = context;
        }
        if !ball.real_ball || !ball.local_alive || !ball.snapshot_consistent {
            self.cancel("context_unavailable");
            return;
        }
        let Some((sent, _)) = &self.consumed else {
            return;
        };
        let motion =
            ball.observed_ball_velocity
                .zip(ball.position)
                .filter(|(velocity, position)| {
                    ball.reported_velocity_trusted
                        && finite(*velocity)
                        && finite(*position)
                        && ball.observation_age_ms.is_some_and(|age| {
                            age.is_finite() && (0.0..=__MAX_AGE_MS).contains(&age)
                        })
                });
        let coherent =
            motion
                .zip(self.last_motion)
                .is_some_and(|((velocity, position), (previous, _))| {
                    let step = sub(position, previous);
                    length(step) > 0.01
                        && dot(step, velocity) > length(step) * length(velocity) * 0.85
                });
        let moved = coherent
            && motion.is_some_and(|(velocity, _)| {
                dot(velocity, sent.velocity) < length(velocity) * length(sent.velocity) * 0.25
            });
        let departing_opponent = coherent
            && motion
                .zip(self.last_motion)
                .is_some_and(|((velocity, position), (previous, _))| {
                    let relative = sub(position, sent.opponent_position);
                    length(relative) > length(sub(previous, sent.opponent_position))
                        && dot(relative, velocity) > 0.0
                });
        let new_outgoing = !ball.local_target
            && ball.target.as_deref() != Some(sent.target.as_str())
            && ball.target.is_some()
            && (moved || departing_opponent);
        let local_departure = self.saw_local
            && !ball.local_target
            && coherent
            && ball.from == ball.local_player
            && ball.closing_speed.is_some_and(|speed| speed < -5.0);
        if new_outgoing || local_departure {
            self.consumed = None;
            self.saw_local = false;
            self.cancel("new_exchange");
        } else if ball.local_target
            && coherent
            && ball.closing_speed.is_some_and(|speed| speed > 5.0)
        {
            self.saw_local = true;
        }
        if let Some((velocity, position)) = motion
            && self
                .last_motion
                .is_none_or(|(previous, _)| length(sub(position, previous)) > 0.01)
        {
            self.last_motion = Some((position, velocity));
        }
    }

    pub(super) fn blocks(&self) -> bool {
        self.consumed.is_some()
    }

    pub(super) fn bind_return(&self, ledger: &mut ActionLedger, rally: &RallySnapshot) {
        if let Some((_, reservation)) = &self.consumed {
            ledger.bind_preparry(reservation, rally);
        }
    }

    pub(super) fn observe(
        &mut self,
        ball: &BallTelemetryDto,
        players: &PlayerRosterSnapshot,
        model: Option<usize>,
        lead_ms: f32,
        now_ms: u64,
        now: Instant,
    ) -> bool {
        self.pending = None;
        self.contact_ms = None;
        self.return_ms = None;
        let result = self.candidate(ball, players, model, lead_ms, now_ms, now);
        match result {
            Ok(context) => {
                self.reason = "ready";
                self.pending = Some(context);
                true
            }
            Err(reason) => {
                self.reason = reason;
                false
            }
        }
    }

    pub(super) fn finish(
        &mut self,
        context: PreparryContext,
        reservation: PrimaryReservation,
        outcome: &SingleDispatchOutcome,
    ) {
        self.pending = None;
        self.last_motion = Some((context.ball_position, context.velocity));
        self.reason = match outcome {
            SingleDispatchOutcome::Submitted(receipt) => {
                self.consumed = Some((context, reservation));
                if receipt.partial {
                    "submission_unknown"
                } else {
                    "submitted"
                }
            }
            SingleDispatchOutcome::Rejected(_) => {
                self.consumed = Some((context, reservation));
                "submission_unknown"
            }
            SingleDispatchOutcome::Busy => "input_busy",
            SingleDispatchOutcome::Cancelled => "cancelled_before_send",
        };
    }
}

pub(super) fn preparry_guard(ball: &BallTelemetryDto) -> Option<&'static str> {
    if !ball.real_ball || !ball.local_alive || !ball.snapshot_consistent {
        Some("context_unavailable")
    } else if !ball.block_cooldown_known || ball.block_cooldown_active {
        Some("cooldown_unavailable")
    } else if ball.curve_detected || ball.curve_rejected {
        Some("curve_hold")
    } else if active_special_signal(ball).is_some() || ball.dribble_active {
        Some("ability_hold")
    } else {
        None
    }
}

fn target_geometry(target: &PlayerSnapshot, radius: f32) -> CollisionGeometry {
    target
        .part_rotations
        .get("HumanoidRootPart")
        .zip(target.part_sizes.get("HumanoidRootPart"))
        .and_then(|(rotation, size)| CollisionGeometry::obb(*rotation, *size, radius, 0.0))
        .unwrap_or_else(|| CollisionGeometry::sphere(2.0 + radius))
}

pub(super) fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}
pub(super) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}
pub(super) fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}
pub(super) fn scale(v: Vec3, n: f32) -> Vec3 {
    Vec3 {
        x: v.x * n,
        y: v.y * n,
        z: v.z * n,
    }
}
pub(super) fn dot(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
pub(super) fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}
