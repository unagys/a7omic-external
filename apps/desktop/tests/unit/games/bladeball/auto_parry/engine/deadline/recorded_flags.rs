use super::*;

#[derive(Deserialize)]
struct Initial {
    receipt: InputReceipt,
    return_confirmed: bool,
    action_age_us: u64,
    #[serde(default)]
    accepted: bool,
}

#[derive(Deserialize)]
struct RecordedFrame {
    at_us: u64,
    ball: BallTelemetryDto,
}

#[derive(Deserialize)]
struct Case {
    generation: u64,
    primary: Option<u64>,
    initial: Initial,
    frames: Vec<RecordedFrame>,
    death_at_us: u64,
    #[serde(default)]
    replay_pass_state: bool,
}

fn replay(index: usize) {

    replay_source(include_str!("../fixtures/recorded_flags.json"), index, true);

}

pub(super) fn replay_source(source: &str, index: usize, parrying: bool) -> f32 {

    replay_case(source, index, Some(parrying))

}

pub(super) fn replay_feedback(index: usize) -> f32 {

    replay_case(include_str!("../fixtures/recorded_feedback.json"), index, None)

}

fn replay_case(source: &str, index: usize, parrying: Option<bool>) -> f32 {

    let mut cases: Vec<Case> = serde_json::from_str(source).unwrap();
    let case = cases.remove(index);
    let now = Instant::now();
    let action_at = now - Duration::from_micros(case.initial.action_age_us);
    let mut receipt = case.initial.receipt;
    receipt.completed_at = Some(action_at);
    let mut engine = AutoParryEngine {
        tracked_ball: Some(0x7000),
        tracked_player_model: Some(0x3000),
        pass_generation: case.generation,
        pass_phase: if case.primary.is_some() {
            PassPhase::Committed
        } else {
            PassPhase::Armed
        },
        fired_generation: case.primary.map(|_| case.generation),
        input_ack_state: if case.primary.is_some() {
            InputAckState::PendingPrimary
        } else {
            InputAckState::Idle
        },
        last_action_sequence: Some(receipt.sequence),
        last_action_at: Some(action_at),
        deadline_action_at: case.primary.map(|_| action_at),
        last_input_receipt: Some(receipt),
        parry_accepted_sequence: case.initial.accepted.then_some(receipt.sequence),
        return_confirmed: case.initial.return_confirmed,
        ..Default::default()
    };
    let activity = fixture().3;
    let mut input = FakeInput::default();
    let mut tracker = MotionTracker::default();
    let mut sent_at = Vec::new();
    for frame in case.frames {

        let at = now + Duration::from_micros(frame.at_us);
        let mut telemetry = frame.ball;
        if case.replay_pass_state && engine.unaccepted_retries == 0 {

            engine.pass_phase = match telemetry.pass_phase.as_str() {

                "committed" => PassPhase::Committed,
                "outbound_proof" => PassPhase::OutboundProof,
                phase => panic!("unexpected recorded phase: {phase}"),

            };
            engine.departure_proven = engine.pass_phase == PassPhase::OutboundProof;
            engine.outbound_motion_seen = telemetry.outbound_motion_seen;

        }
        let position = telemetry.position.unwrap();
        let relative = telemetry.relative_position.unwrap();
        let player_position = sub(position, relative);
        let reported = telemetry.velocity.unwrap();
        tracker.push(0x7000, position, player_position, reported, at);
        let motion = tracker.estimate(at);
        let ball = BallState {
            address: 0x7000,
            name: "ball".into(),
            target: "local".into(),
            from: Some("other".into()),
            position,
            reported_velocity: reported,
            reported_velocity_valid: true,
            command_velocity: telemetry.command_velocity,
            radius: telemetry.ball_radius.unwrap(),
            snapshot_consistent: telemetry.snapshot_consistent,
        };
        let player = PlayerState { position: Some(player_position), ..fixture().2 };
        let geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        let age = telemetry.block_input_age_ms.unwrap();
        engine.parry_sample = Some(ParrySample {
            model: 0x3000,
            started: at - Duration::from_secs_f32(age / 1000.0),
            observed: at,
            parrying: telemetry.block_input_active,
        });
        let hard_lead = telemetry.hard_deadline_ms.unwrap() / 1000.0;
        let due = engine.mandatory_deadline(&mut telemetry, &ball, &player, motion, geometry, hard_lead, activity, at);
        if due && (engine.fired_generation.is_none() || telemetry.deadline_retry) {

            if let Some(parrying) = parrying {
                assert_eq!(telemetry.block_input_active, Some(parrying));
            }
            assert_eq!(telemetry.deadline_retry, case.primary.is_some());
            telemetry = engine.queue_intent(telemetry);
            input.completed_at = Some(at);
            let before = input.parries;
            let result = engine.dispatch_ready(telemetry, &AutoParrySettings::default(), activity, &mut input, at);
            assert!(input.parries > before, "case={index}, reason={}", result.decision);
            sent_at.push(frame.at_us);

        }

    }
    assert_eq!(input.parries, 1, "case={index}, sends={sent_at:?}");
    assert!(sent_at[0] < case.death_at_us);
    assert_eq!(engine.pass_generation, case.generation);
    let margin = (case.death_at_us - sent_at[0]) as f32 / 1000.0;
    eprintln!("recorded_flags case={index} before_death_ms={margin}");
    margin

}

#[test]
fn first_recorded_homing_ball_gets_a_last_attempt_despite_the_character_flag() {

    replay(0);

}

#[test]
fn second_recorded_ball_does_not_wait_out_the_network_budget() {

    replay(1);

}

#[test]
fn single_recorded_new_pass_reaches_dispatch_while_the_old_flag_is_active() {

    replay(2);

}
