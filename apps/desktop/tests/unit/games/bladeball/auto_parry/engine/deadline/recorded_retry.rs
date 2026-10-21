use super::*;

#[derive(Deserialize)]
struct RecordedFrame {
    at_us: u64,
    ball: BallTelemetryDto,
}

#[derive(Deserialize)]
struct Case {
    sequence: u64,
    primary: InputReceipt,
    age_us: u64,
    frames: Vec<RecordedFrame>,
}

#[test]
fn a_measured_ping_keeps_the_same_ball_retry_inflight_until_feedback_can_return() {

    let now = Instant::now();
    for age in [23, 24, 46, 47, 80] {
        for contact in [false, true] {

            let mut engine = pending(now);
            engine.deadline_action_at = Some(now - Duration::from_millis(age));
            let (mut telemetry, mut ball, player, activity) = fixture();
            telemetry.active_ball_count = 2;
            telemetry.ping_ms = Some(47.0);
            if contact {
                ball.position = Vec3::default();
            }
            let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
            assert!(engine.mandatory_deadline(&mut telemetry, &ball, &player, None, geometry, 0.106, activity, now));
            assert_eq!(telemetry.deadline_retry, age >= if contact { 24 } else { 47 },
                "age={age}, contact={contact}");

        }
    }

}

#[test]
fn a_slowing_ball_cannot_retry_on_its_older_fast_pace() {

    let now = Instant::now();
    let (mut telemetry, mut ball, player, activity) = fixture();
    ball.position.x = 38.0;
    ball.reported_velocity_valid = false;
    ball.command_velocity = Some(Vec3 { x: -20.0, y: 0.0, z: 0.0 });
    let mut tracker = MotionTracker::default();
    for age in [30, 20, 10, 0] {
        tracker.push(
            ball.address,
            Vec3 { x: 38.0 + age as f32 * 0.3, y: 0.0, z: 0.0 },
            Vec3::default(),
            Vec3 { x: -300.0, y: 0.0, z: 0.0 },
            now - Duration::from_millis(age),
        );
    }
    let mut motion = tracker.estimate(now).unwrap();
    motion.observed_ball_velocity = Vec3 { x: -20.0, y: 0.0, z: 0.0 };
    let mut engine = pending(now);
    engine.deadline_action_at = Some(now - primary_hold);
    telemetry.conservative_tti_ms = Some(400.0);
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, 0.106, activity, now));
    assert!(!telemetry.deadline_retry);

}

#[test]
fn an_inflight_primary_does_not_retry_on_a_recorded_displacement_spike() {

    let cases: Vec<Case> = serde_json::from_str(include_str!("../fixtures/recorded_retry.json")).unwrap();
    for case in cases {

        let now = Instant::now();
        let mut tracker = MotionTracker::default();
        let first_at = case.frames[0].at_us;
        for frame in &case.frames {

            let position = frame.ball.position.unwrap();
            let player = sub(position, frame.ball.relative_position.unwrap());
            tracker.push(
                0x7000,
                position,
                player,
                frame.ball.velocity.unwrap(),
                now + Duration::from_micros(frame.at_us - first_at),
            );

        }
        let last = case.frames.last().unwrap();
        let at = now + Duration::from_micros(last.at_us - first_at);
        let mut telemetry = last.ball.clone();
        let mut motion = tracker.estimate(at).unwrap();
        // the recording retains the live displacement vector; pacing is reconstructed from its preceding samples.
        motion.observed_ball_velocity = telemetry.observed_ball_velocity.unwrap();
        motion.player_velocity = telemetry.player_velocity.unwrap();
        motion.reported_trusted = telemetry.reported_velocity_trusted;
        let ball = BallState {
            position: telemetry.position.unwrap(),
            reported_velocity: telemetry.velocity.unwrap(),
            command_velocity: telemetry.command_velocity,
            radius: telemetry.ball_radius.unwrap(),
            ..fixture().1
        };
        let player = PlayerState {
            position: Some(sub(ball.position, telemetry.relative_position.unwrap())),
            fallback_radius: telemetry.player_collision_radius.unwrap(),
            ..fixture().2
        };
        let action_at = at - Duration::from_micros(case.age_us);
        let mut receipt = case.primary;
        receipt.completed_at = Some(action_at);
        let engine = AutoParryEngine {
            pass_generation: telemetry.pass_generation,
            fired_generation: Some(telemetry.pass_generation),
            last_action_sequence: Some(receipt.sequence),
            last_action_at: Some(action_at),
            deadline_action_at: Some(action_at),
            last_input_receipt: Some(receipt),
            return_confirmed: telemetry.return_confirmed,
            ..pending(at)
        };
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        let hard_lead = telemetry.hard_deadline_ms.unwrap() / 1000.0;
        engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry, hard_lead, fixture().3, at);
        eprintln!("recorded retry={} age_ms={} latest={} paced={} due={}", case.sequence,
            case.age_us as f32 / 1000.0, length(motion.observed_ball_velocity),
            length(add(motion.paced_velocity, motion.player_velocity)), telemetry.deadline_retry);
        assert!(!telemetry.deadline_retry, "sequence {} must retain the pending primary's response budget", case.sequence);

    }

}

#[test]
fn a_recorded_displacement_spike_does_not_force_an_early_primary() {

    let frames: Vec<RecordedFrame> = serde_json::from_str(include_str!("../fixtures/recorded_primary.json")).unwrap();
    let now = Instant::now();
    let first_at = frames[0].at_us;
    let mut tracker = MotionTracker::default();
    for frame in &frames {

        let position = frame.ball.position.unwrap();
        tracker.push(
            0x7000,
            position,
            sub(position, frame.ball.relative_position.unwrap()),
            frame.ball.velocity.unwrap(),
            now + Duration::from_micros(frame.at_us - first_at),
        );

    }
    let last = frames.last().unwrap();
    let at = now + Duration::from_micros(last.at_us - first_at);
    let mut telemetry = last.ball.clone();
    let mut motion = tracker.estimate(at).unwrap();
    motion.observed_ball_velocity = telemetry.observed_ball_velocity.unwrap();
    motion.player_velocity = telemetry.player_velocity.unwrap();
    motion.reported_trusted = telemetry.reported_velocity_trusted;
    let ball = BallState {
        position: telemetry.position.unwrap(),
        reported_velocity: telemetry.velocity.unwrap(),
        command_velocity: telemetry.command_velocity,
        radius: telemetry.ball_radius.unwrap(),
        ..fixture().1
    };
    let player = PlayerState {
        position: Some(sub(ball.position, telemetry.relative_position.unwrap())),
        fallback_radius: telemetry.player_collision_radius.unwrap(),
        ..fixture().2
    };
    let engine = AutoParryEngine {
        pass_generation: telemetry.pass_generation,
        return_confirmed: true,
        pass_phase: PassPhase::Armed,
        ..Default::default()
    };
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
    let hard_lead = telemetry.hard_deadline_ms.unwrap() / 1_000.0;
    assert!(length(motion.observed_ball_velocity) > 600.0);
    assert!(length(add(motion.paced_velocity, motion.player_velocity)) < 200.0);
    assert!(!engine.mandatory_deadline(&mut telemetry, &ball, &player, Some(motion), geometry,
        hard_lead, fixture().3, at), "one displacement spike must not spend the new pass's input");
    assert!(!telemetry.deadline_retry);

}

#[test]
fn a_confirmed_speed_boost_still_forces_the_primary_deadline() {

    let now = Instant::now();
    for reported_boost in [false, true] {

        let (mut telemetry, mut ball, player, activity) = fixture();
        ball.position.x = 46.0;
        ball.command_velocity = Some(Vec3 { x: -700.0, y: 0.0, z: 0.0 });
        ball.reported_velocity.x = if reported_boost { -700.0 } else { -100.0 };
        let mut tracker = MotionTracker::default();
        for (age, position) in [
            (60, 64.0),
            (50, 63.0),
            (40, 62.0),
            (30, 61.0),
            (20, 60.0),
            (10, 53.0),
            (0, 46.0),
        ] {
            tracker.push(
                ball.address,
                Vec3 { x: position, y: 0.0, z: 0.0 },
                Vec3::default(),
                ball.reported_velocity,
                now - Duration::from_millis(age),
            );
        }
        let motion = tracker.estimate(now).unwrap();
        assert!(length(motion.paced_velocity) > 690.0);
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        assert!(AutoParryEngine::default().mandatory_deadline(
            &mut telemetry, &ball, &player, Some(motion), geometry, 0.070, activity, now,
        ), "confirmed boost must retain its deadline, reported_boost={reported_boost}");

    }

}
