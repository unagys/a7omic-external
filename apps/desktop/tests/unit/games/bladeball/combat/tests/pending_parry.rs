use super::*;
use crate::games::bladeball::auto_parry::{InputAckState, ParrySample, PassPhase};
use crate::games::bladeball::combat::tests::{FakeCalls, FakeInput};
use crate::services::input::InputWorker;
use crate::shared::math::Vec3;
use std::sync::{Arc, Mutex, mpsc};

enum Reply {
    Receipt,
    Held(Instant),
    Cancelled,
    Error,
}

struct GatedInput {
    input: FakeInput,
    entered: mpsc::Sender<()>,
    finish: mpsc::Receiver<Reply>,
    requests: Arc<Mutex<Vec<InputRequest>>>,
    held_until: Option<Instant>,
}

impl InputSink for GatedInput {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        panic!("primary caller entered the synchronous sink path");

    }

    fn send_guarded(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        self.requests.lock().unwrap().push(request);
        self.entered.send(()).unwrap();
        match self.finish.recv().unwrap() {

            Reply::Receipt => self.input.send_input(request),
            Reply::Held(at) => {

                let InputRequest::Parry {
                    mode: InputMode::External2, press: InputPress::Hold(hold), ..
                } = request
                else {
                    panic!("held receipt fixture requires an external held parry");
                };
                let sent = u32::from(self.held_until.is_none_or(|until| at >= until));
                if sent > 0 {
                    self.held_until = Some(at + hold);
                }
                let mut calls = self.input.calls.lock().unwrap();
                calls.external2_single += 1;
                Ok(InputDispatchReceipt::Parry(InputReceipt {
                    sequence: u64::from(calls.external2_single),
                    requested: 1,
                    sent,
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: Some(at),
                    dispatch_ms: 0.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: sent == 0,
                }))

            }
            Reply::Cancelled => Ok(InputDispatchReceipt::Cancelled),
            Reply::Error => Err("opaque parry submission error".into()),

        }

    }

    fn release(&mut self, parry_type: ParryType, key: u16) {

        self.input.release(parry_type, key);

    }
}

struct Fixture {
    engine: CombatEngine,
    ball: BallTelemetryDto,
    original: RallySnapshot,
    sender: mpsc::Sender<Reply>,
    calls: Arc<Mutex<FakeCalls>>,
    requests: Arc<Mutex<Vec<InputRequest>>>,
    waiting: mpsc::Receiver<()>,
}

fn fixture(external2: bool, rescue: bool) -> Fixture {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let (entered, waiting) = mpsc::channel();
    let (sender, finish) = mpsc::channel();
    let input = InputWorker::spawn(GatedInput {
        input: FakeInput { calls: calls.clone() },
        entered,
        finish,
        requests: requests.clone(),
        held_until: None,
    });
    let mut auto_parry = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Armed,
        tracked_ball: Some(0x1000),
        tracked_player_model: Some(0x3000),
        parry_sample: Some(ParrySample {
            model: 0x3000,
            started: now,
            observed: now,
            parrying: Some(false),
        }),
        block_cooldown_known: rescue,
        block_cooldown_active: rescue,
        cooldown_rescue_allowed: rescue,
        cooldown_rescue_key: rescue.then_some(0x37),
        ..Default::default()
    };
    auto_parry.cooldown.block_progress_at = rescue.then_some(now);
    let mut engine = CombatEngine::with_input(Box::new(input), auto_parry, now);
    engine.input.revision = Some(9);
    let ball = BallTelemetryDto {
        pass_generation: 7,
        pass_phase: "armed".into(),
        ball_id: Some("0000000000001000".into()),
        target: Some("local".into()),
        local_player: Some("local".into()),
        from: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        target_state: "incoming".into(),
        position: Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
        distance: Some(20.0),
        observed_ball_velocity: Some(Vec3 { x: -100.0, y: 0.0, z: 0.0 }),
        reported_velocity_valid: true,
        closing_speed: Some(100.0),
        observation_age_ms: Some(0.0),
        ..Default::default()
    };
    let original = engine.observe_rally(&ball, now);
    let ready = engine.auto_parry.queue_intent(ball);
    let settings = AppSettings {
        combat_logic_mode: if external2 {
            CombatLogicMode::External2
        } else {
            CombatLogicMode::Modern
        },
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: external2,
        cooldown_protection: rescue,
        ..Default::default()
    };
    let ball = engine.dispatch_owner(
        ready,
        CombatOwner::AutoParry,
        None,
        false,
        external2,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(ball.decision, "auto_parry_input_pending");
    assert!(engine.pending_input());
    assert_eq!(engine.auto_parry.fired_generation, None);
    {

        let calls = calls.lock().unwrap();
        assert_eq!(calls.single + calls.external2_single, 0);

    }
    waiting
        .recv_timeout(Duration::from_secs(2))
        .expect("worker did not reach the synthetic parry barrier");
    Fixture { engine, ball, original, sender, calls, requests, waiting }

}

fn completion(fixture: &mut Fixture) -> (PendingParry, InputCompletion) {

    let mut pending = fixture.engine.pending_parry.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {

        assert!(Instant::now() < deadline, "parry worker did not reply");
        if let Some(completion) = pending.ticket.as_mut().unwrap().poll() {
            return (pending, completion);
        }
        std::thread::yield_now();

    }

}

fn publish(fixture: &mut Fixture) {

    fixture.engine.observe_rally(&fixture.ball, Instant::now());
    fixture.engine.observe_pending_parry(
        &mut fixture.ball,
        &AppSettings::default(),
        CombatActivity { auto_parry: true, ..Default::default() },
        CombatGuards::default(),
        true,
    );

}

#[test]
fn a_second_close_ball_gets_its_own_ticket_after_the_first_receipt() {

    let mut fixture = fixture(true, false);
    fixture.ball.active_ball_count = 2;
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    let now = receipt.completed_at + Duration::from_millis(1);
    fixture.engine.complete_parry(pending, receipt, true, now);
    publish(&mut fixture);
    assert!(!fixture.engine.pending_input());
    fixture.engine.auto_parry.observe_parry_input(ParrySample {
        model: 0x3000,
        started: now,
        observed: now,
        parrying: Some(true),
    });
    fixture.engine.auto_parry.sync_ball(0x2000, now);
    let mut second = fixture.ball.clone();
    second.ball_id = Some("0000000000002000".into());
    second.pass_generation = fixture.engine.auto_parry.pass_generation;
    second.would_fire = true;
    second.return_confirmed = false;
    second.predictive_return = false;
    second.input_receipt = None;
    second.action_sequence = None;
    fixture.engine.auto_parry.queue_intent(second.clone());
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let activity = FeatureActivity { auto_parry: true, external2_mode: true, ..Default::default() };
    fixture.ball = fixture.engine.dispatch_owner(
        second,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(fixture.ball.decision, "auto_parry_input_pending");
    assert!(fixture.engine.pending_input());
    fixture
        .waiting
        .recv_timeout(Duration::from_secs(2))
        .expect("the second ball never reached the input worker");
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    fixture.engine.complete_parry(pending, receipt, true, now);
    publish(&mut fixture);
    assert!(!fixture.engine.pending_input());
    assert_eq!(fixture.ball.input_receipt.unwrap().sequence, 2);
    assert_eq!(fixture.requests.lock().unwrap().len(), 2);
    assert_eq!(fixture.calls.lock().unwrap().external2_single, 2);

}

#[test]
fn deadline_retry_survives_the_async_ticket_and_spends_its_attempt_once() {

    let mut fixture = fixture(true, false);
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    let now = receipt.completed_at + Duration::from_millis(33);
    fixture.engine.complete_parry(pending, receipt, true, now);
    publish(&mut fixture);
    assert!(!fixture.engine.pending_input());

    fixture.engine.auto_parry.parry_sample = Some(ParrySample {
        model: 0x3000,
        started: now,
        observed: now,
        parrying: Some(true),
    });
    fixture.ball.deadline_forced = true;
    fixture.ball.deadline_retry = true;
    fixture.ball.hard_deadline_ms = Some(106.0);
    fixture.ball.deadline_remaining_ms = Some(-25.0);
    fixture.ball.block_input_active = Some(true);
    let ready = fixture.engine.auto_parry.queue_intent(fixture.ball.clone());
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let settings = AppSettings::default();
    fixture.ball = fixture.engine.dispatch_owner(
        ready,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now,
    );
    assert_eq!(fixture.ball.decision, "auto_parry_input_pending");
    fixture
        .waiting
        .recv_timeout(Duration::from_secs(2))
        .expect("deadline retry never reached the worker");
    let seed = fixture.engine.pending_parry.as_ref().unwrap().telemetry.as_ref().unwrap();
    assert!(seed.deadline_forced && seed.deadline_retry);
    assert_eq!(seed.hard_deadline_ms, Some(106.0));

    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    fixture.engine.complete_parry(pending, receipt, true, now);
    assert_eq!(fixture.engine.auto_parry.deadline_generation, Some(7));
    assert_eq!(fixture.engine.auto_parry.unaccepted_retries, 1);
    assert_eq!(fixture.engine.auto_parry.input_ack_state, InputAckState::PendingRetry);
    publish(&mut fixture);
    assert!(!fixture.engine.pending_input());
    let ready = fixture.engine.auto_parry.queue_intent(fixture.ball.clone());
    fixture.engine.dispatch_owner(
        ready,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        now + Duration::from_millis(100),
    );
    assert!(!fixture.engine.pending_input());
    assert_eq!(fixture.requests.lock().unwrap().len(), 2);
    assert_eq!(fixture.calls.lock().unwrap().external2_single, 2);

}

#[test]
fn primary_and_rescue_admit_one_ticket_and_keep_original_request_and_reservation() {

    for (external2, rescue) in [(false, false), (true, false), (true, true)] {

        let mut fixture = fixture(external2, rescue);
        let request = fixture.engine.pending_parry.as_ref().unwrap().dispatch.as_ref().unwrap().request;
        assert_eq!(fixture.requests.lock().unwrap().as_slice(), &[request]);
        assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::AlreadyReserved));
        let untouched = fixture.engine.dispatch_owner(
            fixture.ball.clone(),
            CombatOwner::Triggerbot,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &AppSettings::default(),
            FeatureActivity::default(),
            None,
            Instant::now(),
        );
        assert_eq!(untouched.action_sequence, None);
        fixture.sender.send(Reply::Receipt).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        let at = receipt.completed_at;
        fixture.engine.complete_parry(pending, receipt, true, Instant::now());
        assert_eq!(fixture.engine.auto_parry.last_action_at, Some(at));
        assert_eq!(fixture.engine.auto_parry.fired_generation, Some(7));
        assert_eq!(fixture.engine.auto_parry.parry_baseline.unwrap().parrying, Some(false));
        assert_eq!(fixture.engine.auto_parry.input_ack_state, if rescue { InputAckState::PendingRescue } else { InputAckState::PendingPrimary });
        assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::AlreadySubmitted));
        publish(&mut fixture);
        assert!(!fixture.engine.pending_input());
        assert_eq!(fixture.ball.input_receipt.unwrap().sequence, 1);
        assert_eq!(fixture.ball.input_key, Some(if rescue { 0x37 } else { AppSettings::default().auto_parry.game_parry_key }));
        assert_eq!(fixture.ball.position, Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 }));
        assert_eq!(fixture.requests.lock().unwrap().len(), 1);
        {

            let calls = fixture.calls.lock().unwrap();
            assert_eq!(calls.single + calls.external2_single, 1);

        }

    }

}

#[test]
fn completion_is_applied_before_the_next_character_sample() {

    let mut fixture = fixture(true, false);
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    let after = receipt.completed_at + Duration::from_millis(1);
    fixture.engine.complete_parry(pending, receipt, true, after);
    fixture.engine.auto_parry.observe_parry_input(ParrySample {
        model: 0x3000,
        started: after,
        observed: after,
        parrying: Some(true),
    });
    fixture.ball.input_ack_reason = fixture.engine.auto_parry.input_ack_reason.into();
    publish(&mut fixture);
    assert_eq!(fixture.engine.auto_parry.parry_accepted_sequence, Some(1));
    assert_eq!(fixture.ball.input_ack_reason, "local_parry_activated");
    assert_eq!(fixture.engine.auto_parry.parry_baseline.unwrap().parrying, Some(false));

}

#[test]
fn late_receipt_finishes_old_reservation_without_committing_replaced_context() {

    for changed_model in [false, true] {

        let mut fixture = fixture(true, false);
        if changed_model {
            fixture.engine.auto_parry.tracked_player_model = Some(0x4000);
        } else {

            fixture.engine.auto_parry.pass_generation += 1;
            fixture.ball.pass_generation += 1;

        }
        fixture.sender.send(Reply::Receipt).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        fixture.engine.complete_parry(pending, receipt, true, Instant::now());
        publish(&mut fixture);
        assert_eq!(fixture.engine.auto_parry.fired_generation, None);
        assert_eq!(fixture.engine.auto_parry.last_action_sequence, None);
        assert!(fixture.engine.auto_parry.parry_baseline.is_none());
        assert_eq!(fixture.ball.action_sequence, None);
        assert_eq!(fixture.engine.state.last_action_source, None);
        assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::AlreadySubmitted));

    }

}

#[test]
fn attempted_cancel_and_opaque_error_keep_unknown_admission_without_physical_commit() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let mut fixture = fixture(true, false);
        fixture.sender.send(reply).unwrap();
        let (pending, receipt) = completion(&mut fixture);
        assert!(receipt.attempted);
        fixture.engine.complete_parry(pending, receipt, true, Instant::now());
        publish(&mut fixture);
        assert_eq!(fixture.ball.decision, "input_submission_unknown");
        assert_eq!(fixture.engine.auto_parry.fired_generation, None);
        assert_eq!(fixture.engine.auto_parry.last_action_sequence, None);
        assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::SubmissionUnknown));

    }

}

#[test]
fn clear_input_retires_primary_admission_before_policy_revocation() {

    let mut fixture = fixture(true, true);
    fixture.engine.clear_input();
    assert!(!fixture.engine.pending_input());
    assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::SubmissionUnknown));
    fixture.sender.send(Reply::Cancelled).unwrap();

}

#[test]
fn a_receipt_after_live_identity_rejection_is_retained_only_in_old_ledger() {

    let mut fixture = fixture(false, false);
    fixture.sender.send(Reply::Receipt).unwrap();
    let (pending, receipt) = completion(&mut fixture);
    fixture.engine.complete_parry(pending, receipt, false, Instant::now());
    publish(&mut fixture);
    assert_eq!(fixture.ball.decision, "retired_input_completion");
    assert_eq!(fixture.engine.auto_parry.fired_generation, None);
    assert_eq!(fixture.ball.action_sequence, None);
    assert_eq!(fixture.engine.state.last_action_source, None);
    assert_eq!(fixture.engine.action_ledger.reserve_primary(&fixture.original, CombatOwner::Triggerbot), Err(action_ledger::PermitDenied::AlreadySubmitted));

}

#[test]
fn held_second_ball_keeps_its_primary_and_deadline_attempt_after_a_busy_receipt() {

    let mut fixture = fixture(true, false);
    fixture.ball.active_ball_count = 2;
    let first_at = Instant::now();
    let InputRequest::Parry { press: InputPress::Hold(hold), .. } = fixture.requests.lock().unwrap()[0] else {
        panic!("the first primary must own a timed hold");
    };
    let finish = |fixture: &mut Fixture, at| {

        fixture.sender.send(Reply::Held(at)).unwrap();
        let (pending, mut receipt) = completion(fixture);
        assert!(receipt.attempted && !receipt.revoked);
        receipt.completed_at = at;
        fixture.engine.complete_parry(pending, receipt, true, at);
        fixture.engine.observe_rally(&fixture.ball, at);
        fixture.engine.observe_pending_parry(
            &mut fixture.ball,
            &AppSettings::default(),
            CombatActivity { auto_parry: true, ..Default::default() },
            CombatGuards::default(),
            true,
        );
        assert!(!fixture.engine.pending_input());

    };
    finish(&mut fixture, first_at);
    assert_eq!((fixture.ball.input_receipt.unwrap().sent, fixture.ball.input_receipt.unwrap().requested), (1, 1));
    fixture.engine.auto_parry.observe_parry_input(ParrySample {
        model: 0x3000,
        started: first_at,
        observed: first_at,
        parrying: Some(true),
    });
    fixture.engine.auto_parry.sync_ball(0x2000, first_at);
    let second_generation = fixture.engine.auto_parry.pass_generation;
    fixture.ball.ball_id = Some("0000000000002000".into());
    fixture.ball.pass_generation = second_generation;
    fixture.ball.would_fire = true;
    fixture.ball.block_input_active = Some(true);
    fixture.ball.deadline_forced = true;
    fixture.ball.deadline_retry = false;
    fixture.ball.hard_deadline_ms = Some(100.0);
    fixture.ball.deadline_remaining_ms = Some(-20.0);
    fixture.ball.input_receipt = None;
    fixture.ball.action_sequence = None;
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    for (at, retry, expected_sent) in [
        (first_at + Duration::from_millis(1), false, 0),
        (first_at + Duration::from_millis(4), false, 0),
        (first_at + Duration::from_millis(8), false, 0),
        (first_at + Duration::from_millis(16), false, 0),
        (first_at + hold - Duration::from_millis(1), false, 0),
        (first_at + hold + Duration::from_millis(1), false, 1),
        (first_at + hold * 2 + Duration::from_millis(2), true, 1),
    ] {

        fixture.ball.deadline_retry = retry;
        let ready = fixture.engine.auto_parry.queue_intent(fixture.ball.clone());
        fixture.ball = fixture.engine.dispatch_owner(
            ready,
            CombatOwner::AutoParry,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            activity,
            None,
            at,
        );
        assert_eq!(fixture.ball.decision, "auto_parry_input_pending");
        fixture.waiting.recv_timeout(Duration::from_secs(2)).expect("second ball did not reach the worker");
        finish(&mut fixture, at);
        assert_eq!(fixture.engine.auto_parry.tracked_ball, Some(0x2000));
        assert_eq!(fixture.engine.auto_parry.unaccepted_retries, u8::from(retry));
        assert_eq!(fixture.engine.auto_parry.deadline_generation, retry.then_some(second_generation));
        assert!(!fixture.engine.input.blocked());
        if expected_sent == 0 {

            assert_eq!(fixture.ball.decision, "input_busy");
            assert_eq!(fixture.engine.auto_parry.fired_generation, None);
            assert_eq!(fixture.engine.auto_parry.last_dispatch_at, Some(first_at));
            assert_eq!(fixture.engine.auto_parry.last_primary_ball, Some(0x1000));
            assert_eq!(fixture.engine.action_ledger.status().1, "input_busy");

        } else {

            let receipt = fixture.ball.input_receipt.unwrap();
            assert_eq!((receipt.sent, receipt.requested, receipt.partial), (1, 1, false));
            assert_eq!(fixture.engine.auto_parry.fired_generation, Some(second_generation));
            assert_eq!(fixture.engine.auto_parry.last_dispatch_at, Some(at));
            assert_eq!(fixture.engine.auto_parry.last_primary_ball, Some(0x2000));
            assert_eq!(fixture.engine.action_ledger.status().1, "input_submitted");

        }

    }
    let ready = fixture.engine.auto_parry.queue_intent(fixture.ball.clone());
    fixture.engine.dispatch_owner(
        ready,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        activity,
        None,
        first_at + hold * 3,
    );
    assert!(!fixture.engine.pending_input());
    assert_eq!(fixture.engine.auto_parry.unaccepted_retries, 1);
    fixture.engine.auto_parry.sync_ball(0x1000, first_at + hold * 3);
    assert_eq!(fixture.engine.auto_parry.fired_generation, Some(7));
    assert_eq!(fixture.engine.auto_parry.last_input_receipt.unwrap().sequence, 1);
    assert_eq!(fixture.engine.auto_parry.unaccepted_retries, 0);
    assert_eq!(fixture.requests.lock().unwrap().len(), 8);
    assert_eq!(fixture.calls.lock().unwrap().external2_single, 8);

}
