use std::time::{Duration, Instant};

use super::super::binding::BindingGate;
use super::*;

fn observation<'a>(target: &'a str, local_player: &'a str) -> BallObservation<'a> {
    BallObservation {
        ball: 0xB411,
        real_ball: true,
        target,
        local_player,
        ball_position: Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        },
        ball_velocity: Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        },
        player_position: Vec3::default(),
        ping_ms: 50.0,
    }
}

#[test]
fn strict_real_ball_and_local_target_enter_the_recovered_distance_window() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();

    assert!((parry_distance(100.0, 50.0, 1.0) - 43.744_67).abs() < 0.001);
    assert!(core.should_parry(observation("local", "local"), 1.0, now));

    let mut fake = observation("local", "local");
    fake.real_ball = false;
    assert!(!core.should_parry(fake, 1.0, now));
    assert!(!core.should_parry(observation("other", "local"), 1.0, now));

    let mut outbound = observation("local", "local");
    outbound.ball_velocity.x = 100.0;
    assert!(!core.should_parry(outbound, 1.0, now));
}

#[test]
fn dispatched_ball_stays_latched_until_the_one_second_rearm() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let sample = observation("local", "local");

    assert!(core.should_parry(sample, 1.0, now));
    core.mark_dispatched(sample, now);
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(999)));
    assert!(core.should_parry(sample, 1.0, now + Duration::from_secs(1)));

    let mut binding = BindingGate::default();
    assert!(binding.update_toggle(true, now));
    assert!(binding.update_toggle(false, now + Duration::from_millis(1)));
    assert!(binding.update_toggle(true, now + Duration::from_millis(149)));
    assert!(binding.update_toggle(false, now + Duration::from_millis(149)));
    assert!(!binding.update_toggle(true, now + Duration::from_millis(150)));
}

#[test]
fn randomized_multiplier_resamples_each_candidate_evaluation() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let settings = CoreSettings {
        curve_multiplier: 1.0,
        dot_protection: false,
        stationary_ball_protection: false,
        randomized_curve_multiplier: true,
        min_curve_multiplier: 0.8,
        max_curve_multiplier: 1.2,
    };
    let sample = observation("local", "local");

    let first = core
        .evaluate(sample, settings, now)
        .curve_multiplier
        .expect("valid randomized multiplier");
    let second = core
        .evaluate(sample, settings, now + Duration::from_millis(1))
        .curve_multiplier
        .expect("next randomized multiplier");
    assert_ne!(first.to_bits(), second.to_bits());
    assert!((0.8..=1.2).contains(&first));
    assert!((0.8..=1.2).contains(&second));

    let mut next_ball = sample;
    next_ball.ball += 1;
    let next = core
        .evaluate(next_ball, settings, now + Duration::from_millis(2))
        .curve_multiplier
        .expect("next generation multiplier");
    assert!((0.8..=1.2).contains(&next));
    assert_ne!(first.to_bits(), next.to_bits());
}

#[test]
fn exact_zero_target_uses_stationary_ball_protection() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    sample.ball_velocity = Vec3::default();
    let mut settings = CoreSettings {
        curve_multiplier: 1.0,
        dot_protection: false,
        stationary_ball_protection: false,
        randomized_curve_multiplier: false,
        min_curve_multiplier: 1.0,
        max_curve_multiplier: 1.0,
    };

    let disabled = core.evaluate(sample, settings, now);
    assert_eq!(disabled.status, CoreDecisionStatus::Outbound);
    assert!(!disabled.stationary_ball_bypass);

    settings.stationary_ball_protection = true;
    let enabled = core.evaluate(sample, settings, now + Duration::from_millis(1));
    assert_eq!(enabled.status, CoreDecisionStatus::Ready);
    assert!(enabled.stationary_ball_bypass);
    assert!(!enabled.curve_rejected);
}

#[test]
fn nonzero_sub_epsilon_speed_does_not_use_stationary_ball_protection() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    sample.ball_velocity.x = -0.000_000_5;
    let settings = CoreSettings {
        curve_multiplier: 1.0,
        dot_protection: false,
        stationary_ball_protection: true,
        randomized_curve_multiplier: false,
        min_curve_multiplier: 1.0,
        max_curve_multiplier: 1.0,
    };

    let decision = core.evaluate(sample, settings, now);
    assert_eq!(decision.status, CoreDecisionStatus::Outbound);
    assert!(!decision.stationary_ball_bypass);
}

#[test]
fn target_change_keeps_the_shared_smoothed_curve_history() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    core.curve.smoothed_angle = 0.42;

    core.begin_generation();
    core.observe_ball(0xB411, "local", now);

    assert_eq!(core.curve.smoothed_angle, 0.42);
    assert_eq!(core.curve.last_low_angle, Some(now));
    assert_eq!(core.curve.other_warp_event, Some(now));
}

#[test]
fn dispatch_latch_and_pruning_stay_scoped_to_each_ball() {
    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let first = observation("local", "local");
    let mut second = first;
    second.ball += 1;

    core.begin_generation();
    assert!(core.should_parry(first, 1.0, now));
    assert!(core.should_parry(second, 1.0, now));
    core.finish_generation();

    core.mark_dispatched(first, now);
    assert!(!core.should_parry(first, 1.0, now));
    assert!(core.should_parry(second, 1.0, now));

    core.begin_generation();
    assert!(core.should_parry(second, 1.0, now));
    core.finish_generation();
    assert!(!core.balls.contains_key(&first.ball));
    assert!(core.balls.contains_key(&second.ball));
}
