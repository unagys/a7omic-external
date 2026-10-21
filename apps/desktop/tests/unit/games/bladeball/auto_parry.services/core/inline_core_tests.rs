use std::time::{Duration, Instant};

use super::*;

fn observation<'a>(target: &'a str, local_player: &'a str) -> BallObservation<'a> {

    BallObservation {
        ball: 0xB411,
        real_ball: true,
        target,
        local_player,
        ball_position: Vec3 { x: 20.0, y: 0.0, z: 0.0 },
        ball_velocity: Vec3 { x: -100.0, y: 0.0, z: 0.0 },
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
fn elapsed_time_does_not_repeat_a_parry_without_a_new_pass() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let sample = observation("local", "local");

    assert!(core.should_parry(sample, 1.0, now));
    core.mark_dispatched(sample, now);
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(999)));
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_secs(1)));

}

#[test]
fn direct_approach_is_not_held_by_an_unclamped_dot_delta() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    sample.ball_position.x = 30.0;
    assert!(core.should_parry(sample, 1.0, now));

    sample.ball_position.x = 50.0;
    assert!(!core.should_parry(sample, 1.0, now));

}

#[test]
fn curve_timestamps_use_complete_milliseconds() {

    let start = Instant::now();
    assert_eq!(
        elapsed_seconds(start + Duration::from_nanos(999_999), Some(start)),
        0.0
    );
    assert_eq!(
        elapsed_seconds(start + Duration::from_nanos(1_999_999), Some(start)),
        0.001
    );

}

#[test]
fn resetting_tracking_does_not_restart_the_random_sequence() {

    let mut core = AutoParryCore::default();
    core.random = super::super::random::Random::seeded(5489);
    assert_eq!(core.random.next().unwrap(), 3_499_211_612);
    core.reset();
    assert_eq!(core.random.next().unwrap(), 581_869_302);

}

#[test]
fn randomized_multiplier_stays_stable_until_a_new_pass() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    core.random = super::super::random::Random::seeded(5489);
    let settings = CoreSettings {
        curve_multiplier: 1.0,
        dot_protection: false,
        stationary_ball_protection: false,
        randomized_curve_multiplier: true,
        min_curve_multiplier: 0.8,
        max_curve_multiplier: 1.2,
    };
    let sample = observation("local", "local");

    let first = core.evaluate(sample, settings, now).curve_multiplier.expect("valid randomized multiplier");
    let second = core
        .evaluate(sample, settings, now + Duration::from_millis(1))
        .curve_multiplier
        .expect("next randomized multiplier");
    assert_eq!(first.to_bits(), second.to_bits());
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
fn fast_return_rearms_after_two_outward_samples() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    assert!(core.should_parry(sample, 1.0, now));
    core.mark_dispatched(sample, now);
    sample.ball_velocity.x = 100.0;
    sample.ball_position.x = 25.0;
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(50)));
    sample.ball_position.x = 30.0;
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(100)));
    sample.ball_velocity.x = -100.0;
    sample.ball_position.x = 25.0;
    assert!(core.should_parry(sample, 1.0, now + Duration::from_millis(150)));

}

#[test]
fn preparry_anticipates_the_next_observed_step_without_poll_jitter() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    sample.ball_position.x = 48.0;
    assert!(!core.should_parry(sample, 1.0, now));
    sample.ball_position.x = 46.0;
    assert!(!core.should_parry(sample, 1.0, now + Duration::from_millis(20)));
    sample.ball_position.x = 44.0;
    assert!(core.should_parry(sample, 1.0, now + Duration::from_millis(40)));

}

fn settings() -> CoreSettings {

    CoreSettings {
        curve_multiplier: 1.0,
        dot_protection: false,
        stationary_ball_protection: false,
        randomized_curve_multiplier: false,
        min_curve_multiplier: 0.8,
        max_curve_multiplier: 1.2,
    }

}

#[test]
fn preparry_rechecks_preserve_cadence_and_reject_stale_or_outbound_motion() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    for (index, distance) in [48.0, 46.0, 44.0].into_iter().enumerate() {

        sample.ball_position.x = distance;
        core.evaluate(sample, settings(), now + Duration::from_millis(index as u64 * 20));

    }
    sample.ball_position.x = 43.9;
    let decision = core.recheck(sample, settings(), now + Duration::from_millis(41));
    assert_eq!(decision.status, CoreDecisionStatus::Ready);
    assert!(decision.preparry);
    assert_eq!(decision.sample_interval_ms, Some(20.0));
    assert_eq!(core.balls[&sample.ball].sample.unwrap().distance, 44.0);
    assert_eq!(
        core.recheck(sample, settings(), now + Duration::from_millis(61))
            .status,
        CoreDecisionStatus::Tracking
    );
    sample.ball_velocity.x = 100.0;
    assert_eq!(
        core.recheck(sample, settings(), now + Duration::from_millis(42))
            .status,
        CoreDecisionStatus::Outbound
    );
    sample.target = "other";
    assert_eq!(
        core.recheck(sample, settings(), now + Duration::from_millis(42))
            .status,
        CoreDecisionStatus::InvalidObservation
    );

}

#[test]
fn a_target_flicker_or_single_outward_sample_cannot_repeat_input() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    core.evaluate(sample, settings(), now);
    core.mark_dispatched(sample, now);
    sample.target = "other";
    sample.ball_position.x = 19.0;
    core.evaluate(sample, settings(), now + Duration::from_millis(10));
    sample.target = "local";
    sample.ball_position.x = 18.0;
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_millis(20))
            .status,
        CoreDecisionStatus::Latched
    );
    sample.ball_velocity.x = 100.0;
    sample.ball_position.x = 19.0;
    core.evaluate(sample, settings(), now + Duration::from_millis(30));
    sample.ball_velocity.x = -100.0;
    sample.ball_position.x = 18.0;
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_millis(40))
            .status,
        CoreDecisionStatus::Latched
    );

}

#[test]
fn another_target_preserves_the_pass_until_a_physical_return() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    core.random = super::super::random::Random::seeded(5489);
    let mut config = settings();
    config.randomized_curve_multiplier = true;
    let mut sample = observation("local", "local");
    let first = core.evaluate(sample, config, now).curve_multiplier;
    core.mark_dispatched(sample, now);
    sample.target = "other";
    sample.ball_velocity.x = 100.0;
    for (index, distance) in [25.0, 30.0].into_iter().enumerate() {

        core.begin_generation();
        sample.ball_position.x = distance;
        core.observe_motion(sample, now + Duration::from_millis((index as u64 + 1) * 50));
        core.finish_generation();
        assert!(core.balls[&sample.ball].dispatched_at.is_some());

    }
    core.begin_generation();
    core.retain_present(&[sample.ball]);
    core.finish_generation();
    assert!(core.balls[&sample.ball].dispatched_at.is_some());
    sample.target = "local";
    sample.ball_velocity.x = -100.0;
    sample.ball_position.x = 25.0;
    let returned = core.evaluate(sample, config, now + Duration::from_millis(150));
    assert_eq!(returned.status, CoreDecisionStatus::Ready);
    assert_ne!(returned.curve_multiplier, first);

}

#[test]
fn preparry_does_not_extrapolate_a_long_gap_or_one_position_jump() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    let mut sample = observation("local", "local");
    sample.ball_position.x = 300.0;
    core.evaluate(sample, settings(), now);
    sample.ball_position.x = 44.0;
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_secs(1))
            .status,
        CoreDecisionStatus::Tracking
    );
    sample.ball_position.x = 43.9;
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_secs(2))
            .status,
        CoreDecisionStatus::Tracking
    );

}

#[test]
fn unavailable_signals_discard_prediction_without_forgetting_a_sent_input() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    core.observe_player(0xC411);
    let sample = observation("local", "local");
    core.evaluate(sample, settings(), now);
    core.mark_dispatched(sample, now);
    core.invalidate_motion();
    assert!(core.balls[&sample.ball].sample.is_none());
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_secs(2))
            .status,
        CoreDecisionStatus::Latched
    );
    core.observe_player(0xC411);
    assert!(core.balls[&sample.ball].dispatched_at.is_some());
    core.observe_player(0xC412);
    assert_eq!(
        core.evaluate(sample, settings(), now + Duration::from_secs(3))
            .status,
        CoreDecisionStatus::Ready
    );

}

#[test]
fn stationary_protection_bypasses_curve_checks_only_at_exact_zero_speed() {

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
    assert_eq!(disabled.status, CoreDecisionStatus::Tracking);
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
    assert_eq!(decision.status, CoreDecisionStatus::Ready);
    assert!(!decision.stationary_ball_bypass);

}

#[test]
fn target_change_keeps_the_shared_smoothed_curve_history() {

    let now = Instant::now();
    let mut core = AutoParryCore::default();
    core.curve.smoothed_angle = 0.42;

    core.begin_generation();
    core.observe_ball(0xB411, "local", "local", now);

    assert_eq!(core.curve.smoothed_angle, 0.42);
    assert_eq!(core.curve.last_low_angle, Some(now));
    assert_eq!(core.curve.other_warp_event, Some(now));
    core.observe_ball(0xB412, "other", "local", now + Duration::from_millis(10));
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
