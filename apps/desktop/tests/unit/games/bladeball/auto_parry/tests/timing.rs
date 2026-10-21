#[test]
fn humanizer_is_stable_for_a_generation() {

    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings {
        accuracy: 1.050_707,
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
fn multiplier_range_samples_once_per_pass_and_supports_equal_endpoints() {

    let mut engine = AutoParryEngine { humanizer_rng_state: 1, ..Default::default() };
    let settings = AutoParrySettings {
        multiplier_timing: true,
        randomized_accuracy_min: 0.8,
        randomized_accuracy_max: 1.2,
        ..Default::default()
    };
    engine.ensure_generation(&settings, true);
    let first = engine.humanizer_multiplier.unwrap();
    assert!((0.8..=1.2).contains(&first));
    engine.ensure_generation(&settings, true);
    assert_eq!(engine.humanizer_multiplier, Some(first));
    engine.reset_generation();
    engine.ensure_generation(&settings, true);
    assert_ne!(engine.humanizer_multiplier, Some(first));

    engine.reset_generation();
    let fixed = AutoParrySettings {
        randomized_accuracy_min: 1.125,
        randomized_accuracy_max: 1.125,
        ..settings
    };
    engine.ensure_generation(&fixed, true);
    assert_eq!(engine.humanizer_multiplier, Some(1.125));

}

#[test]
fn humanized_primary_hold_varies_only_outside_deadline_pressure() {

    for (minimum, maximum) in [(4, 14), (14, 4)] {

        let settings = AutoParrySettings {
            humanizer_distance_min: minimum,
            humanizer_distance_max: maximum,
            ..Default::default()
        };
        let now = Instant::now();
        for (humanizer, count, forced, slack) in [
            (true, 1, false, 100.0),
            (false, 1, false, 100.0),
            (true, 2, false, 100.0),
            (true, 1, true, 100.0),
            (true, 1, false, 20.0),
        ] {

            let mut holds = Vec::new();
            for distance in [4.0, 9.0, 14.0] {

                let mut engine = AutoParryEngine {
                    pass_generation: 1,
                    humanizer_distance: distance,
                    ..Default::default()
                };
                let mut input = FakeInput::default();
                let activity = FeatureActivity {
                    input_allowed: true,
                    external2_mode: true,
                    humanizer,
                    ..Default::default()
                };
                engine.dispatch_ready(
                    BallTelemetryDto {
                        pass_generation: 1,
                        active_ball_count: count,
                        deadline_forced: forced,
                        deadline_remaining_ms: Some(slack),
                        ..Default::default()
                    },
                    &settings,
                    activity,
                    &mut input,
                    now,
                );
                let Some(InputPress::Hold(hold)) = input.last_press else {
                    panic!("missing primary hold")
                };
                assert!((primary_hold..=primary_hold + Duration::from_millis(16)).contains(&hold));
                holds.push(hold);

            }
            if humanizer && count == 1 && !forced && slack > 40.0 {
                assert!(holds.windows(2).all(|pair| pair[1] > pair[0]));
            } else {
                assert_eq!(holds, [primary_hold; 3]);
            }

        }

    }

}

#[test]
fn higher_multiplier_requests_an_earlier_parry_within_the_timing_window() {

    let timing = super::super::timing::evaluate(TimingContext {
        hard_lead: 0.070,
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
        humanizer_active: false,
        humanizer_offset_studs: 0.0,
        proximity_lead: 0.0,
    });
    let low = multiplier_deadline(timing, 0.8);
    let high = multiplier_deadline(timing, 1.2);
    assert!(high > low);
    assert_eq!(multiplier_deadline(timing, 0.5), timing.hard_lead);
    assert_eq!(multiplier_deadline(timing, 2.0), timing.acceptance_lead);

}

#[test]
fn multiplier_distance_is_stable_per_pass_and_keeps_curve_rng_separate() {

    let mut engine = AutoParryEngine { humanizer_rng_state: 1, rng_state: 99, ..Default::default() };
    let settings = AutoParrySettings {
        multiplier_timing: true,
        randomized_accuracy_min: 0.85,
        randomized_accuracy_max: 1.95,
        humanizer_distance_min: 4,
        humanizer_distance_max: 14,
        ..Default::default()
    };
    let mut distances = std::collections::BTreeSet::new();
    let mut multipliers = std::collections::BTreeSet::new();
    for _ in 0..256 {

        engine.reset_generation();
        engine.ensure_generation(&settings, true);
        let sample = (engine.humanizer_multiplier.unwrap(), engine.humanizer_distance);
        let rng = engine.humanizer_rng_state;
        assert!((0.85..=1.95).contains(&sample.0));
        assert!((4.0..=14.0).contains(&sample.1));
        for _ in 0..8 {

            engine.ensure_generation(&settings, true);
            assert_eq!((engine.humanizer_multiplier.unwrap(), engine.humanizer_distance), sample);
            assert_eq!(engine.humanizer_rng_state, rng);
            assert_eq!(engine.rng_state, 99);

        }
        distances.insert((sample.1 * 10.0) as i32);
        multipliers.insert((sample.0 * 100.0) as i32);

    }
    assert!(distances.len() > 60, "distances={}", distances.len());
    assert!(multipliers.len() > 60, "multipliers={}", multipliers.len());

}

#[test]
fn humanizer_window_uses_live_ping_and_stays_inside_the_acceptance_budget() {

    let now = Instant::now();
    for speed in [10.0, 100.0, 800.0] {

        let mut previous = 0.0;
        for ping in [10.0, 80.0, 180.0, 300.0] {

            let mut latency = LatencyTracker::default();
            latency.observe_ping(now, Some(ping));
            let hard_lead = latency.required_lead(now, Some(ping), Some(120.0), 0.0, false);
            let timing = super::super::timing::evaluate(TimingContext {
                hard_lead,
                closing_speed: speed,
                physical_speed: speed,
                acceleration: 0.0,
                observation_age_ms: 0.0,
                replication_interval_ms: 16.0,
                confidence: 1.0,
                derived_speed: speed,
                command_speed: speed,
                lag_ball: false,
                clash: false,
                geometry_radius: 7.0,
                ping_ms: Some(ping),
                humanizer_active: false,
                humanizer_offset_studs: 0.0,
                proximity_lead: 0.0,
            });
            let selected = humanizer_deadline(timing, 1.125, 9.0, speed);
            assert!(selected >= previous, "speed={speed}, ping={ping}");
            previous = selected;
            let mut windows = std::collections::BTreeSet::new();
            for index in 0..128 {

                let multiplier = 0.85 + 1.10 * index as f32 / 127.0;
                let deadline = humanizer_deadline(timing, multiplier, 14.0, speed);
                assert!(deadline >= hard_lead && deadline <= timing.acceptance_lead);
                assert!(deadline >= multiplier_deadline(timing, multiplier));
                windows.insert((deadline * 1_000_000.0) as i32);

            }
            assert!(windows.len() > 100, "variation collapsed: speed={speed}, ping={ping}");
            assert_eq!(humanizer_deadline(timing, 1.125, 0.0, speed), multiplier_deadline(timing, 1.125));

        }

    }

}

#[test]
fn multiplier_distance_advances_real_intents_in_both_motion_paths() {

    let now = Instant::now();
    for measured in [false, true] {

        let mut furthest = [[0.0_f32; 2]; 2];
        for (ping_index, ping) in [15.0, 200.0].into_iter().enumerate() {

            for step in 0..160 {

                let distance = 8.0 + step as f32 * 0.25;
                let mut ready = [false; 2];
                for (index, offset) in [0, 14].into_iter().enumerate() {

                    let (process, mut engine) = generation::return_fixture(now, distance, 1, 1.0);
                    engine.motion.reset();
                    engine.reset_generation();
                    engine.pass_phase = PassPhase::Armed;
                    engine.contact_armed = true;
                    if measured {
                        for age in [32, 16] {
                            engine.motion.push(
                                0x7000,
                                Vec3 { x: distance + age as f32 * 0.1, y: 0.0, z: 0.0 },
                                Vec3::default(),
                                Vec3 { x: -100.0, y: 0.0, z: 0.0 },
                                now - Duration::from_millis(age),
                            );
                        }
                    }
                    let settings = AutoParrySettings {
                        multiplier_timing: true,
                        randomized_accuracy_min: 1.125,
                        randomized_accuracy_max: 1.125,
                        humanizer_distance_min: offset,
                        humanizer_distance_max: offset,
                        ..Default::default()
                    };
                    let activity = FeatureActivity {
                        auto_parry: true,
                        humanizer: true,
                        external2_mode: true,
                        input_allowed: true,
                        ..Default::default()
                    };
                    let telemetry = engine
                        .evaluate(&process, 0x1000, 0x2000, Some(ping), Some(480.0), &settings, activity, 2.0, now)
                        .unwrap();
                    assert_eq!(telemetry.humanizer_offset_studs, Some(offset as f32));
                    ready[index] = engine.has_intent();
                    if ready[index] {

                        furthest[ping_index][index] = distance;
                        let mut input = FakeInput::default();
                        engine.dispatch_ready(telemetry.clone(), &settings, activity, &mut input, now);
                        engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
                        assert_eq!(input.parries, 1);

                    }

                }
                assert!(!ready[0] || ready[1], "measured={measured}, ping={ping}, distance={distance}");

            }
            assert!(furthest[ping_index][1] > furthest[ping_index][0] + 1.0, "measured={measured}, furthest={furthest:?}");

        }
        assert!(furthest[1][1] > furthest[0][1], "ping had no effect: measured={measured}, furthest={furthest:?}");

    }

}

#[test]
fn disabled_multiplier_humanizer_keeps_manual_accuracy_without_distance() {

    let settings = AutoParrySettings {
        multiplier_timing: true,
        accuracy: 1.125,
        humanizer_distance_min: 14,
        humanizer_distance_max: 14,
        ..Default::default()
    };
    let mut engine = AutoParryEngine { humanizer_rng_state: 1, ..Default::default() };
    engine.ensure_generation(&settings, false);
    assert_eq!(engine.humanizer_multiplier, Some(1.125));
    assert_eq!(engine.humanizer_distance, 0.0);
    assert_eq!(engine.humanizer_rng_state, 1);

}

#[test]
fn humanizer_uses_the_full_selected_distance_range() {

    let mut engine = AutoParryEngine { rng_state: 1, ..Default::default() };
    let settings = AutoParrySettings {
        humanizer_distance_min: -20,
        humanizer_distance_max: 20,
        ..Default::default()
    };
    let mut minimum = 20.0_f32;
    let mut maximum = -20.0_f32;
    let mut sum = 0.0_f32;
    for _ in 0..256 {

        engine.reset_generation();
        engine.ensure_generation(&settings, true);
        minimum = minimum.min(engine.humanizer_distance);
        maximum = maximum.max(engine.humanizer_distance);
        sum += engine.humanizer_distance;

    }
    assert!(minimum < -18.0, "minimum={minimum}");
    assert!(maximum > 18.0, "maximum={maximum}");
    assert!((-3.0..3.0).contains(&(sum / 256.0)), "mean={}", sum / 256.0);

}

#[test]
fn lower_game_fps_increases_the_input_lead() {

    let now = Instant::now();
    let tuning = AutoParryTuningSettings { minimum_lead_ms: 35.0, ..Default::default() };
    let fast = super::super::latency::LatencyTracker::default().required_lead_with_tuning(
        now,
        Some(15.0),
        Some(240.0),
        0.0,
        false,
        &tuning,
    );
    let slow = super::super::latency::LatencyTracker::default().required_lead_with_tuning(
        now,
        Some(15.0),
        Some(60.0),
        0.0,
        false,
        &tuning,
    );
    assert!(slow > fast + 0.010, "fast={fast}, slow={slow}");
    let mut default_fast_tracker = super::super::latency::LatencyTracker::default();
    let default_fast = default_fast_tracker.required_lead(now, Some(15.0), Some(240.0), 0.0, false);
    let mut default_slow_tracker = super::super::latency::LatencyTracker::default();
    let default_slow = default_slow_tracker.required_lead(now, Some(15.0), Some(60.0), 0.0, false);
    assert!(default_slow > default_fast + 0.016);
    assert_eq!(default_fast_tracker.last_floor_ms, Some(70.0));
    assert!((default_slow_tracker.last_floor_ms.unwrap() - 86.666_67).abs() < 0.001);
    assert!(default_fast_tracker.last_raw_lead_ms.unwrap() < 70.0);
    assert!(
        default_slow_tracker.last_raw_lead_ms.unwrap()
            < default_slow_tracker.last_floor_ms.unwrap()
    );

}

#[test]
fn negative_half_of_randomness_still_changes_the_parry_margin() {

    let mut engine = AutoParryEngine { rng_state: 1, ..Default::default() };
    let settings = AutoParrySettings {
        humanizer_distance_min: -20,
        humanizer_distance_max: 20,
        ..Default::default()
    };

    engine.ensure_generation(&settings, true);

    assert!(engine.humanizer_distance < 0.0);
    let context = TimingContext {
        hard_lead: 0.070,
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
    };
    let neutral = super::super::timing::evaluate(context);
    let later =
        super::super::timing::evaluate(TimingContext { humanizer_offset_studs: engine.humanizer_distance, ..context });
    assert!(later.preferred_lead < neutral.preferred_lead);
    assert!(later.preferred_lead >= later.hard_lead + 0.040);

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
fn humanizer_cannot_bypass_a_known_timing_deadline() {

    assert!(!humanizer_source_ready(true, false, true, false));
    assert!(humanizer_source_ready(true, true, false, false));
    assert!(!humanizer_source_ready(true, true, true, false));
    assert!(humanizer_source_ready(true, true, true, true));
    assert!(!humanizer_source_ready(false, true, true, true));

}

#[test]
fn refine_humanizer_changes_the_actual_external2_deadline() {

    let context = TimingContext {
        hard_lead: 0.070,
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
        humanizer_offset_studs: 0.25,
        proximity_lead: 0.0,
    };
    let later = super::super::timing::evaluate(context);
    let early = super::super::timing::evaluate(TimingContext { humanizer_offset_studs: 2.0, ..context });
    for accuracy in [1.0, 1.25, 2.0] {

        let first = accuracy_deadline(later, accuracy);
        let second = accuracy_deadline(early, accuracy);
        assert!(second > first, "accuracy {accuracy}: {first} == {second}");
        assert!(second - first <= 0.030);
        let between = (first + second) * 0.5;
        assert!(!external2_timing_ready(Some(between), later, accuracy));
        assert!(external2_timing_ready(Some(between), early, accuracy));

    }

}

#[test]
fn refine_humanizer_changes_real_intents_in_both_motion_paths() {

    let now = Instant::now();
    for external2_mode in [false, true] {
        for measured in [false, true] {

            let mut earlier = 0;
            let mut furthest = [0.0_f32; 3];
            for step in 0..100 {

                let distance = 8.0 + step as f32 * 0.25;
                let mut ready = [false; 3];
                for (index, offset) in [-20, 0, 20].into_iter().enumerate() {

                    let (process, mut engine) = generation::return_fixture(now, distance, 1, 1.0);
                    engine.motion.reset();
                    engine.reset_generation();
                    engine.pass_phase = PassPhase::Armed;
                    engine.contact_armed = true;
                    if measured {
                        for age in [32, 16] {
                            engine.motion.push(
                                0x7000,
                                Vec3 { x: distance + age as f32 * 0.1, y: 0.0, z: 0.0 },
                                Vec3::default(),
                                Vec3 { x: -100.0, y: 0.0, z: 0.0 },
                                now - Duration::from_millis(age),
                            );
                        }
                    }
                    let settings = AutoParrySettings {
                        accuracy: 1.0,
                        humanizer_distance_min: offset,
                        humanizer_distance_max: offset,
                        ..Default::default()
                    };
                    let activity = FeatureActivity {
                        auto_parry: true,
                        humanizer: true,
                        external2_mode,
                        input_allowed: true,
                        ..Default::default()
                    };
                    let telemetry = engine
                        .evaluate(&process, 0x1000, 0x2000, Some(15.0), Some(480.0), &settings, activity, 2.0, now)
                        .unwrap();
                    assert_eq!(
                        telemetry.humanizer_offset_studs,
                        Some(offset as f32),
                        "mode={external2_mode}, measured={measured}, distance={distance}"
                    );
                    ready[index] = engine.has_intent();
                    if ready[index] {

                        furthest[index] = distance;
                        let mut input = FakeInput::default();
                        engine.dispatch_ready(telemetry.clone(), &settings, activity, &mut input, now);
                        engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
                        assert_eq!(input.parries, 1);

                    }

                }
                assert!(
                    (!ready[0] || ready[1]) && (!ready[1] || ready[2]),
                    "mode={external2_mode}, measured={measured}, distance={distance}"
                );
                earlier += usize::from(!ready[1] && ready[2]);

            }
            assert!(
                furthest[1] >= furthest[0] && furthest[2] >= furthest[1] + 5.0,
                "large offset stayed too close: mode={external2_mode}, measured={measured}, furthest={furthest:?}"
            );
            assert!(
                earlier > 0,
                "humanizer had no effect: mode={external2_mode}, measured={measured}"
            );

        }
    }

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
    assert!((0.069..=0.071).contains(&low), "low={low}");
    assert!((0.135..=0.138).contains(&high), "high={high}");

}

#[test]
fn low_ping_still_keeps_server_acceptance_headroom() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.scheduler.push(1.0);
    latency.compute.push(0.5);
    latency.input.push(0.5);

    let lead = latency.required_lead(now, Some(14.0), Some(120.0), 0.0, false);

    assert!((0.069..=0.071).contains(&lead), "lead={lead}");

}

#[test]
fn measured_input_latency_is_not_replaced_by_a_fixed_hundred_twenty_ms_reserve() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    latency.scheduler.push(1.0);
    latency.compute.push(0.5);
    latency.input.push(4.7);

    let lead = latency.required_lead(now, Some(14.0), Some(120.0), 0.0, false);

    assert!((0.070..=0.100).contains(&lead), "lead={lead}");

}

#[test]
fn input_reserve_does_not_release_an_unconfirmed_physical_turn() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();

    let lead = latency.turn_guard_lead_with_tuning(now, Some(14.0), Some(120.0), &AutoParryTuningSettings::default());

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
fn responsive_lead_grows_with_speed_and_proximity_but_stays_bounded() {

    let tuning = AutoParryTuningSettings::default();
    let slow = responsive_lead_bonus_with_tuning(120.0, None, &tuning);
    let fast = responsive_lead_bonus_with_tuning(700.0, None, &tuning);
    let close = responsive_lead_bonus_with_tuning(700.0, Some(12.0), &tuning);
    let capped = responsive_lead_bonus_with_tuning(5_000.0, Some(0.0), &tuning);

    assert_eq!(slow, 0.0);
    assert!(fast > 0.025);
    assert!(close > fast);
    assert!(capped <= 0.060);
    assert_eq!(
        responsive_lead_bonus_with_tuning(f32::NAN, None, &tuning),
        0.0
    );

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
    let fallback = latency.required_lead(now + Duration::from_millis(3_001), None, Some(60.0), 0.0, false);
    assert!(fallback <= live);
    assert!((0.101..=0.104).contains(&fallback), "fallback={fallback}");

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

    assert!((fresh - 0.086_666_67).abs() < 0.000_1, "fresh={fresh}");
    assert!(stale > fresh);
    assert!((stale - 0.126_666_67).abs() < 0.000_1, "stale={stale}");

}

#[test]
fn lag_ball_staleness_is_projected_without_ignoring_normal_limits() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();
    let normal = latency.required_lead(now, Some(15.0), Some(60.0), 140.0, false);
    let lag = latency.required_lead(now, Some(15.0), Some(60.0), 140.0, true);
    let mut motion = estimate(Vec3 { x: -100.0, y: 0.0, z: 0.0 }, 100.0, -5.0, 0.05);
    motion.span_ms = 100.0;
    motion.observation_age_ms = 140.0;

    assert!((normal - 0.206_666_67).abs() < 0.000_1, "normal={normal}");
    assert!((lag - 0.250).abs() < 0.000_1, "lag={lag}");
    assert_eq!(stale_observation_limit(motion, true), 180.0);
    assert_eq!(stale_observation_limit(motion, false), 120.0);

}

#[test]
fn lag_ball_uses_the_replication_deadline_before_the_position_catches_up() {

    let now = Instant::now();
    let mut latency = LatencyTracker::default();

    let lead = latency.required_lead(now, Some(15.0), Some(120.0), 0.0, true);

    assert!((lead - 0.105).abs() < 0.000_1, "lead={lead}");

}

#[test]
fn fast_ball_lead_scales_without_moving_slow_attacks_far_away() {

    let slow = speed_required_lead(0.070, 120.0, false);
    let fast = speed_required_lead(0.070, 300.0, false);
    let extreme = speed_required_lead(0.070, 600.0, false);
    let lag_fast = speed_required_lead(0.105, 300.0, true);

    assert!((slow - 0.070).abs() < 0.000_1);
    assert!((fast - 0.135).abs() < 0.000_1);
    assert!((extreme - 0.225).abs() < 0.000_1);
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
        max_ball_collision_radius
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
fn external2_accuracy_preserves_the_input_budget_without_random_misses() {

    let timing = super::super::timing::evaluate(TimingContext {
        hard_lead: 0.070,
        closing_speed: 140.0,
        physical_speed: 140.0,
        acceleration: 0.0,
        observation_age_ms: 80.0,
        replication_interval_ms: 90.0,
        confidence: 0.2,
        derived_speed: 140.0,
        command_speed: 140.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 7.0,
        ping_ms: Some(80.0),
        humanizer_active: false,
        humanizer_offset_studs: 0.0,
        proximity_lead: 0.0,
    });
    assert!(timing.preferred_lead > timing.hard_lead);
    assert!((accuracy_deadline(timing, 0.0) - timing.preferred_lead).abs() < 0.000_1);
    assert!((accuracy_deadline(timing, 1.0) - timing.hard_lead).abs() < 0.000_1);
    assert!(accuracy_deadline(timing, 0.8) > accuracy_deadline(timing, 1.0));
    for accuracy in [1.05, 1.25, 2.0] {
        assert_eq!(accuracy_deadline(timing, accuracy), timing.hard_lead);
    }
    assert!(external2_timing_ready(Some(0.060), timing, 2.0));
    assert!(external2_timing_ready(Some(0.060), timing, 1.0));

}

#[test]
fn extreme_speed_keeps_the_input_budget_with_explicit_accuracy() {

    let timing = super::super::timing::evaluate(TimingContext {
        hard_lead: 0.070,
        closing_speed: 650.0,
        physical_speed: 650.0,
        acceleration: 0.0,
        observation_age_ms: 0.0,
        replication_interval_ms: 4.0,
        confidence: 1.0,
        derived_speed: 650.0,
        command_speed: 650.0,
        lag_ball: false,
        clash: false,
        geometry_radius: 7.0,
        ping_ms: Some(14.0),
        humanizer_active: false,
        humanizer_offset_studs: 0.0,
        proximity_lead: 0.0,
    });

    assert!((timing.fast_safety_lead - 0.100).abs() < 0.000_1);
    assert!((accuracy_deadline(timing, 0.0) - 0.100).abs() < 0.000_1);
    assert!(external2_timing_ready(Some(0.090), timing, 0.0));
    assert!((accuracy_deadline(timing, 1.0) - 0.070).abs() < 0.000_1);
    assert!((accuracy_deadline(timing, 2.0) - 0.070).abs() < 0.000_1);
    assert!(external2_timing_ready(Some(0.065), timing, 2.0));
    assert!(!external2_timing_ready(Some(0.090), timing, 2.0));
    assert!(!external2_timing_ready(Some(0.110), timing, 2.0));

}

use super::*;

#[test]
fn automatic_fast_inbound_uses_the_safety_floor_before_the_last_input_window() {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 194.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    let settings = AutoParrySettings { accuracy: 0.0, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut ready = false;
    for index in 0..40 {

        let at = now + Duration::from_millis(index * 4);
        let distance = 194.0 - index as f32 * 3.6;
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -900.0, y: 0.0, z: 0.0 });
        let telemetry = engine
            .evaluate(&process, 0x1000, 0x2000, Some(14.0), Some(480.0), &settings, activity, 4.0, at)
            .unwrap();
        if distance > 150.0 {
            assert!(
                !engine.has_intent(),
                "premature at {distance}: {telemetry:?}"
            );
        }
        ready |= engine.has_intent();

    }
    assert!(ready, "the approaching ball must still receive a parry");

}

#[test]
fn normal_source_distance_waits_for_the_physical_deadline_without_extra_debounce() {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 235.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, input_allowed: true, ..Default::default() };
    let mut saw_sparse_wait = false;
    let mut saw_estimated_wait = false;
    let mut ready = None;
    let mut first = None;

    for index in 0..50 {

        let at = now + Duration::from_millis(index * 4);
        let distance = 235.0 - index as f32 * 3.6;
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -900.0, y: 0.0, z: 0.0 });
        let telemetry = engine
            .evaluate(&process, 0x1000, 0x2000, Some(14.0), Some(480.0), &settings, activity, 4.0, at)
            .unwrap();
        first.get_or_insert_with(|| telemetry.clone());
        let source_ready = telemetry.trigger_distance.is_some_and(|trigger| distance <= trigger);
        let before_window =
            telemetry.conservative_tti_ms.zip(telemetry.required_lead_ms).is_some_and(|(tti, lead)| tti > lead);
        if source_ready && before_window {

            assert_eq!(telemetry.decision, "before_parry_window");
            assert!(!engine.has_intent());
            if index == 0 {
                saw_sparse_wait = true;
            } else {
                saw_estimated_wait = true;
            }

        }
        if engine.has_intent() {

            ready = Some(telemetry);
            break;

        }

    }

    assert!(saw_sparse_wait, "first sparse decision: {first:?}");
    assert!(saw_estimated_wait);
    let ready = ready.expect("the fast inbound ball must become eligible");
    assert!(ready.would_fire);
    assert!(
        ready
            .conservative_tti_ms
            .zip(ready.required_lead_ms)
            .is_some_and(|(tti, lead)| tti <= lead)
    );

}

#[test]
fn latency_deadline_beats_the_normal_distance_gate() {

    for measured in [false, true] {
        check_latency_deadline(false, measured);
    }

}

#[test]
fn latency_deadline_beats_the_external2_accuracy_delay() {

    for measured in [false, true] {
        check_latency_deadline(true, measured);
    }

}

fn check_latency_deadline(external2_mode: bool, measured: bool) {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 160.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    let settings = AutoParrySettings { accuracy: 2.0, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode,
        input_allowed: true,
        ..Default::default()
    };
    let mut last = None;

    for index in 0..=u64::from(measured) * 3 {

        let at = now + Duration::from_millis(index * 4);
        let distance = 160.0 - index as f32 * 3.6;
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -900.0, y: 0.0, z: 0.0 });
        last = Some(
            engine
                .evaluate(&process, 0x1000, 0x2000, Some(260.0), Some(60.0), &settings, activity, 4.0, at)
                .unwrap(),
        );

    }

    let telemetry = last.unwrap();
    assert!(!telemetry.current_contact, "the regression must fire before body contact");
    assert_eq!(telemetry.source_ready, Some(false), "the distance gate is still closed");
    assert!(telemetry.conservative_tti_ms.zip(telemetry.required_lead_ms).is_some_and(|(tti, lead)| tti <= lead));
    assert!(engine.has_intent(), "external2={external2_mode}, measured={measured}: {telemetry:?}");

}
