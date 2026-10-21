use super::*;
use crate::games::bladeball::auto_parry::tests::{FakeInput, generation};

fn fixture() -> (BallTelemetryDto, BallState, PlayerState, FeatureActivity) {

    let telemetry = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        observation_age_ms: Some(0.0),
        pass_generation: 7,
        ..Default::default()
    };
    let ball = BallState {
        address: 0x7000,
        name: "ball".into(),
        target: "local".into(),
        from: Some("other".into()),
        position: Vec3 { x: 12.0, y: 0.0, z: 0.0 },
        reported_velocity: Vec3 { x: -100.0, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: -100.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let player = PlayerState {
        name: "local".into(),
        model: 0x3000,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: None,
        collider_rotation: None,
        fallback_radius: 6.0,
    };
    let activity = FeatureActivity {
        auto_parry: true,
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    (telemetry, ball, player, activity)

}

fn receipt(now: Instant) -> InputReceipt {

    InputReceipt {
        sequence: 33,
        requested: 1,
        sent: 1,
        started_at_ms: 1,
        completed_at_ms: 1,
        completed_at: Some(now),
        dispatch_ms: 0.6,
        permit_us: 1,
        ownership_us: 0,
        send_us: 600,
        partial: false,
    }

}

fn pending(now: Instant) -> AutoParryEngine {

    AutoParryEngine {
        tracked_ball: Some(0x7000),
        pass_generation: 7,
        fired_generation: Some(7),
        pass_phase: PassPhase::Committed,
        input_ack_state: InputAckState::PendingPrimary,
        last_action_sequence: Some(33),
        last_action_at: Some(now - Duration::from_millis(200)),
        last_input_receipt: Some(receipt(now - Duration::from_millis(200))),
        ..Default::default()
    }

}

#[test]
fn must_parry_uses_the_measured_input_budget_for_slow_and_fast_balls() {

    let now = Instant::now();
    let engine = AutoParryEngine::default();
    for speed in [10.0, 100.0, 800.0] {
        for lead in [0.070, 0.106] {

            let (mut telemetry, mut ball, player, activity) = fixture();
            let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
            ball.reported_velocity.x = -speed;
            ball.position.x = geometry.bounding_radius() + speed * lead * 0.9;
            assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, lead, activity, now));
            assert!(telemetry.deadline_remaining_ms.unwrap() < 0.0);
            ball.position.x = geometry.bounding_radius() + speed * lead * 1.1;
            assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, lead, activity, now));

        }
    }

}

#[test]
fn must_parry_does_not_turn_sideways_or_stale_samples_into_deadlines() {

    let now = Instant::now();
    for invalid in [
        "sideways", "outbound", "stale", "target", "snapshot", "focus", "assist", "dead", "fake",
    ] {

        let (mut telemetry, mut ball, player, mut activity) = fixture();
        match invalid {

            "sideways" => ball.reported_velocity = Vec3 { x: 0.0, y: 0.0, z: 100.0 },
            "outbound" => ball.reported_velocity.x = 100.0,
            "stale" => telemetry.observation_age_ms = Some(81.0),
            "target" => telemetry.local_target = false,
            "snapshot" => ball.snapshot_consistent = false,
            "focus" => activity.input_allowed = false,
            "assist" => activity.assist = true,
            "dead" => telemetry.local_alive = false,
            "fake" => telemetry.real_ball = false,
            _ => unreachable!(),

        }
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        assert!(!AutoParryEngine::default().mandatory_deadline(
            &mut telemetry, &ball, &player, None, geometry, 0.106, activity, now,
        ), "{invalid}");

    }

}

#[test]
fn must_parry_dispatches_one_last_attempt_and_keeps_the_same_generation() {

    let now = Instant::now();
    let mut engine = pending(now);
    let (mut telemetry, ball, player, activity) = fixture();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
    assert!(telemetry.deadline_retry);
    telemetry.would_fire = true;
    assert!(engine.prepare_generation(&mut telemetry, &AutoParrySettings::default(), false));
    let telemetry = engine.queue_intent(telemetry);
    let mut input = FakeInput::default();
    let result = engine.dispatch_ready(telemetry.clone(), &AutoParrySettings::default(), activity, &mut input, now);
    assert_eq!(input.parries, 1);
    assert_eq!(engine.pass_generation, 7);
    assert_eq!(engine.deadline_generation, Some(7));
    assert_eq!(result.input_retry_count, 1);
    assert_eq!(engine.input_ack_state, InputAckState::PendingRetry);
    assert!(!engine.deadline_retry(&telemetry, now + Duration::from_millis(100)));
    engine.queue_intent(telemetry.clone());
    engine.dispatch_ready(
        telemetry,
        &AutoParrySettings::default(),
        activity,
        &mut input,
        now + Duration::from_millis(100),
    );
    assert_eq!(input.parries, 1);

}

#[test]
fn deadline_primary_retains_one_retry_until_this_ball_is_acknowledged() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let (mut telemetry, ball, player, activity) = fixture();
    telemetry.active_ball_count = 2;
    telemetry.would_fire = true;
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    let settings = AutoParrySettings::default();
    let mut input = FakeInput { completed_at: Some(now), ..Default::default() };
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
    let first = engine.queue_intent(telemetry);
    engine.dispatch_ready(first, &settings, activity, &mut input, now);
    assert_eq!(input.parries, 1);
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
    assert_eq!(engine.deadline_generation, None, "a first deadline input cannot spend its own retry");
    let at = engine.deadline_action_at.unwrap() + primary_hold;
    let mut telemetry = fixture().0;
    telemetry.active_ball_count = 2;
    telemetry.would_fire = true;
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, at));
    assert!(telemetry.deadline_retry);
    input.completed_at = Some(at);
    let retry = engine.queue_intent(telemetry.clone());
    engine.dispatch_ready(retry, &settings, activity, &mut input, at);
    assert_eq!(input.parries, 2);
    assert_eq!(engine.deadline_generation, Some(7));
    assert_eq!(engine.unaccepted_retries, 1);
    assert!(!engine.deadline_retry(&telemetry, at + primary_hold));

}

#[test]
fn must_parry_cannot_repeat_accepted_held_partial_or_unsubmitted_input() {

    let now = Instant::now();
    for blocked in [
        "accepted", "held", "budget", "outbound", "partial", "zero", "sequence", "ack", "spent",
    ] {

        let mut engine = pending(now);
        let (mut telemetry, ball, player, activity) = fixture();
        match blocked {

            "accepted" => engine.parry_accepted_sequence = Some(33),
            "held" => engine.last_action_at = Some(now - Duration::from_millis(1)),
            "budget" => engine.deadline_action_at = Some(now - Duration::from_millis(33)),
            "outbound" => engine.outbound_motion_seen = true,
            "partial" => engine.last_input_receipt.as_mut().unwrap().partial = true,
            "zero" => engine.last_input_receipt.as_mut().unwrap().sent = 0,
            "sequence" => engine.last_action_sequence = Some(34),
            "ack" => engine.input_ack_state = InputAckState::Acknowledged,
            "spent" => engine.deadline_generation = Some(7),
            _ => unreachable!(),

        }
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now);
        assert!(!telemetry.deadline_retry, "{blocked}");

    }

}

#[test]
fn an_active_block_does_not_retry_only_on_a_faster_position_sample() {

    let now = Instant::now();
    let engine = pending(now);
    for (distance, expected_retry) in [(38.0, false), (12.0, true)] {

        let (mut telemetry, mut ball, player, activity) = fixture();
        ball.position.x = distance;
        telemetry.active_ball_count = 2;
        telemetry.block_input_active = Some(true);
        let mut tracker = MotionTracker::default();
        for age in [30, 20, 10, 0] {
            tracker.push(
                ball.address,
                Vec3 { x: distance + age as f32 * 0.4, y: 0.0, z: 0.0 },
                Vec3::default(),
                ball.reported_velocity,
                now - Duration::from_millis(age),
            );
        }
        let mut motion = tracker.estimate(now).unwrap();
        motion.reported_trusted = false;
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        assert!(engine.mandatory_deadline(
            &mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now,
        ), "the faster position sample still preserves the primary deadline");
        assert_eq!(telemetry.deadline_retry, expected_retry,
            "a held block needs current reported contact before another press at {distance} studs");

    }

}

#[test]
fn must_parry_busy_input_does_not_consume_the_last_attempt() {

    let now = Instant::now();
    let mut engine = pending(now);
    let (mut telemetry, ball, player, activity) = fixture();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now);
    let mut busy = receipt(now);
    busy.sent = 0;
    let telemetry = engine.record_dispatch(telemetry, Ok(busy), now, true);
    assert_eq!(engine.deadline_generation, None);
    assert_eq!(engine.unaccepted_retries, 0);
    assert!(engine.deadline_retry(&telemetry, now), "a zero-send receipt cannot consume the primary proof");

}

#[test]
fn an_expired_activation_requires_fresh_feedback_from_the_same_character() {

    let now = Instant::now();
    for invalid in 0..6 {

        let mut engine = pending(now);
        engine.tracked_player_model = Some(0x3000);
        engine.parry_accepted_sequence = Some(33);
        let mut sample = ParrySample {
            model: 0x3000,
            started: now,
            observed: now,
            parrying: Some(false),
        };
        match invalid {

            1 => sample.parrying = Some(true),
            2 => sample.parrying = None,
            3 => {

                sample.started = now - Duration::from_millis(51);
                sample.observed = sample.started;

            },
            4 => sample.model = 0x23000,
            5 => {

                sample.started = engine.last_action_at.unwrap();
                sample.observed = sample.started;

            },
            _ => {}

        }
        engine.parry_sample = Some(sample);
        let (mut telemetry, ball, player, activity) = fixture();
        telemetry.block_input_active = Some(false);
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
        assert_eq!(telemetry.deadline_retry, invalid == 0, "case {invalid}");

    }

}

#[test]
fn an_expired_activation_retries_after_the_hold_without_waiting_past_impact() {

    let now = Instant::now();
    for age_ms in [23, 24, 33] {

        let mut engine = pending(now);
        engine.tracked_player_model = Some(0x3000);
        engine.parry_accepted_sequence = Some(33);
        engine.deadline_action_at = Some(now - Duration::from_millis(age_ms));
        engine.parry_sample = Some(ParrySample {
            model: 0x3000,
            started: now,
            observed: now,
            parrying: Some(false),
        });
        let (mut telemetry, ball, player, activity) = fixture();
        telemetry.block_input_active = Some(false);
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
        assert_eq!(telemetry.deadline_retry, age_ms >= 24, "age {age_ms}");

    }

}

#[test]
fn must_parry_multi_ball_retry_waits_for_the_native_hold_without_a_character_flag() {

    let now = Instant::now();
    for flag in [None, Some(false), Some(true)] {
        for age_ms in [23, 24, 33] {

            let mut engine = pending(now);
            engine.tracked_player_model = Some(0x3000);
            engine.deadline_action_at = Some(now - Duration::from_millis(age_ms));
            engine.parry_sample = Some(ParrySample { model: 0x3000, started: now, observed: now, parrying: flag });
            let (mut telemetry, ball, player, activity) = fixture();
            telemetry.block_input_active = flag;
            telemetry.active_ball_count = 2;
            let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
            assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
            assert_eq!(telemetry.deadline_retry, age_ms >= 24, "flag={flag:?}, age_ms={age_ms}");
            telemetry.active_ball_count = 1;
            engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now);
            assert_eq!(telemetry.deadline_retry, flag == Some(true) && age_ms >= 24,
                "single-ball feedback retains its network budget: flag={flag:?}, age_ms={age_ms}");

        }
    }

}

#[test]
fn must_parry_does_not_wait_out_the_network_budget_or_another_balls_flag() {

    let now = Instant::now();
    let mut engine = pending(now);
    engine.tracked_player_model = Some(0x3000);
    engine.deadline_action_at = Some(now - Duration::from_millis(33));
    engine.parry_sample = Some(ParrySample {
        model: 0x3000,
        started: now,
        observed: now,
        parrying: Some(true),
    });
    let (mut telemetry, ball, player, activity) = fixture();
    telemetry.block_input_active = Some(true);
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
    assert!(telemetry.deadline_retry);
    engine.queue_intent(telemetry.clone());
    let mut input = FakeInput::default();
    let result = engine.dispatch_ready(telemetry, &AutoParrySettings::default(), activity, &mut input, now);
    assert_eq!(input.parries, 1, "{}", result.decision);
    assert_eq!(result.input_retry_count, 1);
    assert!(result.block_input_active.unwrap());

}

#[test]
fn must_parry_handles_fresh_homing_motion_before_the_straight_ray_turns() {

    let now = Instant::now();
    let (mut telemetry, mut ball, player, activity) = fixture();
    telemetry.conservative_tti_ms = Some(80.0);
    ball.position = Vec3 { x: 20.0, y: 0.0, z: 10.0 };
    ball.reported_velocity_valid = false;
    ball.command_velocity = Some(Vec3 { x: -200.0, y: 0.0, z: -100.0 });
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {
        tracker.push(
            ball.address,
            Vec3 { x: 20.0 + age as f32 * 0.1, y: 0.0, z: 10.0 },
            Vec3::default(),
            Vec3 { x: -100.0, y: 0.0, z: 0.0 },
            now - Duration::from_millis(age),
        );
    }
    let motion = tracker.estimate(now).unwrap();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    assert!(geometry.ray_toi(ball.position, motion.observed_ball_velocity, 0.106).is_none());
    let engine = AutoParryEngine::default();
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now));
    for invalid in [
        "stale",
        "segment",
        "separating",
        "sideways",
        "player_only",
        "leaving_player",
        "command",
        "missing_tti",
        "late_window",
    ] {

        let mut motion = motion;
        let mut ball = ball.clone();
        let mut telemetry = telemetry.clone();
        match invalid {

            "stale" => motion.observation_age_ms = 36.0,
            "segment" => motion.distinct_segments = 1,
            "separating" => motion.latest.distance_delta = 0.1,
            "sideways" => motion.observed_ball_velocity = Vec3 { x: 0.0, y: 0.0, z: 100.0 },
            "player_only" => motion.observed_ball_velocity = Vec3::default(),
            "leaving_player" => motion.player_velocity = Vec3 { x: -200.0, y: 0.0, z: 0.0 },
            "command" => ball.command_velocity = Some(Vec3 { x: 200.0, y: 0.0, z: 100.0 }),
            "missing_tti" => telemetry.conservative_tti_ms = None,
            "late_window" => telemetry.conservative_tti_ms = Some(120.0),
            _ => unreachable!(),

        }
        assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now), "{invalid}");

    }

}

#[test]
fn must_parry_state_is_owned_by_each_ball_and_reset_on_a_new_pass() {

    let now = Instant::now();
    let mut engine = pending(now);
    engine.deadline_generation = Some(7);
    engine.switch_ball(0x17000);
    engine.tracked_ball = Some(0x17000);
    assert_eq!(engine.deadline_generation, None);
    engine.pass_generation = 7;
    engine.deadline_generation = Some(6);
    engine.switch_ball(0x7000);
    assert_eq!(engine.deadline_generation, Some(7));
    engine.reset_generation();
    assert_eq!(engine.deadline_generation, None);

}

#[test]
fn must_parry_first_input_uses_the_contact_window_when_the_player_runs_away() {

    let now = Instant::now();
    let (mut telemetry, mut ball, mut player, activity) = fixture();
    player.fallback_radius = 4.0;
    telemetry.ping_ms = Some(46.7);
    telemetry.conservative_tti_ms = Some(630.0);
    telemetry.active_ball_count = 2;
    ball.position.x = 15.5;
    ball.reported_velocity.x = -50.0;
    ball.command_velocity = Some(ball.reported_velocity);
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {
        tracker.push(
            ball.address,
            Vec3 { x: 15.5 + age as f32 * 0.050, y: 0.0, z: 0.0 },
            Vec3 { x: age as f32 * 0.035, y: 0.0, z: 0.0 },
            ball.reported_velocity,
            now - Duration::from_millis(age),
        );
    }
    let motion = tracker.estimate(now).unwrap();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.25);
    assert!(geometry.ray_toi(ball.position, sub(ball.reported_velocity, motion.player_velocity), 0.106).is_none());
    for invalid in [
        "valid",
        "stale",
        "segment",
        "separating",
        "sideways",
        "command",
        "own_curve",
        "player_only",
    ] {

        let mut motion = motion;
        let mut ball = ball.clone();
        let mut telemetry = telemetry.clone();
        match invalid {

            "stale" => motion.observation_age_ms = 36.0,
            "segment" => motion.distinct_segments = 1,
            "separating" => motion.latest.distance_delta = 0.1,
            "sideways" => motion.observed_ball_velocity = Vec3 { x: 0.0, y: 0.0, z: 50.0 },
            "command" => ball.command_velocity = Some(Vec3 { x: 50.0, y: 0.0, z: 0.0 }),
            "own_curve" => ball.from = Some(player.name.clone()),
            "player_only" => motion.observed_ball_velocity = Vec3::default(),
            _ => {}

        }
        let forced = AutoParryEngine::default().mandatory_deadline(
            &mut telemetry,
            &ball,
            &player,
            Some(motion),
            geometry,
            0.106,
            activity,
            now,
        );
        assert_eq!(forced, invalid == "valid", "{invalid}");

    }

}

#[test]
fn must_parry_curved_contact_cannot_wait_for_a_straight_ray_to_hit_the_body() {

    let now = Instant::now();
    let (mut telemetry, mut ball, mut player, activity) = fixture();
    player.fallback_radius = 4.0;
    telemetry.ping_ms = Some(43.581_158);
    telemetry.observation_age_ms = Some(4.084_8);
    telemetry.conservative_tti_ms = Some(164.059_28);
    telemetry.send_deadline_ms = Some(214.658_17);
    telemetry.active_ball_count = 2;
    telemetry.block_input_active = Some(true);
    ball.position = Vec3 { x: -21.723_694, y: -4.654_968_3, z: -20.341_995 };
    ball.reported_velocity_valid = false;
    ball.command_velocity = Some(Vec3 { x: 107.405_44, y: -4.641_891, z: 107.610_3 });
    let observed = Vec3 { x: 210.101_12, y: -9.129_906, z: 64.089_59 };
    let player_velocity = Vec3 { x: -12.262_854, y: 44.884_697, z: 32.883_1 };
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {

        let time = age as f32 / 1_000.0;
        tracker.push(
            ball.address,
            sub(ball.position, scale(observed, time)),
            scale(player_velocity, -time),
            observed,
            now - Duration::from_millis(age),
        );

    }
    let motion = tracker.estimate(now).unwrap();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.25);
    let contact = target_contact_radius(player.fallback_radius, ball.radius, telemetry.ping_ms, 4.084_8);
    assert!(CollisionGeometry::sphere(contact).ray_toi(ball.position, observed, 0.219).is_none());
    for invalid in [
        "valid",
        "stale",
        "segment",
        "separating",
        "command",
        "own_curve",
        "sideways",
        "player_only",
    ] {

        let mut ball = ball.clone();
        let mut motion = motion;
        match invalid {

            "stale" => motion.observation_age_ms = 36.0,
            "segment" => motion.distinct_segments = 1,
            "separating" => motion.latest.distance_delta = 0.1,
            "command" => ball.command_velocity = Some(scale(ball.command_velocity.unwrap(), -1.0)),
            "own_curve" => ball.from = Some(player.name.clone()),
            "sideways" => motion.observed_ball_velocity = Vec3 { x: 0.0, y: 100.0, z: 0.0 },
            "player_only" => motion.observed_ball_velocity = Vec3::default(),
            _ => {}

        }
        let forced = AutoParryEngine::default().mandatory_deadline(
            &mut telemetry.clone(),
            &ball,
            &player,
            Some(motion),
            geometry,
            0.109_084_8,
            activity,
            now,
        );
        assert_eq!(forced, invalid == "valid", "{invalid}");

    }

}

#[test]
fn must_parry_evaluate_releases_a_committed_pass_at_the_deadline() {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 12.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(7);
    engine.input_ack_state = InputAckState::PendingPrimary;
    engine.last_action_sequence = Some(33);
    engine.last_action_at = Some(now - Duration::from_millis(200));
    engine.last_input_receipt = Some(receipt(now - Duration::from_millis(200)));
    let settings = AutoParrySettings { dot_protection: true, ..Default::default() };
    let activity = fixture().3;
    let telemetry =
        engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, now).unwrap();
    assert!(telemetry.deadline_forced, "{}", telemetry.decision);
    assert!(telemetry.deadline_retry, "{}", telemetry.decision);
    assert!(engine.has_intent(), "{}", telemetry.decision);
    assert_eq!(telemetry.timing_reason, "mandatory_deadline");

}

#[test]
fn must_parry_takes_priority_over_an_earlier_window_on_another_ball() {

    let due = BallTelemetryDto {
        deadline_forced: true,
        conservative_tti_ms: Some(40.0),
        ..fixture().0
    };
    let early = BallTelemetryDto {
        conservative_tti_ms: Some(100.0),
        send_deadline_ms: Some(280.0),
        ..fixture().0
    };
    let mut due = due;
    due.target = Some("local".into());
    let mut early = early;
    early.target = Some("local".into());
    assert!(super::super::tracking::prefer_ball(&due, true, &early, true));
    assert!(!super::super::tracking::prefer_ball(&early, true, &due, true));

}

#[test]
fn must_parry_command_only_deadline_requires_a_proven_new_return() {

    let now = Instant::now();
    let (mut telemetry, mut ball, player, activity) = fixture();
    ball.reported_velocity.x = 100.0;
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {
        tracker.push(
            ball.address,
            Vec3 { x: 12.0 - age as f32 / 10.0, y: 0.0, z: 0.0 },
            Vec3::default(),
            ball.reported_velocity,
            now - Duration::from_millis(age),
        );
    }
    let motion = tracker.estimate(now).unwrap();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    let mut engine = AutoParryEngine { pass_phase: PassPhase::Armed, ..Default::default() };
    assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now));
    engine.return_confirmed = true;
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now));
    assert!(!telemetry.deadline_retry);
    ball.from = Some("local".into());
    assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now));

}

#[derive(Deserialize)]
struct Frame {
    at_us: u64,
    ball: Vec3,
    relative: Vec3,
    reported: Vec3,
    command: Vec3,
    from_local: bool,
    radius: f32,
}

#[path = "deadline/recorded_flags.rs"]
mod recorded_flags;

#[path = "deadline/recorded_retry.rs"]
mod recorded_retry;

#[test]
fn must_parry_first_feedback_recording_keeps_the_unconfirmed_ball_actionable() {

    let margin = recorded_flags::replay_feedback(0);
    assert!(margin >= 60.0, "the shared character flag must not spend this ball's retry: {margin}");

}

#[test]
fn must_parry_second_feedback_recording_keeps_the_unconfirmed_ball_actionable() {

    let margin = recorded_flags::replay_feedback(1);
    assert!(margin >= 60.0, "the shared character flag must not spend this ball's retry: {margin}");

}

#[test]
fn must_parry_multi_ball_feedback_still_requires_an_unconfirmed_inbound_pass() {

    let now = Instant::now();
    for blocked in ["outbound", "ack", "spent", "partial", "target", "stale", "held", "retry"] {

        let mut engine = pending(now);
        let (mut telemetry, ball, player, activity) = fixture();
        telemetry.active_ball_count = 2;
        engine.parry_accepted_sequence = engine.last_action_sequence;
        engine.pass_phase = PassPhase::OutboundProof;
        engine.departure_proven = true;
        match blocked {

            "outbound" => engine.outbound_motion_seen = true,
            "ack" => engine.input_ack_state = InputAckState::Acknowledged,
            "spent" => engine.deadline_generation = Some(7),
            "partial" => engine.last_input_receipt.as_mut().unwrap().partial = true,
            "target" => telemetry.local_target = false,
            "stale" => telemetry.observation_age_ms = Some(81.0),
            "held" => engine.last_action_at = Some(now - Duration::from_millis(23)),
            "retry" => engine.unaccepted_retries = 1,
            _ => unreachable!(),

        }
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now);
        assert!(!telemetry.deadline_retry, "{blocked}");

    }

}

#[test]
fn must_parry_retries_the_unconfirmed_ball_in_the_new_two_ball_recording() {

    let margin = recorded_flags::replay_source(include_str!("fixtures/recorded_contact.json"), 0, false);
    assert!(margin >= 70.0, "the retry must retain an input budget before the recorded death: {margin}");

}

#[test]
fn must_parry_uses_the_contact_window_when_a_jump_makes_the_body_ray_miss() {

    let now = Instant::now();
    let (mut telemetry, mut ball, player, activity) = fixture();
    ball.position = Vec3 { x: -7.291_656_5, y: -7.093_372_3, z: 15.253_704 };
    ball.command_velocity = Some(Vec3 { x: -32.148_308, y: 46.727_654, z: 8.560_76 });
    let observed = Vec3 { x: 45.513_33, y: -2.512_925, z: -90.858_315 };
    let player_velocity = Vec3 { x: 14.339_518, y: 34.316_185, z: -32.117_31 };
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {

        let time = age as f32 / 1_000.0;
        tracker.push(
            ball.address,
            sub(ball.position, scale(observed, time)),
            scale(player_velocity, -time),
            observed,
            now - Duration::from_millis(age),
        );

    }
    let motion = tracker.estimate(now).unwrap();
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    assert!(geometry.ray_toi(ball.position, sub(observed, player_velocity), 0.078_302).is_none());
    telemetry.conservative_tti_ms = Some(130.384_05);
    telemetry.block_input_active = Some(false);
    ball.reported_velocity_valid = false;
    let mut engine = pending(now);
    assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.078_302,
        activity, now));
    assert!(telemetry.deadline_retry, "the character flag is false but the primary is still unconfirmed");
    for invalid in ["stale", "outbound", "player_only", "leaving", "far"] {

        let mut motion = motion;
        let mut ball = ball.clone();
        match invalid {

            "stale" => motion.observation_age_ms = 36.0,
            "outbound" => motion.observed_ball_velocity = scale(observed, -1.0),
            "player_only" => motion.observed_ball_velocity = Vec3::default(),
            "leaving" => motion.player_velocity = scale(observed, 2.0),
            "far" => ball.position = scale(ball.position, 2.0),
            _ => unreachable!(),

        }
        assert!(!engine.mandatory_deadline(&mut telemetry.clone(), &ball, &player, Some(motion), geometry,
            0.078_302, activity, now), "{invalid}");

    }
    telemetry = engine.queue_intent(telemetry);
    let mut input = FakeInput::default();
    let result = engine.dispatch_ready(telemetry, &AutoParrySettings::default(), activity, &mut input, now);
    assert_eq!(input.parries, 1, "{}", result.decision);
    assert_eq!(engine.unaccepted_retries, 1);

}

#[test]
fn must_parry_recorded_death_gets_one_last_attempt_before_impact() {

    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/recorded_deadline.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, length(frames[0].relative), 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(7);
    engine.return_confirmed = true;
    engine.input_ack_state = InputAckState::PendingPrimary;
    engine.last_action_sequence = Some(33);
    engine.last_action_at = Some(now);
    engine.last_input_receipt = Some(receipt(now));
    engine.departure_ready = false;
    let settings = AutoParrySettings { accuracy: 1.5, dot_protection: true, ..Default::default() };
    let activity = fixture().3;
    let mut input = FakeInput::default();
    let mut dispatches = Vec::new();
    for frame in frames {

        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let ball = engine.cache.ball.as_mut().unwrap();
        ball.validated_at = at;
        ball.target_resolved_at = at;
        ball.linear_velocity = Some(0xc000);
        ball.from_attribute = Some(0xf000);
        ball.radius = frame.radius;
        process.set(0xf000 + 0x18, if frame.from_local { *b"local" } else { *b"other" });
        process.set(0xf000 + 0x18 + offsets::misc::string_length(), 5_u64);
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
        if engine.has_intent() {

            assert!(telemetry.deadline_forced && telemetry.deadline_retry);
            dispatches.push(frame.at_us);
            input.completed_at = Some(at);
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);

        }

    }
    eprintln!("must_parry recorded retry at_us={dispatches:?}");
    assert_eq!(dispatches.len(), 1, "the failed recorded primary needs one bounded attempt: {dispatches:?}");
    assert!(dispatches[0] < 163_688, "the input must beat the recorded death by at least 30 ms");
    assert_eq!(engine.pass_generation, 7, "a retry must not invent a new pass");
    assert_eq!(input.parries, 1);

}
