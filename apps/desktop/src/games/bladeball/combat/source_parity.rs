#![allow(non_upper_case_globals)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::settings::AutoSpamSettings;

const pass_window: Duration = Duration::from_millis(500);
const max_recent_passes: usize = 256;

#[derive(Clone, Debug, Default)]
pub struct SourceSpamDecision {
    pub ready: bool,
    pub predictive_return: bool,
    pub physical_return: bool,
    pub preparry: bool,
    pub close_spam: bool,
    pub clash_ready: bool,
    pub targeted_ball_counter: i32,
    pub dynamic_distance: Option<f32>,
    pub ping_scale: Option<f32>,
    pub reason: &'static str,
}

#[derive(Default)]
pub struct SourceSpamState {
    workspace: usize,
    ball_id: Option<String>,
    last_generation: Option<u64>,
    recent_passes: VecDeque<Instant>,
}

impl SourceSpamState {
    pub fn reset(&mut self) {

        *self = Self::default();

    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        workspace: usize,
        ball: &BallTelemetryDto,
        closest_player_distance: Option<f32>,
        settings: &AutoSpamSettings,
        singularity_blocked: bool,
        now: Instant,
    ) -> SourceSpamDecision {

        self.update_counter(workspace, ball, now);
        let mut decision = SourceSpamDecision {
            targeted_ball_counter: self.recent_passes.len() as i32,
            ..Default::default()
        };
        if singularity_blocked {

            decision.reason = "singularity";
            return decision;

        }
        if !ball.local_alive {

            decision.reason = "local_inactive";
            return decision;

        }
        if !ball.real_ball {

            decision.reason = "no_real_ball";
            return decision;

        }
        if !ball.local_target {

            decision.reason = "wrong_target";
            return decision;

        }
        if ball.pulse_active {

            decision.reason = "pulsed_ball";
            return decision;

        }
        if !ball.snapshot_consistent {

            decision.reason = "replication_transition";
            return decision;

        }

        let Some(speed) = source_speed(ball) else {

            decision.reason = "missing_speed";
            return decision;

        };
        let Some(ball_distance) = ball.distance.filter(|value| value.is_finite()) else {

            decision.reason = "missing_ball_distance";
            return decision;

        };
        let Some(player_distance) = closest_player_distance.filter(|value| value.is_finite()) else {

            decision.reason = "no_nearby_player";
            return decision;

        };
        if ball_distance > settings.max_spam_distance && player_distance > settings.max_spam_distance {

            decision.reason = "outside_max_distance";
            return decision;

        }

        let ping_scale = (ball.ping_ms.unwrap_or_default() / 10.0).clamp(1.0, 16.0);
        let dynamic_distance = calculate_distance(
            speed,
            ball.approach_dot.unwrap_or_default(),
            ping_scale,
            ball_distance,
            player_distance,
            settings,
        );
        decision.dynamic_distance = Some(dynamic_distance);
        decision.ping_scale = Some(ping_scale);
        if dynamic_distance < ball_distance {

            decision.reason = "outside_dynamic_distance";
            return decision;

        }

        let threshold = settings.spam_threshold.trunc() as i32;
        if decision.targeted_ball_counter < threshold {

            decision.reason = "below_spam_threshold";
            return decision;

        }
        decision.ready = true;
        decision.reason = "ready";
        decision

    }

    fn update_counter(&mut self, workspace: usize, ball: &BallTelemetryDto, now: Instant) {

        if workspace == 0 || !ball.local_alive {

            self.reset();
            return;

        }
        if self.workspace != workspace {

            self.reset();
            self.workspace = workspace;

        }
        while self.recent_passes.front().is_some_and(|at| now.saturating_duration_since(*at) >= pass_window) {
            self.recent_passes.pop_front();
        }
        if !ball.real_ball || !ball.snapshot_consistent {
            return;
        }
        let Some(id) = ball.ball_id.as_deref().filter(|id| !id.is_empty()) else {
            return;
        };
        if self.ball_id.as_deref() != Some(id) {

            self.ball_id = Some(id.to_string());
            self.last_generation = None;
            self.recent_passes.clear();

        }
        if !ball.local_target || ball.pass_generation == 0 || self.last_generation == Some(ball.pass_generation) {
            return;
        }
        // a returned pass matters even when the ball instance never changes.
        self.last_generation = Some(ball.pass_generation);
        if self.recent_passes.len() == max_recent_passes {
            self.recent_passes.pop_front();
        }
        self.recent_passes.push_back(now);

    }
}

pub fn calculate_distance(
    speed: f32,
    ball_dot: f32,
    ping_scale: f32,
    ball_distance: f32,
    nearby_player_distance: f32,
    settings: &AutoSpamSettings,
) -> f32 {

    if settings.min_spam_distance_speed_divisor == 0.0 || settings.max_speed_divisor == 0.0 {
        return 0.0;
    }
    let mut dynamic_distance = (speed / settings.min_spam_distance_speed_divisor).min(settings.min_spam_distance);
    dynamic_distance += ping_scale;
    if nearby_player_distance > dynamic_distance || ball_distance > dynamic_distance {
        return 0.0;
    }
    let speed_factor = (speed / settings.max_speed_divisor).min(5.0);
    let negative_dot = ball_dot.clamp(-1.0, 0.0);
    dynamic_distance -= (5.0 - speed_factor) * negative_dot;
    dynamic_distance

}

fn source_speed(ball: &BallTelemetryDto) -> Option<f32> {

    [ball.command_speed, ball.speed, ball.stable_speed, ball.derived_speed]
        .into_iter()
        .flatten()
        .find(|value| value.is_finite() && *value >= 0.0)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/tests/source_counter.rs"]
mod source_counter;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/source_parity/inline_tests.rs"]
mod tests;
