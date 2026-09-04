use std::time::{Duration, Instant};

use crate::settings::BladeBallAutoSpamSettings;
use crate::shared::shared_math::Vec3;

use super::combat_types::{CombatReceipt, CombatStatus};
use super::reader::BallGeneration;

#[derive(Debug)]
pub(super) struct SpamCounter {
    previous: Vec<usize>,
    last_decay: Instant,
    pub(super) value: i32,
}

impl Default for SpamCounter {
    fn default() -> Self {
        Self {
            previous: Vec::new(),
            last_decay: crate::shared::time::started(),
            value: 0,
        }
    }
}

impl SpamCounter {
    pub(super) fn observe(&mut self, children: &[usize], local_balls: &[usize], now: Instant) {
        if children != self.previous {
            self.value = 0;
        }
        for ball in local_balls {
            if !self.previous.contains(ball) {
                self.increment();
            }
        }
        if now.saturating_duration_since(self.last_decay) >= Duration::from_millis(500) {
            if self.value > 0 {
                self.value -= 1;
            }
            self.last_decay = now;
        }
        self.previous.clear();
        self.previous.extend_from_slice(children);
    }

    pub(super) fn increment(&mut self) {
        self.value = self.value.wrapping_add(1);
    }
}

pub(super) fn evaluate(
    generation: &BallGeneration,
    settings: &BladeBallAutoSpamSettings,
    counter: &mut SpamCounter,
    now: Instant,
) -> CombatReceipt {
    let mut receipt = CombatReceipt {
        status: CombatStatus::SignalUnavailable,
        singularity_active: generation.singularity_active,
        ..Default::default()
    };
    if settings.singularity_check && generation.singularity_active == Some(true) {
        receipt.status = CombatStatus::SingularityBlocked;
        return receipt;
    }
    let Some(children) = generation.normal_children.as_deref() else {
        receipt.error = Some("normal_balls_unavailable".to_string());
        return receipt;
    };
    counter.observe(children, &generation.normal_local_balls, now);
    receipt.counter = Some(counter.value);
    let Some(ball) = generation.spam_ball.as_ref() else {
        receipt.status = CombatStatus::NoValidBall;
        return receipt;
    };
    receipt.ball = Some(ball.ball);
    receipt.source = Some(ball.source);
    receipt.container = Some(ball.container);
    receipt.local_target = ball.target == generation.local_player;
    let Some(nearest) = generation.nearest else {
        receipt.status = if generation.nearest_error.is_some() {
            CombatStatus::SignalUnavailable
        } else {
            CombatStatus::NoNearestPlayer
        };
        receipt.error = generation.nearest_error.clone();
        return receipt;
    };
    receipt.nearest_character = Some(nearest.character);
    receipt.nearest_root = Some(nearest.root);
    receipt.pulsed = Some(nearest.pulsed);
    let speed = ball.ball_velocity.distance(Vec3::default());
    let distance = generation.player_position.distance(ball.ball_position);
    let peer_distance = generation.player_position.distance(nearest.position);
    let dot = if speed == 0.0 || distance == 0.0 {
        0.0
    } else {
        ((generation.player_position.x - ball.ball_position.x) / distance)
            * (ball.ball_velocity.x / speed)
            + ((generation.player_position.y - ball.ball_position.y) / distance)
                * (ball.ball_velocity.y / speed)
            + ((generation.player_position.z - ball.ball_position.z) / distance)
                * (ball.ball_velocity.z / speed)
    };
    if !speed.is_finite() || !distance.is_finite() || !peer_distance.is_finite() || !dot.is_finite()
    {
        receipt.error = Some("spam_motion_unavailable".to_string());
        return receipt;
    }
    let dynamic = dynamic_distance(
        speed,
        distance,
        peer_distance,
        dot,
        generation.ping_ms,
        settings,
    );
    receipt.speed = Some(speed);
    receipt.ball_distance = Some(distance);
    receipt.nearest_distance = Some(peer_distance);
    receipt.approach_dot = Some(dot);
    receipt.dynamic_distance = Some(dynamic);
    if ball.target.is_empty() || distance > dynamic || peer_distance > dynamic {
        receipt.status = CombatStatus::Tracking;
    } else if nearest.pulsed {
        receipt.status = CombatStatus::PulsedBlocked;
    } else if generation.singularity_active != Some(false) {
        receipt.status = if generation.singularity_active == Some(true) {
            CombatStatus::SingularityBlocked
        } else {
            CombatStatus::SignalUnavailable
        };
    } else if receipt.local_target
        && distance > settings.max_spam_distance
        && peer_distance > settings.max_spam_distance
    {
        receipt.status = CombatStatus::Tracking;
    } else if counter.value < settings.spam_threshold.trunc() as i32 {
        receipt.status = CombatStatus::Threshold;
    } else {
        receipt.status = CombatStatus::Ready;
    }
    receipt
}

fn dynamic_distance(
    speed: f32,
    ball: f32,
    peer: f32,
    dot: f32,
    ping: f32,
    settings: &BladeBallAutoSpamSettings,
) -> f32 {

    let speed_distance = speed / settings.min_spam_distance_speed_divisor;
    let speed_distance = if settings.min_spam_distance <= speed_distance {
        settings.min_spam_distance
    } else {
        speed_distance
    };
    let base = speed_distance + (ping / 10.0).clamp(1.0, 16.0);
    if !(peer <= base && ball <= base) {
        return 0.0;
    }
    let speed_scale = speed / settings.max_speed_divisor;
    let speed_scale = if 5.0 <= speed_scale {
        5.0
    } else {
        speed_scale
    };
    let dot = if dot <= -1.0 {
        -1.0
    } else if 0.0 <= dot {
        0.0
    } else {
        dot
    };
    base - (5.0 - speed_scale) * dot

}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::reader::BallSnapshot;
    use super::super::reader_types::NearestPlayer;

    fn ready_generation(target: &str) -> BallGeneration {

        BallGeneration {
            normal_children: Some(vec![7]),
            spam_ball: Some(BallSnapshot {
                ball: 7,
                real_ball: true,
                target: target.to_string(),
                ball_position: Vec3 {
                    x: 1.0,
                    ..Default::default()
                },
                ball_velocity: Vec3 {
                    x: 6.0,
                    ..Default::default()
                },
                ..Default::default()
            }),
            nearest: Some(NearestPlayer {
                character: 8,
                root: 9,
                position: Vec3 {
                    x: 1.0,
                    ..Default::default()
                },
                pulsed: false,
            }),
            local_player: "local".to_string(),
            singularity_active: Some(false),
            ..Default::default()
        }

    }

    fn ready_counter(now: Instant) -> SpamCounter {

        SpamCounter {
            previous: vec![7],
            last_decay: now,
            value: 2,
        }

    }

    #[test]
    fn ready_path_preserves_the_source_local_target_distance_gate() {

        let now = Instant::now();
        let settings = BladeBallAutoSpamSettings::default();
        let mut generation = ready_generation("local");
        let mut counter = ready_counter(now);

        assert_eq!(
            evaluate(&generation, &settings, &mut counter, now).status,
            CombatStatus::Ready
        );

        generation.spam_ball.as_mut().unwrap().ball_position.x = 40.0;
        generation.spam_ball.as_mut().unwrap().ball_velocity.x = 600.0;
        generation.nearest.as_mut().unwrap().position.x = 40.0;
        assert_eq!(
            evaluate(&generation, &settings, &mut counter, now).status,
            CombatStatus::Tracking
        );

        generation.spam_ball.as_mut().unwrap().target = "peer".to_string();
        assert_eq!(
            evaluate(&generation, &settings, &mut counter, now).status,
            CombatStatus::Ready
        );

    }

    #[test]
    fn pulsed_and_singularity_gates_fail_closed_before_ready() {

        let now = Instant::now();
        let settings = BladeBallAutoSpamSettings::default();
        let mut generation = ready_generation("local");
        let mut counter = ready_counter(now);
        generation.nearest.as_mut().unwrap().pulsed = true;

        assert_eq!(
            evaluate(&generation, &settings, &mut counter, now).status,
            CombatStatus::PulsedBlocked
        );

        generation.nearest.as_mut().unwrap().pulsed = false;
        generation.singularity_active = None;
        assert_eq!(
            evaluate(&generation, &settings, &mut counter, now).status,
            CombatStatus::SignalUnavailable
        );

    }

    #[test]
    fn source_distance_gates_precede_dot_and_counter_uses_full_child_order() {
        let settings = BladeBallAutoSpamSettings::default();
        assert_eq!(dynamic_distance(6.0, 3.0, 1.0, -1.0, 0.0, &settings), 0.0);
        assert!((dynamic_distance(6.0, 1.0, 1.0, -1.0, 0.0, &settings) - 5.8).abs() < 0.00001);
        assert_eq!(settings.spam_threshold.trunc() as i32, 2);
        let now = Instant::now();
        let mut counter = SpamCounter {
            last_decay: now,
            ..Default::default()
        };
        counter.observe(&[1, 0, 2], &[1], now);
        assert_eq!(counter.value, 1);
        counter.increment();
        counter.increment();
        counter.observe(&[1, 0, 2], &[1, 2], now + Duration::from_millis(499));
        assert_eq!(counter.value, 3);
        counter.observe(&[1, 0, 2], &[1, 2], now + Duration::from_millis(500));
        assert_eq!(counter.value, 2);
        counter.observe(&[2, 0, 1], &[1, 2], now + Duration::from_millis(501));
        assert_eq!(counter.value, 0);
    }

    #[test]
    fn zero_divisors_keep_the_source_unordered_fallthrough() {

        let mut settings = BladeBallAutoSpamSettings {
            min_spam_distance_speed_divisor: 0.0,
            ..Default::default()
        };

        assert_eq!(
            dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings),
            0.0
        );

        settings.min_spam_distance_speed_divisor = 6.0;
        settings.max_speed_divisor = 0.0;
        assert!(dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings).is_nan());

    }
}
