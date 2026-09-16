#[test]
fn humanizer_is_triangular_and_stable_for_a_generation() {
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings {
        accuracy: 100,
        humanizer_distance_min: -2,
        humanizer_distance_max: 2,
        ..Default::default()
    };
    engine.ensure_generation(&settings, true);
    let first = engine.humanizer_distance;
    engine.ensure_generation(&settings, true);
    assert_eq!(engine.humanizer_distance, first);
    assert!((-2.0..=2.0).contains(&first));
}

#[test]
fn humanizer_never_moves_the_source_trigger_later() {
    assert_eq!(humanizer_offset(-2.0), 0.0);
    assert_eq!(humanizer_offset(2.0), 2.0);
    assert_eq!(humanized_trigger_distance(40.0, -2.0), 40.0);
    assert_eq!(humanized_trigger_distance(40.0, 2.0), 42.0);
    assert_eq!(humanized_trigger_distance(f32::NAN, f32::NAN), 0.0);
}

#[test]
fn latency_lead_accounts_for_ping_frame_and_staleness() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.scheduler.push(4.0);
    latency.compute.push(0.5);
    latency.input.push(0.5);
    let low = latency.required_lead(now, Some(10.0), Some(120.0), 0.0, false);
    let high = latency.required_lead(now, Some(100.0), Some(60.0), 20.0, false);
    assert!(high > low);
    assert!((0.070..=0.090).contains(&low));
    assert!((0.090..=0.170).contains(&high));
}

#[test]
fn low_ping_still_keeps_server_acceptance_headroom() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.scheduler.push(1.0);
    latency.compute.push(0.5);
    latency.input.push(0.5);

    let lead = latency.required_lead(now, Some(14.0), Some(120.0), 0.0, false);

    assert!((0.070..=0.090).contains(&lead));
}

#[test]
fn close_player_clash_adds_bounded_deadline_headroom() {
    let far = close_clash_lead_bonus(Some(24.0), 300.0);
    let close = close_clash_lead_bonus(Some(18.0), 160.0);
    let touching = close_clash_lead_bonus(Some(8.0), 900.0);

    assert_eq!(far, 0.0);
    assert!((0.025..0.040).contains(&close));
    assert!((0.049..=0.050).contains(&touching));
}

#[test]
fn scheduler_tracks_overrun_instead_of_the_poll_interval() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.begin_tick(now, 4.0);
    latency.begin_tick(now + Duration::from_millis(5), 2.0);
    assert!((latency.scheduler.percentile(0.99, 0.0) - 1.0).abs() < 0.1);
}

#[test]
fn missing_ping_uses_the_safe_fallback_after_three_seconds() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    let live = latency.required_lead(now, Some(100.0), Some(60.0), 0.0, false);
    let fallback = latency.required_lead(
        now + Duration::from_millis(3_001),
        None,
        Some(60.0),
        0.0,
        false,
    );
    assert!(fallback <= live);
    assert!((0.070..=0.090).contains(&fallback));
}

#[test]
fn stale_live_observation_keeps_real_server_slack() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.scheduler.push(4.0);
    latency.compute.push(1.0);
    latency.input.push(1.0);

    let fresh = latency.required_lead(now, Some(15.0), Some(60.0), 0.0, false);
    let stale = latency.required_lead(now, Some(15.0), Some(60.0), 40.0, false);

    assert!(fresh >= 0.070);
    assert!(stale > fresh);
    assert!(stale <= 0.170);
}

#[test]
fn lag_ball_staleness_is_projected_without_ignoring_normal_limits() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    let normal = latency.required_lead(now, Some(15.0), Some(60.0), 140.0, false);
    let lag = latency.required_lead(now, Some(15.0), Some(60.0), 140.0, true);
    let mut motion = estimate(
        Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        },
        100.0,
        -5.0,
        0.05,
    );
    motion.span_ms = 100.0;
    motion.observation_age_ms = 140.0;

    assert!((normal - 0.170).abs() < 0.000_1);
    assert!((lag - 0.180).abs() < 0.000_1);
    assert_eq!(stale_observation_limit(motion, true), 180.0);
    assert_eq!(stale_observation_limit(motion, false), 120.0);
}

#[test]
fn lag_ball_uses_the_replication_deadline_before_the_position_catches_up() {
    let now = Instant::now();
    let mut latency = LatencyTracker::default();

    let lead = latency.required_lead(now, Some(15.0), Some(120.0), 0.0, true);

    assert!((lead - 0.105).abs() < 0.000_1);
}

#[test]
fn fast_ball_lead_scales_without_moving_slow_attacks_far_away() {
    let slow = speed_required_lead(0.070, 120.0, false);
    let fast = speed_required_lead(0.070, 300.0, false);
    let extreme = speed_required_lead(0.070, 600.0, false);
    let lag_fast = speed_required_lead(0.105, 300.0, true);

    assert!((slow - 0.070).abs() < 0.000_1);
    assert!((fast - 0.135).abs() < 0.000_1);
    assert!((extreme - 0.170).abs() < 0.000_1);
    assert!((lag_fast - 0.155).abs() < 0.000_1);
}

#[test]
fn target_transition_invalidates_one_snapshot() {
    assert!(ball_snapshot_consistent("local", "local"));
    assert!(!ball_snapshot_consistent("other", "local"));
}

#[test]
fn spawn_contact_waits_for_a_real_attack() {
    assert!(suppress_spawn_contact(false, true, 20.0));
    assert!(!suppress_spawn_contact(true, true, 20.0));
    assert!(!suppress_spawn_contact(false, false, 20.0));
    assert!(!suppress_spawn_contact(false, true, 420.0));
}

#[test]
fn target_contact_radius_stays_near_the_verified_body() {
    assert!((target_contact_radius(4.0, 1.5, Some(15.0), 0.0) - 10.1).abs() < 0.000_1);
    assert!((target_contact_radius(6.0, 1.5, Some(15.0), 0.0) - 12.1).abs() < 0.000_1);
    assert!((target_contact_radius(10.0, 3.0, Some(1_000.0), 260.0) - 23.0).abs() < 0.000_1);
}

#[test]
fn visual_ball_size_cannot_expand_the_collision_deadline() {
    assert_eq!(
        effective_ball_radius(Vec3 {
            x: 20.0,
            y: 20.0,
            z: 20.0,
        }),
        __MAX_BALL_COLLISION_RADIUS
    );
    assert_eq!(
        effective_ball_radius(Vec3 {
            x: 3.0,
            y: 3.0,
            z: 3.0,
        }),
        1.5
    );
}

#[test]
fn target_contact_requires_exact_target_and_body_distance() {
    assert!(target_contact_ready(true, 7.75, 7.75));
    assert!(!target_contact_ready(true, 7.76, 7.75));
    assert!(!target_contact_ready(false, 1.0, 7.75));
    assert!(!target_contact_ready(true, f32::NAN, 7.75));
}

#[test]
fn clash_radius_scales_with_speed_but_stays_bounded() {
    let tuning = AutoParryTuningSettings::default();
    assert_eq!(clash_radius(0.0, Some(0.0)), tuning.clash_minimum_radius);
    assert!(clash_radius(300.0, Some(50.0)) > tuning.clash_minimum_radius);
    assert_eq!(
        clash_radius(10_000.0, Some(500.0)),
        tuning.clash_maximum_radius
    );
}

#[test]
fn body_geometry_rejects_an_expanded_gameplay_hitbox() {
    assert!(valid_collider_size(&Vec3 {
        x: 2.0,
        y: 2.0,
        z: 1.0,
    }));
    assert!(!valid_collider_size(&Vec3 {
        x: 12.0,
        y: 12.0,
        z: 12.0,
    }));
    assert!(!valid_collider_size(&Vec3 {
        x: 30.0,
        y: 30.0,
        z: 30.0,
    }));
}

#[test]
fn more_even_external2_pressure_deadline_is_actionable() {
    let timing = super::super::timing::evaluate(TimingContext {
        hard_lead: 0.070,
        closing_speed: 650.0,
        physical_speed: 650.0,
        acceleration: 0.0,
        observation_age_ms: 80.0,
        replication_interval_ms: 90.0,
        confidence: 0.2,
        derived_speed: 650.0,
        command_speed: 650.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 7.0,
        ping_ms: Some(80.0),
        humanizer_offset_studs: 0.0,
    });
    let between_deadlines = (timing.hard_lead + timing.preferred_lead) * 0.5;

    assert!(timing.preferred_lead > timing.hard_lead);
    assert!(between_deadlines > timing.hard_lead);
    assert!(external2_timing_ready(Some(between_deadlines), timing));
}

#[test]
fn more_even_curve_randomization_never_delays_baseline() {
    assert_eq!(survival_curve_multiplier(0.61), 1.0);
    assert_eq!(survival_curve_multiplier(1.0), 1.0);
    assert_eq!(survival_curve_multiplier(1.46), 1.46);
    assert_eq!(survival_curve_multiplier(f32::NAN), 1.0);
}
use super::*;
