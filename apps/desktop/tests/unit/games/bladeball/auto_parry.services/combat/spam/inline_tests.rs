use super::*;
use crate::games::bladeball::auto_parry::reader::{BallSnapshot, reader_types::NearestPlayer};

fn ready_generation(target: &str) -> BallGeneration {

    BallGeneration {
        normal_children: Some(vec![7]),
        spam_ball: Some(BallSnapshot {
            ball: 7,
            real_ball: true,
            target: target.to_string(),
            ball_position: Vec3 { x: 1.0, ..Default::default() },
            ball_velocity: Vec3 { x: 6.0, ..Default::default() },
            ..Default::default()
        }),
        nearest: Some(NearestPlayer {
            character: 8,
            root: 9,
            position: Vec3 { x: 1.0, ..Default::default() },
            pulsed: false,
        }),
        local_player: "local".to_string(),
        singularity_active: Some(false),
        ..Default::default()
    }

}

fn ready_counter(now: Instant) -> SpamCounter {

    SpamCounter { previous: vec![7], last_decay: now, value: 2 }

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
    assert!(
        (dynamic_distance(6.0, 1.0, 1.0, -1.0, 0.0, &settings) - 5.8).abs() < 0.00001
    );
    assert_eq!(settings.spam_threshold.trunc() as i32, 2);
    let now = Instant::now();
    let mut counter = SpamCounter { last_decay: now, ..Default::default() };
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

    let mut settings = BladeBallAutoSpamSettings { min_spam_distance_speed_divisor: 0.0, ..Default::default() };

    assert_eq!(dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings), 0.0);

    settings.min_spam_distance_speed_divisor = 6.0;
    settings.max_speed_divisor = 0.0;
    assert!(dynamic_distance(0.0, 0.0, 0.0, 0.0, 0.0, &settings).is_nan());

}
