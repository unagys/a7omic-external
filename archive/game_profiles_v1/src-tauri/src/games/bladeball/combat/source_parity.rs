use std::time::{Duration, Instant};

use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::settings::AutoSpamSettings;

const __COUNTER_DECAY: Duration = Duration::from_millis(500);
const __BALL_FOLDERS: &[&str] = &["Balls", "TrainingBalls", "Training Balls"];

#[derive(Clone, Debug, Default)]
pub struct SourceSpamDecision {
    pub ready: bool,
    pub targeted_ball_counter: i32,
    pub dynamic_distance: Option<f32>,
    pub ping_scale: Option<f32>,
    pub reason: &'static str,
}

#[derive(Default)]
pub struct SourceSpamState {
    workspace: usize,
    folders: Vec<usize>,
    previous_ball_ids: Vec<usize>,
    targeted_ball_counter: i32,
    last_counter_decay: Option<Instant>,
}

impl SourceSpamState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        ball: &BallTelemetryDto,
        closest_player_distance: Option<f32>,
        settings: &AutoSpamSettings,
        singularity_blocked: bool,
        now: Instant,
    ) -> SourceSpamDecision {
        let mut decision = SourceSpamDecision {
            targeted_ball_counter: self.targeted_ball_counter,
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
        self.update_counter(
            process,
            workspace,
            ball.local_player.as_deref().unwrap_or_default(),
            now,
        );
        decision.targeted_ball_counter = self.targeted_ball_counter;
        if !ball.real_ball || ball.ball_name.as_deref() != Some("RealBall") {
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
        let Some(player_distance) = closest_player_distance.filter(|value| value.is_finite())
        else {
            decision.reason = "no_nearby_player";
            return decision;
        };
        if ball_distance > settings.max_spam_distance
            && player_distance > settings.max_spam_distance
        {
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
        if self.targeted_ball_counter < threshold {
            decision.reason = "below_spam_threshold";
            return decision;
        }
        decision.ready = true;
        decision.reason = "ready";
        decision
    }

    fn update_counter(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_name: &str,
        now: Instant,
    ) {
        if workspace == 0 || local_name.is_empty() {
            self.reset();
            return;
        }
        if self.workspace != workspace {
            self.reset();
            self.workspace = workspace;
        }
        if self.folders.is_empty() {
            let workspace = Instance::new(process, workspace);
            self.folders = __BALL_FOLDERS
                .iter()
                .filter_map(|name| workspace.find_child(name).ok().flatten())
                .map(|folder| folder.address)
                .collect();
        }

        let balls = self
            .folders
            .iter()
            .flat_map(|folder| {
                Instance::new(process, *folder)
                    .children()
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        let current_ball_ids = balls.iter().map(|ball| ball.address).collect::<Vec<_>>();
        if current_ball_ids != self.previous_ball_ids {
            self.targeted_ball_counter = 0;
        }
        for ball in balls {
            let new_ball = !self.previous_ball_ids.contains(&ball.address);
            let real_ball = ball.name().ok().as_deref() == Some("RealBall");
            let local_target = ball
                .attribute_string("target")
                .ok()
                .flatten()
                .is_some_and(|target| target == local_name);
            if new_ball && real_ball && local_target {
                self.targeted_ball_counter += 1;
            }
        }

        if self
            .last_counter_decay
            .is_some_and(|last| now.saturating_duration_since(last) >= __COUNTER_DECAY)
        {
            self.targeted_ball_counter = self.targeted_ball_counter.saturating_sub(1);
            self.last_counter_decay = Some(now);
        } else if self.last_counter_decay.is_none() {
            self.last_counter_decay = Some(now);
        }
        self.previous_ball_ids = current_ball_ids;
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
    let mut dynamic_distance =
        (speed / settings.min_spam_distance_speed_divisor).min(settings.min_spam_distance);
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
    [
        ball.command_speed,
        ball.speed,
        ball.stable_speed,
        ball.derived_speed,
    ]
    .into_iter()
    .flatten()
    .find(|value| value.is_finite() && *value >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_recovered_dynamic_distance_formula() {
        let settings = AutoSpamSettings {
            min_spam_distance_speed_divisor: 5.0,
            min_spam_distance: 26.0,
            max_speed_divisor: 5.0,
            ..Default::default()
        };
        let distance = calculate_distance(100.0, -0.5, 4.0, 20.0, 18.0, &settings);

        assert_eq!(distance, 24.0);
        assert_eq!(
            calculate_distance(100.0, 0.0, 4.0, 25.0, 18.0, &settings),
            0.0
        );
    }

    #[test]
    fn prefers_zoomies_command_speed_before_estimator_fallbacks() {
        assert_eq!(
            source_speed(&BallTelemetryDto {
                command_speed: Some(50.0),
                speed: Some(60.0),
                stable_speed: Some(500.0),
                derived_speed: Some(400.0),
                ..Default::default()
            }),
            Some(50.0)
        );
        assert_eq!(
            source_speed(&BallTelemetryDto {
                command_speed: Some(f32::NAN),
                speed: Some(60.0),
                ..Default::default()
            }),
            Some(60.0)
        );
    }
}
