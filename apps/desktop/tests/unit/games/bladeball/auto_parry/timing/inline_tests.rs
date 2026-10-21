use super::*;

fn context() -> TimingContext {

    TimingContext {
        hard_lead: 0.050,
        closing_speed: 150.0,
        physical_speed: 150.0,
        acceleration: 0.0,
        observation_age_ms: 0.0,
        replication_interval_ms: 16.0,
        confidence: 1.0,
        derived_speed: 150.0,
        command_speed: 150.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 7.0,
        ping_ms: Some(15.0),
        humanizer_active: true,
        humanizer_offset_studs: 0.0,
        proximity_lead: 0.0,
    }

}

#[test]
fn stable_motion_uses_the_humanizer_anticipation_window() {

    let envelope = evaluate(context());
    assert!((envelope.context_cushion - humanizer_anticipation).abs() < 0.000_1);
    assert!((envelope.preferred_lead - 0.170).abs() < 0.000_1);
    assert!((envelope.preferred_extra_distance - 18.0).abs() < 0.000_1);
    assert_eq!(envelope.reason, TimingReason::Stable);

}

#[test]
fn synthetic_two_sided_window_matches_the_plan_reference() {

    let window = solve_send_window(
        TimeInterval { low_ms: 110.0, high_ms: 130.0 },
        TimeInterval { low_ms: 20.0, high_ms: 30.0 },
        80.0,
        30.0,
    );

    assert_eq!(window.earliest_ms, Some(30.0));
    assert_eq!(window.latest_ms, Some(80.0));
    assert_eq!(window.state, SendWindowState::Open);

}

#[test]
fn an_impossible_window_is_not_clamped_into_a_fake_action() {

    let window = solve_send_window(
        TimeInterval { low_ms: 40.0, high_ms: 100.0 },
        TimeInterval { low_ms: 5.0, high_ms: 30.0 },
        10.0,
        0.0,
    );

    assert_eq!(window.earliest_ms, Some(85.0));
    assert_eq!(window.latest_ms, Some(10.0));
    assert_eq!(window.state, SendWindowState::WindowEmpty);

}

#[test]
fn a_passed_latest_time_is_a_deadline_miss() {

    let window = solve_send_window(
        TimeInterval { low_ms: 110.0, high_ms: 130.0 },
        TimeInterval { low_ms: 20.0, high_ms: 30.0 },
        80.0,
        81.0,
    );

    assert_eq!(window.state, SendWindowState::DeadlineMissed);

}

#[test]
fn invalid_ranges_remain_explicit() {

    let window = solve_send_window(
        TimeInterval { low_ms: 10.0, high_ms: 5.0 },
        TimeInterval { low_ms: 0.0, high_ms: 1.0 },
        1.0,
        0.0,
    );

    assert_eq!(window.state, SendWindowState::Invalid);
    assert_eq!(window.earliest_ms, None);
    assert_eq!(window.latest_ms, None);

}

#[test]
fn disabled_humanizer_adds_no_distance_cushion() {

    let envelope = evaluate(TimingContext {
        humanizer_active: false,
        humanizer_offset_studs: 20.0,
        ..context()
    });

    assert_eq!(envelope.context_cushion, 0.0);
    assert_eq!(envelope.preferred_extra_distance, 0.0);
    assert_eq!(envelope.preferred_lead, envelope.hard_lead);
    assert_eq!(envelope.humanizer_cushion, 0.0);

}

#[test]
fn refine_humanizer_variation_shrinks_when_motion_is_under_pressure() {

    let stable = evaluate(TimingContext { humanizer_offset_studs: 2.0, ..context() });
    for pressure in [
        TimingContext { clash: true, ..context() },
        TimingContext { lag_ball: true, ..context() },
        TimingContext { observation_age_ms: 100.0, ..context() },
        TimingContext { acceleration: 2_000.0, ..context() },
    ] {

        let result = evaluate(TimingContext { humanizer_offset_studs: 2.0, ..pressure });
        assert!(stable.humanizer_cushion > 0.0);
        assert!(result.humanizer_cushion < stable.humanizer_cushion);
        assert_eq!(result.hard_lead, stable.hard_lead);
        assert!(result.preferred_lead >= result.hard_lead);

    }

}

#[test]
fn humanizer_anticipation_stays_visible_across_moderate_and_fast_returns() {

    for speed in [150.0, 300.0, 600.0] {

        let context = TimingContext {
            hard_lead: 0.070,
            closing_speed: speed,
            physical_speed: speed,
            observation_age_ms: 100.0,
            humanizer_active: false,
            ..context()
        };
        let plain = evaluate(context);
        let human = evaluate(TimingContext {
            humanizer_active: true,
            humanizer_offset_studs: 2.0,
            ..context
        });
        assert!(
            human.preferred_lead >= plain.preferred_lead + 0.030,
            "speed={speed}: {human:?}"
        );
        assert_eq!(human.hard_lead, plain.hard_lead);
        assert!(human.preferred_lead <= max_acceptance_lead);

    }

}

#[test]
fn fast_inbound_return_preserves_more_clearance_within_the_acceptance_cap() {

    let baseline = TimingContext {
        hard_lead: 0.090,
        closing_speed: 180.0,
        physical_speed: 180.0,
        derived_speed: 180.0,
        command_speed: 180.0,
        humanizer_offset_studs: 0.0,
        ..context()
    };
    let slow = evaluate(baseline);
    let fast = evaluate(TimingContext {
        closing_speed: 900.0,
        physical_speed: 900.0,
        derived_speed: 900.0,
        command_speed: 900.0,
        ..baseline
    });

    assert!(fast.preferred_extra_distance > slow.preferred_extra_distance);
    assert!(fast.preferred_lead <= max_acceptance_lead);

}

#[test]
fn faster_inbound_motion_opens_a_farther_bounded_window() {

    let baseline = TimingContext {
        hard_lead: 0.090,
        closing_speed: 500.0,
        physical_speed: 500.0,
        derived_speed: 500.0,
        command_speed: 500.0,
        humanizer_offset_studs: 0.0,
        ..context()
    };
    let medium = evaluate(baseline);
    let fast = evaluate(TimingContext {
        closing_speed: 900.0,
        physical_speed: 900.0,
        derived_speed: 900.0,
        command_speed: 900.0,
        ..baseline
    });

    assert!(fast.preferred_lead >= medium.preferred_lead + 0.020);
    assert!(fast.preferred_extra_distance > medium.preferred_extra_distance);
    assert!(fast.preferred_lead <= 0.230_001);

}

#[test]
fn enabled_humanizer_keeps_a_timing_difference_under_replication_pressure() {

    let context = TimingContext {
        observation_age_ms: 100.0,
        replication_interval_ms: 80.0,
        confidence: 0.0,
        humanizer_active: false,
        ..context()
    };
    let disabled = evaluate(context);
    let enabled = evaluate(TimingContext {
        humanizer_active: true,
        humanizer_offset_studs: 2.0,
        ..context
    });
    assert!(enabled.preferred_lead >= disabled.preferred_lead + 0.005);
    assert!(enabled.humanizer_cushion > 0.0);
    assert_eq!(enabled.hard_lead, disabled.hard_lead);
    assert!(enabled.preferred_lead <= max_acceptance_lead);
    let capped = evaluate(TimingContext {
        hard_lead: 0.270,
        humanizer_active: true,
        humanizer_offset_studs: 20.0,
        ..context
    });
    assert_eq!(capped.preferred_lead, max_acceptance_lead);
    assert_eq!(capped.humanizer_cushion, 0.0);
    assert_eq!(capped.hard_lead, 0.270);

}

#[test]
fn refine_large_humanizer_distance_uses_the_available_early_window() {

    let context = TimingContext {
        hard_lead: 0.070,
        closing_speed: 50.0,
        physical_speed: 50.0,
        acceleration: 0.0,
        observation_age_ms: 1.0,
        replication_interval_ms: 8.0,
        confidence: 1.0,
        derived_speed: 50.0,
        command_speed: 50.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 5.0,
        ping_ms: Some(10.0),
        humanizer_active: true,
        humanizer_offset_studs: 20.0,
        proximity_lead: 0.0,
    };
    let early = evaluate(context);
    let small = evaluate(TimingContext { humanizer_offset_studs: 2.0, ..context });
    assert!(early.humanizer_cushion >= 0.100);
    assert!(early.preferred_lead >= small.preferred_lead + 0.040);
    assert!(early.preferred_lead <= max_acceptance_lead);
    assert_eq!(early.hard_lead, context.hard_lead);
    let pressed = evaluate(TimingContext { clash: true, ..context });
    assert!(pressed.humanizer_cushion > 0.0);
    assert!(pressed.humanizer_cushion < early.humanizer_cushion);
    assert!(pressed.preferred_lead <= max_acceptance_lead);

}

#[test]
fn extreme_motion_and_clash_move_the_preferred_window_earlier() {

    let fast = evaluate(TimingContext { closing_speed: 650.0, physical_speed: 650.0, ..context() });
    let clash = evaluate(TimingContext { clash: true, ..context() });
    let plain_clash = evaluate(TimingContext { clash: true, humanizer_active: false, ..context() });
    assert_eq!(fast.pressure, 1.0);
    assert_eq!(clash.pressure, 1.0);
    assert!(fast.preferred_extra_distance > 15.0);
    assert!(clash.preferred_lead > plain_clash.preferred_lead);
    assert!(
        (plain_clash.preferred_lead - plain_clash.hard_lead - max_pressure_cushion).abs()
            < 0.000_1
    );
    assert!(fast.preferred_lead > fast.hard_lead);
    assert!(clash.preferred_lead > clash.hard_lead);
    assert_eq!(fast.reason, TimingReason::Fast);
    assert_eq!(clash.reason, TimingReason::Clash);

}

#[test]
fn fast_motion_does_not_replace_the_measured_latency_deadline() {

    let stable = evaluate(context());
    let fast = evaluate(TimingContext {
        closing_speed: 323.0,
        physical_speed: 323.0,
        derived_speed: 323.0,
        command_speed: 323.0,
        ..context()
    });

    assert_eq!(stable.hard_lead, 0.050);
    assert_eq!(fast.hard_lead, stable.hard_lead);
    assert!(fast.fast_safety_lead > fast.hard_lead);
    assert!(fast.preferred_lead + 0.000_001 >= stable.preferred_lead);
    assert!(fast.preferred_extra_distance > stable.preferred_extra_distance);

}

#[test]
fn signed_humanizer_offset_moves_the_lead_both_ways() {

    let neutral = evaluate(TimingContext { closing_speed: 100.0, physical_speed: 100.0, ..context() });
    let close = evaluate(TimingContext {
        closing_speed: 100.0,
        physical_speed: 100.0,
        humanizer_offset_studs: -2.0,
        ..context()
    });
    let early = evaluate(TimingContext {
        closing_speed: 100.0,
        physical_speed: 100.0,
        humanizer_offset_studs: 2.0,
        ..context()
    });
    assert!(close.preferred_extra_distance < neutral.preferred_extra_distance);
    assert!(close.preferred_lead < neutral.preferred_lead);
    assert!(close.preferred_lead >= close.hard_lead + min_humanizer_anticipation);
    assert!((early.preferred_extra_distance - 14.0).abs() < 0.000_1);
    assert!((early.preferred_lead - 0.190).abs() < 0.000_1);

}

#[test]
fn requested_timing_spread_reports_why_it_collapsed() {

    let stable = evaluate(context());
    assert_eq!(stable.humanizer_clamp_reason, "none");
    assert!(stable.humanizer_requested >= stable.humanizer_cushion);
    let capped = evaluate(TimingContext { hard_lead: 0.270, humanizer_offset_studs: 20.0, ..context() });
    assert_eq!(capped.humanizer_clamp_reason, "acceptance_cap");
    assert!(capped.humanizer_requested > capped.humanizer_cushion);
    let pressed = evaluate(TimingContext { clash: true, ..context() });
    assert_eq!(pressed.humanizer_clamp_reason, "pressure");
    assert!(pressed.humanizer_requested > pressed.humanizer_cushion);

}

#[test]
fn fast_return_cannot_spend_the_whole_acceptance_window_on_humanizer() {

    let fast = evaluate(TimingContext {
        hard_lead: 0.134,
        closing_speed: 427.0,
        physical_speed: 427.0,
        derived_speed: 427.0,
        command_speed: 427.0,
        humanizer_offset_studs: 20.0,
        ..context()
    });
    let slow = evaluate(TimingContext {
        hard_lead: 0.134,
        closing_speed: 250.0,
        physical_speed: 250.0,
        derived_speed: 250.0,
        command_speed: 250.0,
        humanizer_offset_studs: 20.0,
        ..context()
    });
    let middle = evaluate(TimingContext {
        hard_lead: 0.134,
        closing_speed: 427.0,
        physical_speed: 427.0,
        derived_speed: 427.0,
        command_speed: 427.0,
        humanizer_offset_studs: 0.0,
        ..context()
    });
    let close = evaluate(TimingContext {
        hard_lead: 0.134,
        closing_speed: 427.0,
        physical_speed: 427.0,
        derived_speed: 427.0,
        command_speed: 427.0,
        humanizer_offset_studs: -20.0,
        ..context()
    });
    assert!(fast.preferred_lead <= 0.205_001);
    assert!(fast.preferred_lead >= fast.hard_lead);
    assert!(slow.preferred_lead > fast.preferred_lead);
    assert!(fast.preferred_lead > middle.preferred_lead);
    assert!(middle.preferred_lead > close.preferred_lead);
    assert!(fast.preferred_lead - close.preferred_lead >= 0.025);

}

#[test]
fn nearby_opponent_moves_the_bounded_fast_window_earlier() {

    let baseline = TimingContext {
        hard_lead: 0.100,
        closing_speed: 250.0,
        physical_speed: 650.0,
        derived_speed: 250.0,
        command_speed: 650.0,
        ..context()
    };
    let normal = evaluate(baseline);
    let nearby = evaluate(TimingContext { hard_lead: 0.125, proximity_lead: 0.025, ..baseline });

    assert!(nearby.preferred_lead > normal.preferred_lead);
    assert!(nearby.preferred_lead <= 0.215_001);

}

#[test]
fn stale_uncertain_motion_moves_the_preferred_window_earlier() {

    let context = TimingContext { humanizer_active: false, ..context() };
    let stable = evaluate(context);
    let uncertain = evaluate(TimingContext {
        observation_age_ms: 70.0,
        replication_interval_ms: 90.0,
        confidence: 0.0,
        ..context
    });
    assert!(uncertain.pressure > stable.pressure);
    assert!(uncertain.preferred_lead > stable.preferred_lead);
    assert!(uncertain.preferred_extra_distance > stable.preferred_extra_distance);
    assert_eq!(uncertain.reason, TimingReason::Replication);

}

#[test]
fn slow_ball_humanizer_uses_the_bounded_early_window() {

    let baseline = evaluate(TimingContext {
        closing_speed: 40.0,
        physical_speed: 40.0,
        derived_speed: 40.0,
        command_speed: 40.0,
        ..context()
    });
    let early = evaluate(TimingContext {
        closing_speed: 40.0,
        physical_speed: 40.0,
        derived_speed: 40.0,
        command_speed: 40.0,
        humanizer_offset_studs: 20.0,
        ..context()
    });

    assert!(early.preferred_lead > baseline.preferred_lead);
    assert!(early.preferred_lead - baseline.preferred_lead >= 0.100);
    assert!(early.preferred_lead <= max_acceptance_lead);

}

#[test]
fn fast_safety_lead_adds_only_a_bounded_panic_window() {

    assert_eq!(fast_safety_lead(0.070, 150.0), 0.0);
    assert!((fast_safety_lead(0.070, 650.0) - 0.100).abs() < 0.000_1);
    assert!((fast_safety_lead(0.240, 10_000.0) - 0.270).abs() < 0.000_1);

}

#[test]
fn confirmed_return_moves_candidate64_dispatch_earlier() {

    let envelope = evaluate(TimingContext {
        hard_lead: 0.191,
        closing_speed: 126.0,
        physical_speed: 126.0,
        acceleration: 0.0,
        observation_age_ms: 0.0,
        replication_interval_ms: 40.0,
        confidence: 0.4,
        derived_speed: 126.0,
        command_speed: 126.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 7.0,
        ping_ms: Some(50.0),
        humanizer_active: true,
        humanizer_offset_studs: 1.34,
        proximity_lead: 0.0,
    });

    assert!((0.209..=max_acceptance_lead).contains(&envelope.preferred_lead));
    assert_eq!(envelope.hard_lead, 0.191);
    assert!(envelope.humanizer_cushion > 0.010);

}

#[test]
fn stationary_radius_is_bounded_and_near_body() {

    assert!((stationary_contact_radius(7.0, Some(15.0), 0.0) - 11.6).abs() < 0.000_1);
    assert_eq!(stationary_contact_radius(7.0, Some(1_000.0), 260.0), 17.0);

}

#[test]
fn non_finite_inputs_remain_finite() {

    let envelope = evaluate(TimingContext {
        hard_lead: f32::NAN,
        closing_speed: f32::INFINITY,
        acceleration: f32::NEG_INFINITY,
        confidence: f32::NAN,
        ping_ms: Some(f32::NAN),
        ..context()
    });
    assert!(envelope.hard_lead.is_finite());
    assert!(envelope.preferred_lead.is_finite());
    assert!(envelope.stationary_contact_radius.is_finite());

}
