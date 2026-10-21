use super::*;

#[derive(Deserialize)]
struct Frame {
    at_us: u64,
    before_death_ms: i64,
    ball: Vec3,
    relative: Vec3,
    reported: Vec3,
    command: Vec3,
    local_target: bool,
    from_local: bool,
    component: f32,
}

fn replay(with_origin: bool) -> Vec<(i64, u64)> {

    replay_frames(include_str!("fixtures/return_deadline.json"), with_origin)

}

fn replay_frames(source: &str, with_origin: bool) -> Vec<(i64, u64)> {

    replay_frames_with_ack(source, with_origin, InputAckState::Acknowledged)

}

fn replay_frames_with_ack(source: &str, with_origin: bool, input_ack_state: InputAckState) -> Vec<(i64, u64)> {

    let frames: Vec<Frame> = serde_json::from_str(source).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 100.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.input_ack_state = input_ack_state;
    engine.input_ack_reason = if input_ack_state == InputAckState::Acknowledged {
        "fixture_acknowledged"
    } else {
        "awaiting_physical_evidence"
    };
    engine.last_action_at = Some(now - Duration::from_millis(1));
    engine.last_local_target = true;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        closest_player_distance: Some(22.952951),
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let mut dispatches = Vec::new();
    for frame in frames {

        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        engine.cooldown.local_player = 0x2000;
        engine.cooldown.gradient = Some(0xd000);
        engine.cooldown.resolved_at = Some(at);
        process.set(0xd000 + offsets::ui_gradient::offset() + size_of::<f32>(), frame.component);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.from_attribute = with_origin.then_some(0xe000);
        process.set(0xe000 + 0x18, if frame.from_local { *b"local" } else { *b"other" });
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        process.set(0xa000 + 0x18, if frame.local_target { *b"local" } else { *b"other" });
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
        if std::env::var_os("FATOMIC_TEST_RETURN_TRACE").is_some() {
            eprintln!("return_trace={}", serde_json::json!({
                "at_us": frame.at_us,
                "before_death_ms": frame.before_death_ms,
                "local_target": frame.local_target,
                "from_local": frame.from_local,
                "decision": telemetry.decision,
                "phase": engine.pass_phase.as_str(),
                "generation": engine.pass_generation,
                "intent": engine.has_intent(),
                "ack": telemetry.input_ack_state,
                "ack_reason": telemetry.input_ack_reason,
                "accepted_sequence": engine.parry_accepted_sequence,
                "last_sequence": engine.last_action_sequence,
                "receipt": engine.last_input_receipt.as_ref().map(|receipt| (
                    receipt.sequence, receipt.sent, receipt.requested, receipt.partial,
                )),
                "departure_proven": engine.departure_proven,
                "outbound_seen": engine.outbound_motion_seen,
                "target_departed": engine.target_departed,
                "origin_departed": engine.origin_departed,
                "opponent_reached": engine.opponent_reached,
                "return_target": engine.return_target.as_ref().map(|target| target.name.as_str()),
                "minimum": engine.pass_min_distance,
                "peak": engine.outbound_peak_distance,
                "return_confirmed": engine.return_confirmed,
                "cooldown_rearmed": telemetry.cooldown_rearmed,
                "origin_rearmed": telemetry.origin_rearmed,
                "tti_ms": telemetry.conservative_tti_ms,
                "closing_speed": telemetry.closing_speed,
                "required_lead_ms": telemetry.required_lead_ms,
                "contact": telemetry.current_contact,
            }));
        }
        if engine.has_intent() {

            assert!(frame.local_target || telemetry.predictive_return);
            dispatches.push((frame.before_death_ms, engine.pass_generation));
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);

        }

    }
    dispatches

}

#[test]
fn cooldown_pulse_does_not_hide_the_next_standoff_turn() {

    let dispatches =
        replay_frames_with_ack(include_str!("fixtures/cooldown_pulse_return.json"), true, InputAckState::Acknowledged);
    assert_eq!(
        dispatches.len(),
        1,
        "the captured standoff return needs exactly one fresh input: {dispatches:?}"
    );
    assert!(
        dispatches[0].0 <= -96,
        "the input must beat the replicated target edge at -48 ms: {dispatches:?}"
    );

}

#[test]
fn a_new_command_cycle_after_cooldown_can_rearm_a_held_target() {

    let dispatches = replay_frames(include_str!("fixtures/cooldown_return.json"), true);
    assert_eq!(
        dispatches.len(),
        2,
        "one input for each command cycle: {dispatches:?}"
    );
    assert!(
        dispatches[1].0 <= -80,
        "return must rearm before contact: {dispatches:?}"
    );
    assert_ne!(dispatches[0].1, dispatches[1].1);

}

#[test]
fn hidden_return_and_following_targeted_return_fire_once_each() {

    let dispatches = replay(true);
    assert_eq!(
        dispatches.len(),
        2,
        "one input for each physical return: {dispatches:?}"
    );
    assert!(
        dispatches[0].0 <= -375 && dispatches[1].0 <= -100,
        "both returns must beat their visual contact: {dispatches:?}"
    );
    assert_ne!(dispatches[0].1, dispatches[1].1);

}

#[test]
fn missing_parrier_evidence_keeps_the_physical_turn_guard() {

    let dispatches = replay(false);
    assert!(
        dispatches.iter().all(|(at, _)| *at > -100),
        "{dispatches:?}"
    );

}

#[test]
fn incomplete_roles_discard_confirmed_return_before_dispatch() {

    for invalid in 0..5 {

        let mut engine = AutoParryEngine {
            pass_generation: 8,
            pass_phase: PassPhase::Armed,
            return_confirmed: true,
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: String::new(),
            target: "local".to_string(),
            from: Some("other".to_string()),
            position: Vec3::default(),
            reported_velocity: Vec3::default(),
            reported_velocity_valid: true,
            command_velocity: None,
            radius: 1.5,
            snapshot_consistent: true,
        };
        match invalid {

            0 => ball.from = None,
            1 => ball.from = Some(String::new()),
            2 => ball.from = Some("local".to_string()),
            3 => ball.target = "other".to_string(),
            _ => ball.snapshot_consistent = false,

        }
        assert!(!engine.sync_origin_return(&ball, "local", Vec3::default(), None));
        assert!(!engine.return_confirmed, "invalid role case {invalid}");

    }

}
