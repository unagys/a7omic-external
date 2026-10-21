use super::*;
use crate::games::bladeball::target::CursorTarget;
use crate::shared::math::Vec2;

#[derive(Deserialize)]
struct Frame {
    at_us: u64,
    ball: Vec3,
    relative: Vec3,
    reported: Vec3,
    command: Vec3,
    local_target: bool,
    from_local: bool,
    opponent: Vec3,
    radius: f32,
}

#[derive(Debug)]
struct Dispatch {
    at_us: u64,
    generation: u64,
    retry: bool,
}

fn primary_receipt(now: Instant) -> InputReceipt {

    InputReceipt {
        sequence: 136,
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

fn replay(opponent: bool) -> (AutoParryEngine, Vec<Dispatch>) {

    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/recorded_return.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 20.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_generation = 6;
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(6);
    engine.return_confirmed = true;
    engine.departure_ready = false;
    engine.input_ack_state = InputAckState::PendingPrimary;
    engine.input_ack_reason = "awaiting_physical_evidence";
    engine.last_action_at = Some(now - Duration::from_millis(1));
    engine.last_action_sequence = Some(136);
    engine.last_input_receipt = Some(primary_receipt(now));
    engine.pass_min_distance = Some(length(frames[0].relative));
    engine.last_local_target = true;
    let settings = AutoParrySettings { accuracy: 1.5, dot_protection: true, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let mut dispatches = Vec::new();
    for frame in frames {

        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.from_attribute = Some(0xf000);
        cached.radius = frame.radius;
        process.set(0xf000 + 0x18, if frame.from_local { *b"local" } else { *b"other" });
        process.set(0xf000 + 0x18 + offsets::misc::string_length(), 5_u64);
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        process.set(0xa000 + 0x18, if frame.local_target { *b"local" } else { *b"other" });
        if opponent {
            engine.set_return_target(Some(&CursorTarget {
                player_address: 0x21000,
                character_address: 0x31000,
                generation: 1,
                name: "other".into(),
                projected: false,
                screen: Vec2::default(),
                cursor: Vec2::default(),
                view_center: Vec2::default(),
                screen_distance: 0.0,
                sampled_at_ms: unix_ms(),
                position: Some(frame.opponent),
            }));
        }
        let activity = FeatureActivity {
            closest_player_distance: Some(length(sub(frame.opponent, sub(frame.ball, frame.relative)))),
            ..activity
        };
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
        if std::env::var_os("FATOMIC_TEST_RECORDED_TRACE").is_some() {
            eprintln!("recorded_return={}", serde_json::json!({
                "at_us": frame.at_us, "decision": telemetry.decision, "generation": engine.pass_generation,
                "phase": engine.pass_phase.as_str(), "departure": engine.departure_proven,
                "outbound_seen": engine.outbound_motion_seen, "opponent_reached": engine.opponent_reached,
                "ack": telemetry.input_ack_state, "minimum": engine.pass_min_distance, "peak": engine.outbound_peak_distance,
                "tti_ms": telemetry.conservative_tti_ms, "intent": engine.has_intent(),
            }));
        }
        if engine.has_intent() {

            dispatches.push(Dispatch {
                at_us: frame.at_us,
                generation: telemetry.pass_generation,
                retry: telemetry.deadline_retry,
            });
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);

        }

    }
    (engine, dispatches)

}

#[test]
fn recorded_return_rearms_after_opponent_contact_with_a_leading_inbound_command() {

    let (_, dispatches) = replay(true);
    assert_eq!(dispatches.len(), 2, "the unconfirmed recorded return needs a primary and one retry: {dispatches:?}");
    assert!(!dispatches[0].retry && dispatches[1].retry, "only one input may start the new return");
    assert_eq!(dispatches[0].generation, dispatches[1].generation, "retry cannot create another return");
    assert!(dispatches[0].at_us <= 240_000, "the primary must beat death by at least 50 ms: {dispatches:?}");
    assert!(dispatches[1].at_us >= dispatches[0].at_us + 24_000 && dispatches[1].at_us < 290_000);

}

#[test]
fn recorded_return_without_opponent_contact_keeps_the_same_pass_locked() {

    let (engine, dispatches) = replay(false);
    assert!(dispatches.is_empty(), "an unchanged-role self-curve is not a new throw: {dispatches:?}");
    assert_eq!(engine.pass_generation, 6);

}

#[test]
fn recorded_return_outbound_proof_does_not_wait_for_a_leading_command() {

    let mut engine = AutoParryEngine {
        pass_generation: 6,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(6),
        input_ack_state: InputAckState::PendingPrimary,
        return_confirmed: true,
        pass_min_distance: Some(10.0),
        last_local_target: true,
        last_command_velocity: Some(Vec3 { x: -200.0, y: 0.0, z: 0.0 }),
        last_action_sequence: Some(136),
        last_input_receipt: Some(primary_receipt(Instant::now())),
        ..Default::default()
    };
    let motion = estimate(Vec3 { x: 200.0, y: 0.0, z: 0.0 }, -200.0, 4.0, 0.02);
    engine.sync_pass(motion, true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    assert!(engine.departure_proven && engine.outbound_motion_seen);
    assert_eq!(engine.pass_generation, 6);
    assert_eq!(engine.fired_generation, Some(6));

}

#[test]
fn recorded_return_weak_physical_evidence_cannot_replace_the_command_guard() {

    for invalid in 0..8 {

        let mut engine = AutoParryEngine {
            pass_generation: 6,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(6),
            input_ack_state: InputAckState::PendingPrimary,
            return_confirmed: true,
            pass_min_distance: Some(10.0),
            last_local_target: true,
            last_command_velocity: Some(Vec3 { x: -200.0, y: 0.0, z: 0.0 }),
            last_action_sequence: Some(136),
            last_input_receipt: Some(primary_receipt(Instant::now())),
            ..Default::default()
        };
        let mut motion = estimate(Vec3 { x: 200.0, y: 0.0, z: 0.0 }, -200.0, 4.0, 0.02);
        match invalid {

            0 => motion.distinct_segments = 1,
            1 => motion.observation_age_ms = 51.0,
            2 => motion.observed_ball_velocity.x = -200.0,
            3 => motion.observed_ball_velocity = Vec3::default(),
            4 => engine.last_input_receipt = None,
            5 => engine.last_action_sequence = Some(137),
            6 => engine.last_input_receipt.as_mut().unwrap().partial = true,
            _ => engine.return_confirmed = false,

        }
        engine.sync_pass(motion, true);
        assert_eq!(engine.pass_phase, PassPhase::Committed, "invalid evidence case {invalid}");
        assert!(!engine.departure_proven);

    }

}
