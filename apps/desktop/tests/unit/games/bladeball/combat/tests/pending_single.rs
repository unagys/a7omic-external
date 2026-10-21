use super::*;
use crate::services::input::InputWorker;
use crate::shared::math::Vec3;
use std::sync::mpsc::{self, Receiver, Sender};

enum Reply {
    Receipt,
    Cancelled,
    Error,
}

struct GatedInput {
    input: FakeInput,
    entered: Sender<()>,
    finish: Receiver<Reply>,
}

impl InputSink for GatedInput {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        panic!("single caller used the synchronous sink entry");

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
            Reply::Error => Err("opaque native submission error".into()),

        }

    }

    fn release(&mut self, parry_type: ParryType, key: u16) {

        self.input.release(parry_type, key);

    }
}

fn incoming() -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball-a".into()),
        target: Some("local".into()),
        local_player: Some("local".into()),
        from: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        pass_generation: 17,
        pass_phase: "armed".into(),
        target_state: "incoming".into(),
        position: Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(Vec3 { x: -100.0, y: 0.0, z: 0.0 }),
        reported_velocity_valid: true,
        observation_age_ms: Some(0.0),
        closing_speed: Some(100.0),
        ..Default::default()
    }

}

fn settings() -> AppSettings {

    let mut settings = AppSettings::default();
    settings.auto_parry.kill_pre_parry = true;
    settings

}

fn activity() -> CombatActivity {

    CombatActivity {
        auto_parry: true,
        triggerbot: true,
        ability_triggerbot: true,
        ..Default::default()
    }

}

fn start(owner: CombatOwner) -> (CombatEngine, BallTelemetryDto, Sender<Reply>, Arc<Mutex<FakeCalls>>) {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let (entered, waiting) = mpsc::channel();
    let (finish, receiver) = mpsc::channel();
    let input = InputWorker::spawn(GatedInput {
        input: FakeInput { calls: calls.clone() },
        entered,
        finish: receiver,
    });
    let auto_parry = AutoParryEngine {
        pass_generation: 17,
        tracked_player_model: Some(0x10000),
        ..Default::default()
    };
    let mut engine = CombatEngine::with_input(Box::new(input), auto_parry, now);
    engine.input.revision = Some(9);
    engine.triggerbot.fired = true;
    engine.ability_triggerbot.fired = true;
    let ball = engine.dispatch_owner(
        incoming(),
        owner,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings(),
        FeatureActivity::default(),
        None,
        now,
    );
    assert!(engine.pending_single.is_some());
    waiting.recv_timeout(Duration::from_secs(2)).expect("worker did not reach the synthetic barrier");
    assert_eq!(calls.lock().unwrap().single, 0);
    (engine, ball, finish, calls)

}

fn finish(engine: &mut CombatEngine, ball: &mut BallTelemetryDto) {

    let deadline = Instant::now() + Duration::from_secs(2);
    while engine.pending_single.is_some() {

        assert!(Instant::now() < deadline, "single completion was not delivered");
        engine.poll_pending_single(ball, &settings(), activity(), CombatGuards::default(), true, Instant::now());
        std::thread::yield_now();

    }

}

#[test]
fn three_single_owners_return_before_send_and_consume_one_completion() {

    for owner in [
        CombatOwner::Triggerbot,
        CombatOwner::AbilityTriggerbot,
        CombatOwner::KillPreParry,
    ] {

        let (mut engine, mut ball, sender, calls) = start(owner);
        let before = engine.observe_rally(&ball, Instant::now());
        if owner != CombatOwner::AbilityTriggerbot {
            assert_eq!(engine.action_ledger.reserve_primary(&before, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::AlreadyReserved));
        }
        engine.poll_pending_single(&mut ball, &settings(), activity(), CombatGuards::default(), true, Instant::now());
        assert!(engine.pending_single.is_some());
        assert_eq!(ball.action_sequence, None);
        assert_eq!(engine.auto_parry.fired_generation, None);
        assert_eq!(engine.state.last_action_source, None);
        // latch admission already set fired; selecting no new owner must not revoke it.
        let second = engine.dispatch_owner(
            ball.clone(),
            CombatOwner::None,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings(),
            FeatureActivity::default(),
            None,
            Instant::now(),
        );
        assert_eq!(second.decision, "single_input_pending");
        sender.send(Reply::Receipt).unwrap();
        finish(&mut engine, &mut ball);
        assert_eq!(calls.lock().unwrap().single, 1);
        assert_eq!(ball.action_sequence, Some(1));
        assert_eq!(engine.state.last_action_source, Some(owner));
        assert_eq!(engine.auto_parry.fired_generation, (owner != CombatOwner::AbilityTriggerbot).then_some(17));
        if owner == CombatOwner::KillPreParry {

            assert_eq!(ball.decision, "kill_pre_parry_fired");
            assert_eq!(engine.recent_parries.len(), 1);

        }
        let action = ball.action_sequence;
        engine.poll_pending_single(&mut ball, &settings(), activity(), CombatGuards::default(), true, Instant::now());
        assert_eq!(ball.action_sequence, action);
        assert_eq!(calls.lock().unwrap().single, 1);
        if owner != CombatOwner::AbilityTriggerbot {
            assert_eq!(engine.action_ledger.reserve_primary(&before, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::AlreadySubmitted));
        }

    }

}

#[test]
fn late_receipt_stays_on_original_reservation_without_committing_replaced_context() {

    for changed in 0..5 {

        let (mut engine, mut ball, sender, calls) = start(CombatOwner::Triggerbot);
        let original = engine.observe_rally(&ball, Instant::now());
        match changed {

            0 => {

                ball.pass_generation += 1;
                engine.auto_parry.pass_generation += 1;

            }
            1 => ball.ball_id = Some("ball-b".into()),
            2 => engine.auto_parry.tracked_player_model = Some(0x20000),
            3 => engine.input.revision = Some(10),
            _ => {

                ball.target = Some("opponent".into());
                ball.local_target = false;

            }

        }
        engine.poll_pending_single(&mut ball, &settings(), activity(), CombatGuards::default(), true, Instant::now());
        assert!(engine.pending_single.is_some());
        sender.send(Reply::Receipt).unwrap();
        finish(&mut engine, &mut ball);
        assert_eq!(calls.lock().unwrap().single, 1);
        assert_eq!(engine.state.last_action_source, None);
        assert_eq!(engine.auto_parry.fired_generation, None);
        assert_eq!(ball.action_sequence, None);
        assert_eq!(ball.decision, "retired_input_completion");
        assert_eq!(engine.action_ledger.reserve_primary(&original, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::AlreadySubmitted));

    }

}

#[test]
fn attempted_cancel_and_opaque_error_keep_unknown_reservation_without_retry() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let (mut engine, mut ball, sender, calls) = start(CombatOwner::Triggerbot);
        let original = engine.observe_rally(&ball, Instant::now());
        sender.send(reply).unwrap();
        finish(&mut engine, &mut ball);
        assert_eq!(calls.lock().unwrap().single, 0);
        assert_eq!(ball.decision, "input_submission_unknown");
        assert!(engine.triggerbot.fired);
        assert_eq!(engine.action_ledger.reserve_primary(&original, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::SubmissionUnknown));

    }

}

#[test]
fn clear_input_retires_admitted_reservation_before_policy_revoke() {

    let (mut engine, ball, sender, _) = start(CombatOwner::Triggerbot);
    let original = engine.observe_rally(&ball, Instant::now());
    engine.clear_input();
    assert!(engine.pending_single.is_none());
    assert_eq!(engine.action_ledger.reserve_primary(&original, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::SubmissionUnknown));
    sender.send(Reply::Cancelled).unwrap();

}

#[test]
fn config_change_retires_admitted_reservation_without_erasing_old_threat() {

    let (mut engine, ball, sender, _) = start(CombatOwner::KillPreParry);
    let original = engine.observe_rally(&ball, Instant::now());
    let mut next = settings();
    engine.config = Some(CombatConfig::from_settings(&next));
    next.auto_parry.game_parry_key += 1;
    assert!(engine.sync_test_config(&next, Instant::now()));
    assert!(engine.pending_single.is_none());
    assert_eq!(engine.action_ledger.reserve_primary(&original, CombatOwner::AutoParry), Err(action_ledger::PermitDenied::SubmissionUnknown));
    sender.send(Reply::Cancelled).unwrap();

}

#[test]
fn feature_deactivation_cancels_pending_without_dropping_actual_receipt() {

    let (mut engine, mut ball, sender, calls) = start(CombatOwner::AbilityTriggerbot);
    engine.poll_pending_single(
        &mut ball,
        &settings(),
        CombatActivity::default(),
        CombatGuards::default(),
        true,
        Instant::now(),
    );
    sender.send(Reply::Receipt).unwrap();
    finish(&mut engine, &mut ball);
    assert_eq!(calls.lock().unwrap().single, 1);
    assert_eq!(engine.state.last_action_source, None);
    assert_eq!(ball.action_sequence, None);
    assert_eq!(ball.decision, "retired_input_completion");

}

fn start_phantom() -> (CombatEngine, BallTelemetryDto, Sender<Reply>, Arc<Mutex<FakeCalls>>) {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let (entered, waiting) = mpsc::channel();
    let (finish, receiver) = mpsc::channel();
    let input = InputWorker::spawn(GatedInput {
        input: FakeInput { calls: calls.clone() },
        entered,
        finish: receiver,
    });
    let auto_parry = AutoParryEngine {
        pass_generation: 17,
        intent_ready: true,
        tracked_player_model: Some(0x10000),
        ..Default::default()
    };
    let mut engine = CombatEngine::with_input(Box::new(input), auto_parry, now);
    engine.input.revision = Some(9);
    let mut ball = incoming();
    ball.local_target = false;
    ball.snapshot_consistent = false;
    ball.phantom_active = true;
    ball.target = Some("opponent".into());
    assert_eq!(engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &ball, true), Some(AntiPhantomMode::UseAbility));
    engine.start_single(
        &mut ball,
        CombatOwner::AutoParry,
        ParryType::Keyboard,
        anti_phantom_ability_key,
        true,
        None,
        Duration::ZERO,
        now,
    );
    waiting
        .recv_timeout(Duration::from_secs(2))
        .expect("worker did not reach the synthetic phantom barrier");
    assert_eq!(ball.decision, "phantom_q_input_pending");
    assert_eq!(calls.lock().unwrap().external2_single, 0);
    assert_eq!(engine.auto_parry.suppressed_generation, None);
    (engine, ball, finish, calls)

}

fn phantom_settings() -> AppSettings {

    let mut settings = settings();
    settings.auto_parry.anti_phantom_mode = AntiPhantomMode::UseAbility;
    settings

}

fn phantom_guards() -> CombatGuards {

    let mut guards = CombatGuards::default();
    guards.auto_parry.anti_phantom = true;
    guards

}

fn finish_phantom(engine: &mut CombatEngine, ball: &mut BallTelemetryDto) {

    let deadline = Instant::now() + Duration::from_secs(2);
    while engine.pending_single.is_some() {

        assert!(Instant::now() < deadline, "phantom completion was not delivered");
        engine.poll_pending_single(
            ball,
            &phantom_settings(),
            CombatActivity::default(),
            phantom_guards(),
            true,
            Instant::now(),
        );
        std::thread::yield_now();

    }

}

#[test]
fn phantom_q_returns_before_send_and_suppresses_only_the_original_intent() {

    let (mut engine, mut ball, sender, calls) = start_phantom();
    engine.poll_pending_single(
        &mut ball,
        &phantom_settings(),
        CombatActivity::default(),
        phantom_guards(),
        true,
        Instant::now(),
    );
    assert!(engine.pending_input());
    assert_eq!(engine.anti_phantom_pending_generation, Some(17));
    assert_eq!(engine.auto_parry.fired_generation, None);
    sender.send(Reply::Receipt).unwrap();
    finish_phantom(&mut engine, &mut ball);
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(ball.action_sequence, Some(1));
    assert_eq!(ball.decision, "phantom_q_sent");
    assert_eq!(engine.auto_parry.suppressed_generation, Some(17));
    assert_eq!(engine.auto_parry.fired_generation, Some(17));
    assert_eq!(engine.auto_parry.last_action_sequence, None);
    assert_eq!(engine.auto_parry.last_action_at, None);
    assert!(engine.auto_parry.parry_baseline.is_none());
    assert_eq!(engine.anti_phantom_pending_generation, None);
    assert_eq!(engine.state.last_action_source, Some(CombatOwner::AutoParry));
    assert!(engine.recent_parries.is_empty());

}

#[test]
fn phantom_q_late_receipt_cannot_suppress_a_replaced_context() {

    for changed in 0..5 {

        let (mut engine, mut ball, sender, calls) = start_phantom();
        match changed {

            0 => {

                ball.pass_generation += 1;
                engine.auto_parry.pass_generation += 1;

            }
            1 => engine.auto_parry.tracked_player_model = Some(0x20000),
            2 => engine.input.revision = Some(10),
            3 => ball.ball_id = Some("ball-b".into()),
            _ => {

                ball.local_alive = false;
                ball.snapshot_consistent = true;
                engine.observe_rally(&ball, Instant::now());
                ball.local_alive = true;
                ball.snapshot_consistent = false;

            }

        }
        sender.send(Reply::Receipt).unwrap();
        finish_phantom(&mut engine, &mut ball);
        assert_eq!(calls.lock().unwrap().external2_single, 1);
        assert_eq!(engine.auto_parry.suppressed_generation, None);
        assert_eq!(engine.auto_parry.fired_generation, None);
        assert_eq!(ball.action_sequence, None);
        assert_eq!(engine.state.last_action_source, None);
        assert_eq!(ball.decision, "retired_input_completion");

    }

}

#[test]
fn phantom_q_attempted_unknown_outcome_keeps_the_episode_latched() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let (mut engine, mut ball, sender, calls) = start_phantom();
        sender.send(reply).unwrap();
        finish_phantom(&mut engine, &mut ball);
        assert_eq!(calls.lock().unwrap().external2_single, 0);
        assert_eq!(engine.auto_parry.suppressed_generation, None);
        assert_eq!(engine.auto_parry.fired_generation, None);
        assert_eq!(ball.decision, "input_submission_unknown");
        assert!(engine.anti_phantom_latched);
        assert_eq!(engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &ball, true), None);
        ball.phantom_active = false;
        assert_eq!(engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &ball, true), None);
        assert!(!engine.anti_phantom_latched);

    }

}

#[test]
fn phantom_q_disable_then_reenable_keeps_ticket_cancellation_sticky() {

    let (mut engine, mut ball, sender, calls) = start_phantom();
    engine.poll_pending_single(
        &mut ball,
        &phantom_settings(),
        CombatActivity::default(),
        CombatGuards::default(),
        true,
        Instant::now(),
    );
    assert_eq!(ball.decision, "input_cancellation_pending");
    sender.send(Reply::Receipt).unwrap();
    finish_phantom(&mut engine, &mut ball);
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(ball.decision, "retired_input_completion");
    assert_eq!(ball.action_sequence, None);
    assert_eq!(engine.auto_parry.suppressed_generation, None);
    assert_eq!(engine.auto_parry.fired_generation, None);

}
