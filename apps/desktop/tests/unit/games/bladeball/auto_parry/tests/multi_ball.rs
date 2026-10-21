use super::*;
use generation::return_fixture;

#[test]
fn diagnostic_capture_keeps_both_ball_decisions_and_clears_stale_candidates() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let size = Vec3 { x: 4.0, y: 6.0, z: 4.0 };
    let rotation = Mat3 { data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0] };
    engine.cache.player.as_mut().unwrap().collider_size = Some(size);
    process.set(0xb000 + offsets::primitive::rotation(), rotation);
    engine.diagnostic_capture = true;
    let selected = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now).unwrap();
    assert_eq!(engine.diagnostic_balls.len(), 2);
    assert!(engine.diagnostic_balls.iter().all(|ball| ball.active_ball_count == 2));
    assert!(engine.diagnostic_balls.iter().any(|ball| ball.ball_id == selected.ball_id));
    assert_ne!(engine.diagnostic_balls[0].ball_id, engine.diagnostic_balls[1].ball_id);
    for ball in &engine.diagnostic_balls {

        let record = serde_json::to_value(ball).unwrap();
        assert_eq!(record["player_collider_size"], serde_json::to_value(size).unwrap());
        assert_eq!(record["player_collider_rotation"], serde_json::to_value(rotation).unwrap());
        assert_eq!(record["player_collision_radius"], serde_json::json!(68.0_f32.sqrt() / 2.0));

    }
    engine.diagnostic_capture = false;
    engine
        .evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now + Duration::from_millis(4))
        .unwrap();
    assert!(engine.diagnostic_balls.is_empty());

}

#[test]
fn shared_feedback_cannot_hide_a_due_ball_during_full_evaluation() {

    for capture in [false, true] {
        feedback_retry(capture, 2);
    }

}

#[test]
fn an_expired_character_activation_does_not_hide_a_single_ball_deadline() {

    for capture in [false, true] {
        feedback_retry(capture, 1);
    }

}

fn feedback_retry(capture: bool, count: u16) {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    if count == 1 {
        engine.cache.ball_candidates.clear();
    }
    engine.diagnostic_capture = capture;
    process.set(0x200458 + 0x18, *b"other");
    let settings = AutoParrySettings { accuracy: 2.0, multiplier_timing: true, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut first = BallTelemetryDto::default();
    for tick in 0..3 {

        let at = now - Duration::from_millis(8 - tick * 4);
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 21.8 - tick as f32 * 0.4, y: 0.0, z: 0.0 });
        engine.observe_parry_input(ParrySample {
            model: 0x3000,
            started: at,
            observed: at,
            parrying: Some(false),
        });
        first = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, at).unwrap();

    }
    assert_eq!(first.ball_id.as_deref(), Some("0000000000007000"));
    assert_eq!(first.active_ball_count, count);
    assert!(engine.has_intent(), "{}", first.decision);
    assert!(!first.deadline_forced, "the recorded pattern starts with an early primary");
    let mut input = FakeInput { completed_at: Some(now), ..Default::default() };
    engine.dispatch_ready(first, &settings, activity, &mut input, now);
    assert_eq!(input.parries, 1);
    let activated = now + Duration::from_millis(10);
    engine.observe_parry_input(ParrySample {
        model: 0x3000,
        started: activated,
        observed: activated,
        parrying: Some(true),
    });
    assert_eq!(engine.parry_accepted_sequence, engine.last_action_sequence);
    let at = now + Duration::from_millis(if count == 1 { 100 } else { 30 });
    process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    engine.observe_parry_input(ParrySample {
        model: 0x3000,
        started: at,
        observed: at,
        parrying: Some(false),
    });
    let due = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, at).unwrap();
    assert!(due.deadline_forced, "{}", due.decision);
    assert!(due.deadline_retry, "{}", due.decision);
    assert!(engine.has_intent());
    input.completed_at = Some(at);
    let retried = engine.dispatch_ready(due, &settings, activity, &mut input, at);
    assert_eq!(retried.input_retry_count, 1);
    assert_eq!(input.parries, 2);

}

#[test]
fn early_second_ball_keeps_its_generation_until_the_block_deadline() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings { accuracy: 2.0, multiplier_timing: true, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut first = BallTelemetryDto::default();
    for tick in 0..3 {

        let at = now - Duration::from_millis(8 - tick * 4);
        for (primitive, distance) in [(0x8000, 21.8), (0x18000, 36.2)] {

            process.set(
                primitive + offsets::primitive::position(),
                Vec3 { x: distance - tick as f32 * 0.4, y: 0.0, z: 0.0 },
            );
            process.set(primitive + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -100.0, y: 0.0, z: 0.0 });

        }
        engine.observe_parry_input(ParrySample {
            model: 0x3000,
            started: at,
            observed: at,
            parrying: Some(false),
        });
        first = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, at).unwrap();

    }
    assert_eq!(first.ball_id.as_deref(), Some("0000000000007000"));
    assert!(engine.has_intent());
    let mut input = FakeInput { completed_at: Some(now), ..Default::default() };
    engine.dispatch_ready(first, &settings, activity, &mut input, now);
    assert_eq!(input.parries, 1);
    process.set(0x100458 + 0x18, *b"other");
    process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: 100.0, y: 0.0, z: 0.0 });
    let at = now + Duration::from_millis(30);
    process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 24.0, y: 0.0, z: 0.0 });
    process.set(0x18000 + offsets::primitive::position(), Vec3 { x: 32.4, y: 0.0, z: 0.0 });
    engine.observe_parry_input(ParrySample {
        model: 0x3000,
        started: at,
        observed: at,
        parrying: Some(true),
    });
    let early = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, at).unwrap();
    assert_eq!(early.ball_id.as_deref(), Some("0000000000017000"));
    assert!(engine.has_intent(), "{}", early.decision);
    assert!(!early.deadline_forced);
    assert!(early.deadline_remaining_ms.is_some_and(|remaining| remaining > 0.0));
    let generation = engine.pass_generation;
    let held = engine.dispatch_ready(early, &settings, activity, &mut input, at);
    assert_eq!(held.decision, "block_already_active");
    assert_eq!(input.parries, 1, "an early second-ball press must not restart an active block");
    assert_eq!(engine.fired_generation, None);
    let at = now + Duration::from_millis(240);
    process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 45.0, y: 0.0, z: 0.0 });
    process.set(0x18000 + offsets::primitive::position(), Vec3 { x: 11.4, y: 0.0, z: 0.0 });
    engine.observe_parry_input(ParrySample {
        model: 0x3000,
        started: at,
        observed: at,
        parrying: Some(true),
    });
    let due = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, at).unwrap();
    assert_eq!(engine.pass_generation, generation);
    assert!(due.deadline_forced, "{}", due.decision);
    assert!(engine.has_intent());
    input.completed_at = Some(at);
    engine.dispatch_ready(due, &settings, activity, &mut input, at);
    assert_eq!(input.parries, 2, "a due second ball still needs its own last attempt");

}

fn ready_ball(engine: &AutoParryEngine) -> BallTelemetryDto {

    BallTelemetryDto {
        pass_generation: engine.pass_generation,
        active_ball_count: 2,
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        would_fire: true,
        ..Default::default()
    }

}

#[test]
fn shared_block_deferral_expires_after_the_measured_input_budget() {

    for budget_ms in [70, 110] {

        let now = Instant::now();
        let mut engine = AutoParryEngine::default();
        engine.sync_player(0x3000);
        engine.sync_ball(0x7000, now);
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity {
            auto_parry: true,
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        };
        let mut input = FakeInput { completed_at: Some(now), ..Default::default() };
        let first = engine.queue_intent(ready_ball(&engine));
        engine.dispatch_ready(first, &settings, activity, &mut input, now);
        engine.sync_ball(0x17000, now);
        for elapsed_ms in [budget_ms - 1, budget_ms] {

            let at = now + Duration::from_millis(elapsed_ms);
            engine.observe_parry_input(ParrySample {
                model: 0x3000,
                started: at,
                observed: at,
                parrying: Some(true),
            });
            let mut second = ready_ball(&engine);
            second.block_input_active = Some(true);
            second.deadline_remaining_ms = Some(40.0);
            second.hard_deadline_ms = Some(budget_ms as f32);
            let second = engine.queue_intent(second);
            input.completed_at = Some(at);
            let result = engine.dispatch_ready(second, &settings, activity, &mut input, at);
            if elapsed_ms < budget_ms {

                assert_eq!(input.parries, 1);
                assert_eq!(result.decision, "block_already_active");
                assert_eq!(engine.fired_generation, None);

            } else {

                assert_eq!(input.parries, 2, "a shared block cannot consume the second ball's selected window");
                assert_eq!(engine.fired_generation, Some(engine.pass_generation));

            }

        }

    }

}

#[test]
fn an_active_block_cannot_use_an_unsubmitted_rescue_or_retired_press_as_other_ball_proof() {

    for outcome in [
        "busy",
        "cancelled",
        "error",
        "zero",
        "partial",
        "rescue",
        "retired",
        "player_changed",
    ] {

        let now = Instant::now();
        let mut engine = AutoParryEngine::default();
        engine.sync_player(0x3000);
        engine.sync_ball(0x7000, now);
        engine.observe_parry_input(reader::ParrySample {
            model: 0x3000,
            started: now,
            observed: now,
            parrying: Some(false),
        });
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            cooldown_protection: outcome == "rescue",
            ..Default::default()
        };
        if outcome == "rescue" {

            engine.block_cooldown_known = true;
            engine.block_cooldown_active = true;
            engine.cooldown_rescue_allowed = true;
            engine.cooldown_rescue_key = Some(0x37);
            engine.cooldown.block_progress_at = Some(now);

        }
        let mut first = engine.queue_intent(ready_ball(&engine));
        let dispatch = engine.prepare_dispatch(&mut first, &settings, activity, now).unwrap();
        let mut input = FakeInput::default();
        let mut result = match outcome {

            "busy" => Ok(InputDispatchReceipt::Busy),
            "cancelled" => Ok(InputDispatchReceipt::Cancelled),
            "error" => Err("input unavailable".to_string()),
            _ => input.send_input(dispatch.request),

        };
        if let Ok(InputDispatchReceipt::Parry(receipt)) = &mut result {

            if outcome == "zero" {
                receipt.sent = 0;
            }
            receipt.partial = outcome == "partial";

        }
        if outcome == "retired" {
            engine.sync_ball(0x17000, now);
        } else if outcome == "player_changed" {
            engine.sync_player(0x23000);
        }
        engine.finish_dispatch(first, dispatch, result, now);
        assert_eq!(engine.last_primary_ball, None, "{outcome}");
        engine.sync_ball(0x17000, now);
        let model = engine.tracked_player_model.unwrap();
        engine.observe_parry_input(reader::ParrySample { model, started: now, observed: now, parrying: Some(true) });
        let mut second = engine.queue_intent(ready_ball(&engine));
        assert!(engine.prepare_dispatch(&mut second, &settings, activity, now).is_none(), "{outcome}");
        assert_eq!(second.decision, "block_already_active", "{outcome}");

    }

}

#[test]
fn an_active_block_only_yields_to_a_coherent_ready_second_ball() {

    for invalid in [
        "not_ready",
        "not_due",
        "single_ball",
        "not_real",
        "inactive",
        "other_target",
        "inconsistent",
        "generation",
    ] {

        let now = Instant::now();
        let mut engine = AutoParryEngine::default();
        engine.sync_player(0x3000);
        engine.sync_ball(0x7000, now);
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
        let mut input = FakeInput::default();
        let first = engine.queue_intent(ready_ball(&engine));
        engine.dispatch_ready(first, &settings, activity, &mut input, now);
        engine.sync_ball(0x17000, now);
        engine.observe_parry_input(reader::ParrySample {
            model: 0x3000,
            started: now,
            observed: now,
            parrying: Some(true),
        });
        let mut second = engine.queue_intent(ready_ball(&engine));
        match invalid {

            "not_ready" => engine.intent_ready = false,
            "not_due" => second.would_fire = false,
            "single_ball" => second.active_ball_count = 1,
            "not_real" => second.real_ball = false,
            "inactive" => second.local_alive = false,
            "other_target" => second.local_target = false,
            "inconsistent" => second.snapshot_consistent = false,
            "generation" => second.pass_generation += 1,
            _ => unreachable!(),

        }
        assert!(engine.prepare_dispatch(&mut second, &settings, activity, now).is_none(), "{invalid}");
        assert_eq!(second.decision, "block_already_active", "{invalid}");
        assert_eq!(input.parries, 1);

    }

}

#[test]
fn two_close_incoming_balls_need_separate_parries_while_the_first_block_is_active() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings { accuracy: 1.0, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    engine.observe_parry_input(reader::ParrySample {
        model: 0x3000,
        started: now - Duration::from_millis(10),
        observed: now - Duration::from_millis(10),
        parrying: Some(false),
    });
    let mut first = BallTelemetryDto::default();
    for tick in 0..3 {

        for (primitive, distance) in [(0x8000, 13.8), (0x18000, 12.8)] {

            process.set(
                primitive + offsets::primitive::position(),
                Vec3 { x: distance - tick as f32 * 0.4, y: 0.0, z: 0.0 },
            );
            process.set(primitive + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -100.0, y: 0.0, z: 0.0 });

        }
        first = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                None,
                &settings,
                activity,
                1.0,
                now - Duration::from_millis(8 - tick * 4),
            )
            .unwrap();

    }
    assert_eq!(first.active_ball_count, 2);
    assert!(engine.has_intent(), "first: {first:?}");
    let first_id = first.ball_id.clone();
    let mut input = FakeInput { completed_at: Some(now), ..Default::default() };
    engine.dispatch_ready(first, &settings, activity, &mut input, now);
    assert_eq!(input.parries, 1);
    engine.observe_parry_input(reader::ParrySample {
        model: 0x3000,
        started: now + Duration::from_millis(1),
        observed: now + Duration::from_millis(1),
        parrying: Some(true),
    });
    for (primitive, distance) in [(0x8000, 12.6), (0x18000, 11.6)] {
        process.set(primitive + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
    }
    let second_at = now + Duration::from_millis(4);
    let second = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, second_at).unwrap();
    assert_ne!(second.ball_id, first_id);
    assert_eq!(second.block_input_active, Some(true));
    assert!(engine.has_intent(), "second: {second:?}");
    let second = engine.dispatch_ready(second, &settings, activity, &mut input, second_at);
    assert_eq!(input.parries, 2, "second incoming ball was blocked: {}", second.decision);
    engine.sync_ball(0x17000, second_at);
    let repeated = engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, second_at);
    assert_eq!(repeated.decision, "duplicate_generation");
    assert_eq!(input.parries, 2);

}

#[test]
fn a_retired_receipt_cannot_move_the_shared_input_guard_backwards() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, ..Default::default() };
    engine.sync_ball(0x7000, now);
    let mut telemetry = BallTelemetryDto::default();
    let dispatch = engine.prepare_dispatch(&mut telemetry, &settings, activity, now).unwrap();
    engine.sync_ball(0x17000, now);
    engine.last_dispatch_at = Some(now);
    let mut input = FakeInput {
        completed_at: Some(now - Duration::from_millis(20)),
        ..Default::default()
    };
    let receipt = input.send_input(dispatch.request);
    engine.finish_dispatch(telemetry, dispatch, receipt, now);
    assert_eq!(engine.last_dispatch_at, Some(now));
    let blocked = engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
    assert_eq!(blocked.decision, "duplicate_guard");

}

#[test]
fn a_restarted_ball_cannot_receive_an_old_completion_for_the_same_pass_number() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, ..Default::default() };
    engine.sync_player(0x3000);
    engine.sync_ball(0x7000, now);
    let mut telemetry = BallTelemetryDto::default();
    let dispatch = engine.prepare_dispatch(&mut telemetry, &settings, activity, now).unwrap();
    let previous_ball_generation = engine.ball_generation;
    engine.reset_tracking();
    engine.sync_player(0x3000);
    engine.sync_ball(0x7000, now);
    assert_eq!(engine.pass_generation, dispatch.generation);
    assert_ne!(engine.ball_generation, previous_ball_generation);
    let completed = engine.finish_dispatch(telemetry, dispatch, Ok(InputDispatchReceipt::Busy), now);
    assert_eq!(completed.decision, "retired_input_completion");

}

#[test]
fn switching_balls_preserves_the_committed_pass_and_motion() {

    let now = Instant::now();
    let (_, mut engine) = return_fixture(now, 20.0, 19, 1.5);
    let before = engine.motion.estimate(now).unwrap();
    engine.sync_ball(0x17000, now);
    engine.sync_ball(0x7000, now + Duration::from_millis(2));
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.fired_generation, Some(7));
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert_eq!(engine.motion.estimate(now).unwrap().distinct_segments, before.distinct_segments);
    assert_eq!(engine.generation_curve_multiplier, Some(1.5));

}

fn two_balls(now: Instant) -> (FakeProcess, AutoParryEngine) {

    let (process, mut engine) = return_fixture(now, 50.0, 19, 1.0);
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.motion.reset();
    let mut second = engine.cache.ball.clone().unwrap();
    second.address = 0x17000;
    second.primitive = 0x18000;
    for (ball, base) in [(0x7000, 0x100000), (0x17000, 0x200000)] {

        process.set(ball + 0x38, base);
        process.set(base, base + 0x100);
        process.set(base + 8, base + 0x110);
        process.set(base + 0x100, base + 0x200);
        process.set(base + 0x210, base + 0x400);
        for (index, name) in ["realBall", "target"].iter().enumerate() {

            let key = base + 0x1000 + index * 0x100;
            process.set(base + 0x400 + index * 0x58, key);
            for (offset, byte) in name.bytes().enumerate() {
                process.set(key + 8 + offset, byte);
            }
            process.set(key + 8 + offsets::misc::string_length(), name.len() as u64);

        }
        process.set(base + 0x400 + 0x18, 1_u8);
        process.set(base + 0x458 + 0x18, *b"local");
        process.set(base + 0x458 + 0x18 + offsets::misc::string_length(), 5_u64);

    }
    let first = engine.cache.ball.as_mut().unwrap();
    first.real_attribute = Some(0x100400);
    first.target_attribute = Some(0x100458);
    second.real_attribute = Some(0x200400);
    second.target_attribute = Some(0x200458);
    process.set(second.address + offsets::instance::parent(), second.folder);
    process.set(second.address + offsets::base_part::primitive(), second.primitive);
    process.set(second.primitive + offsets::primitive::position(), Vec3 { x: 15.0, y: 0.0, z: 0.0 });
    process.set(second.primitive + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -50.0, y: 0.0, z: 0.0 });
    engine.cache.ball_candidates.insert(second.address, second);
    (process, engine)

}

#[test]
fn a_slower_near_ball_is_observed_while_the_current_ball_targets_local() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings { accuracy: 1.0, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now).unwrap();
    assert_eq!(ball.ball_id.as_deref(), Some("0000000000017000"));
    assert_eq!(ball.active_ball_count, 2);

}

#[test]
fn both_straight_balls_keep_distinct_motion_even_when_their_directions_are_opposite() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    process.set(0x18000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: 50.0, y: 0.0, z: 0.0 });
    for tick in 0..4 {

        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 50.0 - tick as f32 * 2.0, y: 0.0, z: 0.0 });
        process.set(0x18000 + offsets::primitive::position(), Vec3 { x: -15.0 + tick as f32, y: 0.0, z: 0.0 });
        let sampled = now + Duration::from_millis(tick * 20);
        engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, sampled).unwrap();

    }
    let sampled = now + Duration::from_millis(60);
    engine.sync_ball(0x7000, sampled);
    let first = engine.motion.estimate(sampled).unwrap();
    assert_eq!(first.distinct_segments, 3);
    assert!(first.observed_ball_velocity.x < -99.0);
    engine.sync_ball(0x17000, sampled);
    let second = engine.motion.estimate(sampled).unwrap();
    assert_eq!(second.distinct_segments, 3);
    assert!(second.observed_ball_velocity.x > 49.0);

}

#[test]
fn a_pending_primary_stays_selected_while_both_balls_are_sampled() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    engine.primary_pinned = true;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now).unwrap();
    assert_eq!(ball.ball_id.as_deref(), Some("0000000000007000"));
    assert_eq!(ball.active_ball_count, 2);
    engine.primary_pinned = false;
    let ball = engine
        .evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now + Duration::from_millis(1))
        .unwrap();
    assert_eq!(ball.ball_id.as_deref(), Some("0000000000017000"));

}

#[test]
fn input_completion_cannot_commit_another_ball_with_the_same_pass_number() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, ..Default::default() };
    engine.sync_ball(0x7000, now);
    let generation = engine.pass_generation;
    let mut telemetry = BallTelemetryDto::default();
    let dispatch = engine.prepare_dispatch(&mut telemetry, &settings, activity, now).unwrap();
    engine.sync_ball(0x17000, now);
    assert_eq!(engine.pass_generation, generation);
    let mut input = FakeInput::default();
    let receipt = input.send_input(dispatch.request);
    let completed = engine.finish_dispatch(telemetry, dispatch, receipt, now);
    assert_eq!(completed.decision, "retired_input_completion");
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn switching_back_does_not_send_a_second_input_for_the_spent_pass() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, ..Default::default() };
    let mut input = FakeInput::default();
    engine.sync_ball(0x7000, now);
    engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
    engine.sync_ball(0x17000, now + Duration::from_millis(30));
    engine.sync_ball(0x7000, now + Duration::from_millis(31));
    let repeated = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &settings,
        activity,
        &mut input,
        now + Duration::from_millis(31),
    );
    assert_eq!(repeated.decision, "duplicate_generation");
    assert_eq!(input.parries, 1);

}

#[test]
fn the_duplicate_input_guard_is_shared_between_balls() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity { auto_parry: true, ..Default::default() };
    let mut input = FakeInput::default();
    engine.sync_ball(0x7000, now);
    engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
    engine.sync_ball(0x17000, now + Duration::from_millis(1));
    let blocked = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &settings,
        activity,
        &mut input,
        now + Duration::from_millis(1),
    );
    assert_eq!(blocked.decision, "duplicate_guard");
    assert_eq!(input.parries, 1);

}

#[test]
fn player_replacement_discards_all_ball_histories() {

    let now = Instant::now();
    let (_, mut engine) = return_fixture(now, 20.0, 19, 1.0);
    engine.sync_ball(0x17000, now);
    engine.sync_player(0x23000);
    engine.sync_ball(0x7000, now);
    assert_eq!(engine.fired_generation, None);
    assert!(engine.motion.estimate(now).is_none());
    assert_eq!(engine.input_ack_state, InputAckState::Idle);

}

#[test]
fn a_replaced_primitive_cannot_inherit_a_spent_pass() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    engine.evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now).unwrap();
    engine.fired_generation = Some(engine.pass_generation);
    engine.pass_phase = PassPhase::Committed;
    let mut replacement = engine.cache.ball.clone().unwrap();
    replacement.primitive = 0x28000;
    process.set(replacement.address + offsets::base_part::primitive(), replacement.primitive);
    process.set(replacement.primitive + offsets::primitive::position(), Vec3 { x: 15.0, y: 0.0, z: 0.0 });
    process
        .set(replacement.primitive + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -50.0, y: 0.0, z: 0.0 });
    engine.cache.ball = Some(replacement);
    engine
        .evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now + Duration::from_millis(1))
        .unwrap();
    assert_eq!(engine.tracked_ball, Some(0x17000));
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn another_ball_does_not_inherit_the_primary_input_receipt() {

    let now = Instant::now();
    let (process, mut engine) = two_balls(now);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    engine.dispatch_ready(BallTelemetryDto::default(), &settings, activity, &mut input, now);
    assert!(engine.last_input_receipt.is_some());
    let next = engine
        .evaluate(&process, 0x1000, 0x2000, None, None, &settings, activity, 1.0, now + Duration::from_millis(1))
        .unwrap();
    assert_eq!(next.ball_id.as_deref(), Some("0000000000017000"));
    assert!(next.input_receipt.is_none());
    assert_eq!(next.action_sequence, None);
    assert_eq!(next.input_key, None);

}
