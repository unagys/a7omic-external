use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PendingCurve {
    pub(crate) generation: u64,
    pub(crate) target_player: usize,
    pub(crate) target_generation: u64,
    pub(crate) started_at: Instant,
    pub(crate) last_step_at: Instant,
    pub(crate) start_tti_ms: f32,
    pub(crate) lead_ms: f32,
    pub(crate) progress: f32,
    pub(crate) target_x: i32,
    pub(crate) target_y: i32,
    pub(crate) sent_x: i32,
    pub(crate) sent_y: i32,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PendingRestore {
    pub(crate) at: Instant,
    pub(crate) generation: u64,
    pub(crate) await_outbound: bool,
    pub(crate) started_at: Option<Instant>,
    pub(crate) last_step_at: Option<Instant>,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) restored_x: i32,
    pub(crate) restored_y: i32,
}

#[derive(Default)]
pub(crate) struct GeometryLatch {
    pub(crate) valid_run: u8,
    pub(crate) invalid_run: u8,
    pub(crate) obb_active: bool,
}

#[derive(Default)]
pub(crate) struct CommandTracker {
    pub(crate) ball: Option<usize>,
    pub(crate) observed_position: Option<Vec3>,
    pub(crate) projected_position: Option<Vec3>,
    pub(crate) observed_at: Option<Instant>,
    pub(crate) projected_at: Option<Instant>,
    turn_generation: Option<u64>,
    pending_turn: Option<(Instant, Vec3)>,
    turn_delays: [f32; 4],
    turn_count: usize,
    turn_cursor: usize,
    last_turn_at: Option<Instant>,
}

impl CommandTracker {
    pub(crate) fn reset(&mut self) {

        *self = Self::default();

    }

    pub(crate) fn project(
        &mut self,
        ball: usize,
        observed_position: Vec3,
        command_velocity: Option<Vec3>,
        now: Instant,
    ) -> (Vec3, bool) {

        if self.ball != Some(ball) {

            self.reset();
            self.ball = Some(ball);
            self.observed_position = Some(observed_position);
            self.projected_position = Some(observed_position);
            self.observed_at = Some(now);
            self.projected_at = Some(now);
            return (observed_position, false);

        }

        let moved = self.observed_position.is_none_or(|previous| length(sub(observed_position, previous)) >= 0.01);
        let step = self.projected_at.and_then(|sampled| now.checked_duration_since(sampled)).unwrap_or_default();
        let stale = self.observed_at.and_then(|observed| now.checked_duration_since(observed)).unwrap_or_default();
        let mut projected = self.projected_position.unwrap_or(observed_position);
        let mut active = false;
        if moved {

            projected = observed_position;
            self.observed_at = Some(now);

        } else if let Some(command_velocity) = command_velocity
            && step > Duration::ZERO
            && stale <= command_projection_limit
        {

            projected = add(projected, scale(command_velocity, step.as_secs_f32()));
            active = length(sub(projected, observed_position)) >= 0.01;

        } else {
            projected = observed_position;
        }
        self.observed_position = Some(observed_position);
        self.projected_position = Some(projected);
        self.projected_at = Some(now);
        (projected, active)

    }

    pub(crate) fn observe_turn(
        &mut self,
        generation: u64,
        departed: bool,
        command: Option<Vec3>,
        physical: Option<(Vec3, Vec3)>,
        now: Instant,
    ) {

        let Some(command) =
            command.filter(|velocity| valid_vec(*velocity) && length(*velocity) >= 5.0).filter(|_| departed)
        else {

            self.pending_turn = None;
            return;

        };
        if self.turn_generation != Some(generation) {

            self.turn_generation = Some(generation);
            self.pending_turn = Some((now, normalized(command)));

        }
        let Some((started, direction)) = self.pending_turn else {
            return;
        };
        let Some(age) = now.checked_duration_since(started) else {
            return;
        };
        let delay_ms = age.as_secs_f32() * 1_000.0;
        if delay_ms > max_lag_stale_observation_ms || dot(direction, normalized(command)) < 0.75 {

            self.pending_turn = None;
            return;

        }
        let Some((observed, reported)) = physical else {
            return;
        };
        if ![observed, reported].into_iter().all(|velocity| {
            valid_vec(velocity) && length(velocity) >= 5.0 && dot(direction, normalized(velocity)) >= 0.75
        }) {
            return;
        }

        if self
            .last_turn_at
            .is_some_and(|last| {
                now.checked_duration_since(last).is_none_or(|age| age > Duration::from_secs(3))
            })
        {

            self.turn_count = 0;
            self.turn_cursor = 0;

        }
        self.turn_delays[self.turn_cursor] = delay_ms;
        self.turn_cursor = (self.turn_cursor + 1) % self.turn_delays.len();
        self.turn_count = (self.turn_count + 1).min(self.turn_delays.len());
        self.last_turn_at = Some(now);
        self.pending_turn = None;

    }

    pub(crate) fn turn_delay_ms(&self, now: Instant) -> Option<f32> {

        // use the smaller delay from completed departures on this ball.
        (self.turn_count >= 2
            && self
                .last_turn_at
                .is_some_and(|last| {
                    now.checked_duration_since(last).is_some_and(|age| age <= Duration::from_secs(3))
                }))
        .then(|| self.turn_delays[..self.turn_count].iter().copied().reduce(f32::min))
        .flatten()

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/latency/inline_motion_tests.rs"]
mod motion_tests;

impl GeometryLatch {
    pub(crate) fn update(&mut self, valid: bool) {

        if valid {

            self.valid_run = self.valid_run.saturating_add(1);
            self.invalid_run = 0;
            if self.valid_run >= 3 {
                self.obb_active = true;
            }

        } else {

            self.invalid_run = self.invalid_run.saturating_add(1);
            self.valid_run = 0;
            if self.invalid_run >= 2 {
                self.obb_active = false;
            }

        }

    }
}
