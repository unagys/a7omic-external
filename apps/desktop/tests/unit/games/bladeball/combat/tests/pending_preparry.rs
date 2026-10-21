use super::*;
use crate::games::bladeball::combat::tests::{FakeCalls, FakeInput};
use crate::services::input::InputWorker;
use std::sync::{Arc, Mutex, mpsc};

enum Reply {
    Receipt,
    Cancelled,
    Error,
}

struct GatedInput {
    input: FakeInput,
    entered: mpsc::Sender<()>,
    finish: mpsc::Receiver<Reply>,
}

impl InputSink for GatedInput {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        panic!("preparry entered the synchronous input path");

    }

    fn send_guarded(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        self.entered.send(()).unwrap();
        match self.finish.recv().unwrap() {

            Reply::Receipt => self.input.send_input(request),
            Reply::Cancelled => Ok(InputDispatchReceipt::Cancelled),
            Reply::Error => Err("opaque preparry submission error".into()),

        }

    }

    fn release(&mut self, parry_type: ParryType, key: u16) {

        self.input.release(parry_type, key);

    }
}

struct Fixture {
    engine: CombatEngine,
    ball: BallTelemetryDto,
    rally: RallySnapshot,
    encounter: u64,
    sender: mpsc::Sender<Reply>,
    calls: Arc<Mutex<FakeCalls>>,
}

fn vector(x: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z: 0.0 }

}

fn fixture(external2: bool) -> Fixture {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let (entered, waiting) = mpsc::channel();
    let (sender, finish) = mpsc::channel();
    let worker = InputWorker::spawn(GatedInput { input: FakeInput { calls: calls.clone() }, entered, finish });
    let auto_parry = AutoParryEngine {
        tracked_ball: Some(0x10),
        tracked_player_model: Some(11),
        pass_generation: 1,
        ..Default::default()
    };
    let mut engine = CombatEngine::with_input(Box::new(worker), auto_parry, now);
    engine.input.revision = Some(9);
    let mut ball = BallTelemetryDto {
        ball_id: Some("0000000000000010".into()),
        local_player: Some("local".into()),
        target: Some("opponent".into()),
        from: Some("third".into()),
        real_ball: true,
        local_alive: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        position: Some(vector(12.0)),
        relative_position: Some(vector(12.0)),
        observed_ball_velocity: Some(vector(-500.0)),
        player_velocity: Some(vector(0.0)),
        reported_velocity_valid: true,
        reported_velocity_trusted: true,
        ball_radius: Some(1.0),
        observation_age_ms: Some(0.0),
        replication_interval_ms: Some(10.0),
        required_lead_ms: Some(70.0),
        derived_speed: Some(500.0),
        pass_generation: 1,
        ..Default::default()
    };
    let roster = PlayerRosterSnapshot {
        sequence: 1000,
        updated_at_ms: 1000,
        sample_time: None,
        players: Arc::from([PlayerSnapshot {
            key: PlayerKey { player_address: 2, generation: 1 },
            character_address: 22,
            name: "opponent".into(),
            health: 100.0,
            position: Some(vector(4.0)),
            root_velocity: Some(vector(0.0)),
            updated_at_ms: 1000,
            ..Default::default()
        }]),
    };
    assert!(!engine.preparry.observe(&ball, &roster, Some(11), 70.0, 1000, now));
    ball.position = Some(vector(7.0));
    ball.relative_position = Some(vector(7.0));
    assert!(engine.preparry.observe(&ball, &roster, Some(11), 70.0, 1010, now + Duration::from_millis(10)));
    let context = engine.preparry.pending.as_mut().unwrap();
    context.deadline = now + Duration::from_secs(5);
    let encounter = context.encounter;
    let rally = engine.observe_rally(&ball, now);
    ball = engine.dispatch_preparry(ball, &AppSettings::default(), external2, now);
    assert_eq!(ball.decision, "preparry_input_pending");
    waiting
        .recv_timeout(Duration::from_secs(2))
        .expect("preparry worker did not reach the synthetic barrier");
    Fixture { engine, ball, rally, encounter, sender, calls }

}

fn completion(fixture: &mut Fixture) -> (PendingPreparry, InputCompletion) {

    let mut pending = fixture.engine.pending_preparry.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {

        assert!(Instant::now() < deadline, "preparry completion was not delivered");
        if let Some(completion) = pending.ticket.as_mut().unwrap().poll() {
            return (pending, completion);
        }
        std::thread::yield_now();

    }

}

fn publish(fixture: &mut Fixture) -> RallySnapshot {

    let rally = fixture.engine.observe_rally(&fixture.ball, Instant::now());
    fixture
        .engine
        .preparry
        .observe_lifecycle(&fixture.ball, fixture.engine.auto_parry.tracked_player_model, &rally);
    fixture.engine.preparry.bind_return(&mut fixture.engine.action_ledger, &rally);
    fixture.engine.observe_pending_preparry(&mut fixture.ball, true);
    rally

}

#[test]
fn preparry_admits_one_ticket_and_keeps_the_original_speculative_reservation() {

    for external2 in [false, true] {

        let mut fixture = fixture(external2);
        assert!(fixture.engine.pending_input());
        assert!(!fixture.engine.preparry.blocks());
        assert_eq!(fixture.engine.action_ledger.reserve_preparry(&fixture.rally, fixture.encounter), Err(action_ledger::PermitDenied::AlreadyReserved));
        fixture.sender.send(Reply::Receipt).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        fixture.engine.complete_preparry(pending, receipt, true, true);
        publish(&mut fixture);
        assert!(!fixture.engine.pending_input());
        assert!(fixture.engine.preparry.blocks());
        assert_eq!(fixture.ball.decision, "preparry_submitted");
        assert_eq!(fixture.ball.action_sequence, Some(1));
        assert_eq!(fixture.engine.auto_parry.fired_generation, None);
        let calls = fixture.calls.lock().unwrap();
        assert_eq!(calls.single + calls.external2_single, 1);

    }

}

#[test]
fn preparry_completion_binds_the_expected_new_return_without_a_second_primary() {

    let mut fixture = fixture(true);
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    fixture.engine.complete_preparry(pending, receipt, true, true);
    fixture.ball.pass_generation = 2;
    fixture.engine.auto_parry.pass_generation = 2;
    fixture.ball.local_target = true;
    fixture.ball.target = Some("local".into());
    fixture.ball.from = Some("opponent".into());
    fixture.ball.pass_phase = "armed".into();
    fixture.ball.closing_speed = Some(500.0);
    fixture.ball.position = Some(vector(2.0));
    fixture.ball.relative_position = Some(vector(2.0));
    fixture.ball.input_ack_reason = "fresh_physical_sample".into();
    let rally = publish(&mut fixture);
    assert_eq!(fixture.ball.action_sequence, Some(1));
    assert_eq!(fixture.ball.input_ack_reason, "fresh_physical_sample");
    assert!(fixture.engine.preparry.blocks());
    assert_eq!(fixture.engine.action_ledger.reserve_primary(&rally, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::AlreadySubmitted));

}

#[test]
fn preparry_late_receipt_cannot_consume_a_replaced_scene() {

    for changed in 0..3 {

        let mut fixture = fixture(false);
        match changed {

            0 => fixture.engine.auto_parry.tracked_player_model = Some(12),
            1 => fixture.engine.auto_parry.tracked_ball = Some(0x20),
            _ => fixture.engine.input.revision = Some(10),

        }
        fixture.sender.send(Reply::Receipt).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        fixture.engine.complete_preparry(pending, receipt, true, true);
        publish(&mut fixture);
        assert!(!fixture.engine.preparry.blocks());
        assert_eq!(fixture.ball.action_sequence, None);
        assert_eq!(fixture.engine.state.last_action_source, None);
        assert_eq!(fixture.engine.action_ledger.reserve_preparry(&fixture.rally, fixture.encounter), Err(action_ledger::PermitDenied::AlreadySubmitted));

    }

}

#[test]
fn preparry_attempted_cancel_or_opaque_error_retains_unknown_speculation() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let mut fixture = fixture(true);
        fixture.sender.send(reply).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        assert!(receipt.attempted);
        fixture.engine.complete_preparry(pending, receipt, true, true);
        publish(&mut fixture);
        assert!(fixture.engine.preparry.blocks());
        assert_eq!(fixture.ball.action_sequence, None);
        assert_eq!(fixture.ball.decision, "preparry_submission_unknown");
        assert_eq!(fixture.engine.action_ledger.reserve_preparry(&fixture.rally, fixture.encounter), Err(action_ledger::PermitDenied::SubmissionUnknown));

    }

}

#[test]
fn clear_input_retires_unresolved_preparry_before_policy_revoke() {

    let mut fixture = fixture(false);
    fixture.engine.clear_input();
    assert!(!fixture.engine.pending_input());
    assert!(fixture.engine.preparry.blocks());
    assert_eq!(fixture.engine.action_ledger.reserve_preparry(&fixture.rally, fixture.encounter), Err(action_ledger::PermitDenied::SubmissionUnknown));
    fixture.sender.send(Reply::Cancelled).unwrap();

}

#[test]
fn proved_unattempted_preparry_cancel_does_not_consume_speculation() {

    let mut fixture = fixture(false);
    let pending = fixture.engine.pending_preparry.take().unwrap();
    let receipt = InputCompletion {
        result: Ok(InputDispatchReceipt::Cancelled),
        completed_at: Instant::now(),
        attempted: false,
        revoked: true,
    };
    fixture.engine.complete_preparry(pending, receipt, true, true);
    publish(&mut fixture);
    assert!(!fixture.engine.preparry.blocks());
    assert_eq!(fixture.engine.action_ledger.status().0, "cancelled_before_send");
    fixture.sender.send(Reply::Cancelled).unwrap();

}
