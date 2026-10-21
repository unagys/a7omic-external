use super::*;

#[test]
fn cooldown_response_does_not_ack_submitted_input() {

    for sent in [1, 2] {

        let now = Instant::now();
        let mut engine = AutoParryEngine {
            pass_generation: 100,
            pass_phase: PassPhase::Armed,
            block_cooldown_known: true,
            recovery_retry_limit: 1,
            ..Default::default()
        };
        let settings = AutoParrySettings::default();
        let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
        let mut input = FakeInput { sent: Some(sent), ..Default::default() };
        let mut telemetry = engine.dispatch_ready(
            BallTelemetryDto { distance: Some(20.655468), ..Default::default() },
            &settings,
            activity,
            &mut input,
            now,
        );
        assert_eq!(telemetry.input_ack_state, "input_unconfirmed");
        for delay in [62, 100, 136] {

            assert!(!engine.recover_unaccepted_pass(
                true,
                true,
                true,
                12.501869,
                640.0,
                true,
                Some(0.008690898),
                now + Duration::from_millis(delay),
            ));
            assert!(!engine.prepare_generation(&mut telemetry, &settings, false));
            assert_eq!(engine.fired_generation, Some(100));

        }
        engine.block_cooldown_active = true;
        engine.update_input_ack(now + Duration::from_millis(137));
        assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);
        assert_eq!(engine.input_ack_reason, "awaiting_physical_evidence");
        assert_eq!(engine.unaccepted_retries, 0);
        assert_eq!(input.parries, 1);

    }

}

#[test]
fn submitted_normal_primary_cannot_rearm_on_the_same_inbound_approach() {

    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_generation: 12,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(12),
        last_action_at: Some(now),
        last_action_sequence: Some(44),
        committed_distance: Some(55.0),
        input_ack_state: InputAckState::PendingPrimary,
        block_cooldown_known: false,
        tuning: AutoParryTuningSettings {
            recovery_enabled: true,
            recovery_delay_ms: 1,
            recovery_normal_delay_ms: 1,
            recovery_distance: 4.0,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(!engine.recover_unaccepted_pass(
        false,
        true,
        true,
        20.0,
        500.0,
        true,
        Some(0.010),
        now + Duration::from_millis(100),
    ));
    assert_eq!(engine.fired_generation, Some(12));
    assert_eq!(engine.pass_phase, PassPhase::Committed);
    assert_eq!(
        engine.input_ack_reason,
        "submitted_primary_response_unknown"
    );

}

fn ack_ball(address: usize, target: &str, from: Option<&str>, command: Vec3) -> BallState {

    BallState {
        address,
        name: "ball".to_string(),
        target: target.to_string(),
        from: from.map(str::to_string),
        position: Vec3 { x: 21.0, y: 0.0, z: 0.0 },
        reported_velocity: command,
        reported_velocity_valid: true,
        command_velocity: Some(command),
        radius: 1.5,
        snapshot_consistent: true,
    }

}

fn pending_ack(now: Instant, ball: usize) -> AutoParryEngine {

    AutoParryEngine {
        tracked_ball: Some(ball),
        pass_generation: 9,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(9),
        departure_proven: true,
        outbound_motion_seen: true,
        last_action_at: Some(now),
        committed_distance: Some(20.0),
        input_ack_state: InputAckState::PendingPrimary,
        input_ack_reason: "awaiting_physical_evidence",
        ..Default::default()
    }

}

#[test]
fn same_ball_physical_outbound_acknowledges_local_input() {

    let now = Instant::now();
    let ball_address = 0xb411;
    let mut engine = pending_ack(now, ball_address);
    let ball = ack_ball(ball_address, "local", None, Vec3 { x: 100.0, y: 0.0, z: 0.0 });
    let motion = estimate(Vec3 { x: 100.0, y: 0.0, z: 0.0 }, -100.0, 1.0, 0.010);

    assert!(engine.observe_physical_ack(
        &ball,
        "local",
        motion.relative,
        Some(motion),
        true,
        now + Duration::from_millis(10),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::Acknowledged);
    assert_eq!(engine.input_ack_reason, "physical_outbound");
    assert_eq!(engine.input_ack_latency_ms, Some(10.0));

}

#[test]
fn a_late_physical_departure_acknowledges_an_exhausted_retry_in_full_evaluation() {

    let now = Instant::now();
    for invalid_receipt in [false, true] {

        let (process, mut engine) = generation::return_fixture(now, 21.0, 1, 1.0);
        let action_at = now - Duration::from_millis(100);
        engine.input_ack_state = InputAckState::PendingRetry;
        engine.last_action_at = Some(action_at);
        engine.last_action_sequence = Some(23);
        engine.unaccepted_retries = 1;
        engine.last_input_receipt = Some(InputReceipt {
            sequence: if invalid_receipt { 22 } else { 23 },
            requested: 1,
            sent: 1,
            started_at_ms: 1,
            completed_at_ms: 1,
            completed_at: Some(action_at),
            dispatch_ms: 0.6,
            permit_us: 1,
            ownership_us: 0,
            send_us: 600,
            partial: false,
        });
        engine.update_input_ack(now);
        assert_eq!(engine.input_ack_state, InputAckState::Exhausted);
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: 24.0, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: 100.0, y: 0.0, z: 0.0 });
        let activity = FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            input_allowed: true,
            ..Default::default()
        };
        let telemetry = engine
            .evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &AutoParrySettings::default(), activity, 4.0, now)
            .unwrap();
        assert_eq!(engine.input_ack_state, if invalid_receipt { InputAckState::Exhausted } else { InputAckState::Acknowledged }, "{telemetry:?}");
        assert_eq!(engine.pass_generation, 7);
        assert_eq!(engine.fired_generation, Some(7));
        assert_eq!(engine.unaccepted_retries, 1);
        assert!(!engine.has_intent());

    }

}

#[test]
fn local_from_departure_acknowledges_without_global_counter() {

    let now = Instant::now();
    let ball_address = 0xb411;
    let mut engine = pending_ack(now, ball_address);
    let command = Vec3 { x: 120.0, y: 0.0, z: 0.0 };
    let ball = ack_ball(ball_address, "other", Some("local"), command);

    assert!(engine.observe_physical_ack(
        &ball,
        "local",
        Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        },
        None,
        false,
        now + Duration::from_millis(12),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::Acknowledged);
    assert_eq!(
        engine.input_ack_reason,
        "local_departure_with_outbound_command"
    );

}

#[test]
fn foreign_departure_and_wrong_ball_cannot_ack_local_input() {

    let now = Instant::now();
    let ball_address = 0xb411;
    let mut engine = pending_ack(now, ball_address);
    let command = Vec3 { x: 120.0, y: 0.0, z: 0.0 };
    let foreign = ack_ball(ball_address, "other", Some("someone_else"), command);
    let wrong_ball = ack_ball(ball_address + 1, "other", Some("local"), command);
    let relative = Vec3 { x: 20.0, y: 0.0, z: 0.0 };

    assert!(!engine.observe_physical_ack(
        &foreign,
        "local",
        relative,
        None,
        false,
        now + Duration::from_millis(10),
    ));
    assert!(!engine.observe_physical_ack(
        &wrong_ball,
        "local",
        relative,
        None,
        false,
        now + Duration::from_millis(11),
    ));
    assert_eq!(engine.input_ack_state, InputAckState::PendingPrimary);

}

#[test]
fn acknowledged_pass_waits_for_a_distinct_target_return() {

    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        component: f32,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/ack_target_lag.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.input_ack_state = InputAckState::Acknowledged;
    engine.departure_ready = false;
    engine.pass_min_distance = Some(48.70147);
    engine.last_local_target = true;
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 });
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut decisions = Vec::new();
    let mut premature = Vec::new();
    for frame in frames {

        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cooldown.local_player = 0x2000;
        engine.cooldown.gradient = Some(0xd000);
        engine.cooldown.resolved_at = Some(at);
        process.set(0xd000 + offsets::ui_gradient::offset() + size_of::<f32>(), frame.component);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        process.set(0xa000 + 0x18, if frame.local_target { *b"local" } else { *b"other" });
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
        if frame.hold && engine.has_intent() {
            premature.push((frame.at_us, telemetry.decision.clone(), telemetry.conservative_tti_ms));
        }
        if frame.return_ready {

            decisions.push((
                frame.at_us,
                telemetry.decision.clone(),
                telemetry.required_lead_ms,
                telemetry.conservative_tti_ms,
            ));
            returned |= engine.has_intent();

        }

    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the actual target return must remain eligible: {decisions:?}"
    );

}
