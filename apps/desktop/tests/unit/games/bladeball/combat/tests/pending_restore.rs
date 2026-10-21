use super::*;
use crate::services::input::InputWorker;
use std::sync::{
    Arc,
    mpsc::{self, Receiver, Sender},
};

enum Reply {
    Moved,
    Cancelled,
    Error,
}

struct GatedCamera {
    entered: Sender<(i32, i32)>,
    finish: Receiver<Reply>,
}

impl InputSink for GatedCamera {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        panic!("restore used the synchronous sink entry");

    }

    fn send_guarded(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        let InputRequest::MoveMouse { x, y } = request else {
            panic!("unexpected input");
        };
        self.entered.send((x, y)).unwrap();
        match self.finish.recv().unwrap() {

            Reply::Moved => Ok(InputDispatchReceipt::MouseMoved),
            Reply::Cancelled => Ok(InputDispatchReceipt::Cancelled),
            Reply::Error => Err("opaque restore send error".into()),

        }

    }
}

fn engine(x: i32) -> (CombatEngine, BallTelemetryDto, Sender<Reply>, Receiver<(i32, i32)>, Instant) {

    let now = Instant::now();
    let (entered, waiting) = mpsc::channel();
    let (finish, reply) = mpsc::channel();
    let input = InputWorker::spawn(GatedCamera { entered, finish: reply });
    let mut engine = CombatEngine::new(InputDispatcher::with_sink(Box::new(input), now), AutoParryEngine::default());
    engine.auto_parry.pass_generation = 7;
    engine.auto_parry.tracked_player_model = Some(3);
    engine.auto_parry.tracked_ball = Some(0x1000);
    engine.state.rally_session_epoch = 1;
    engine.state.rally_ball_lifecycle = 2;
    engine.state.rally_character_epoch = 3;
    engine.auto_parry.retry_restore(x, 0, now);
    let ball = BallTelemetryDto {
        pass_generation: 7,
        local_alive: true,
        phantom_active: true,
        ..Default::default()
    };
    (engine, ball, finish, waiting, now)

}

fn start(x: i32) -> (CombatEngine, BallTelemetryDto, Sender<Reply>, (i32, i32), Instant) {

    let (mut engine, mut ball, finish, waiting, now) = engine(x);
    engine.restore_camera(&mut ball, now + Duration::from_millis(20));
    let movement = waiting.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(engine.pending_input());
    assert!(engine.pending_camera.as_ref().unwrap().context.restore);
    assert_eq!(engine.auto_parry.pending_restore.unwrap().restored_x, 0);
    (engine, ball, finish, movement, now)

}

fn completion(engine: &mut CombatEngine, finish: &Sender<Reply>, reply: Reply) -> (PendingCamera, InputCompletion) {

    finish.send(reply).unwrap();
    let mut pending = engine.pending_camera.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {

        if let Some(completion) = pending.ticket.as_mut().unwrap().poll() {
            return (pending, completion);
        }
        assert!(Instant::now() < deadline, "restore reply did not arrive");
        std::thread::yield_now();

    }

}

#[test]
fn restore_admits_once_and_final_movement_remains_unconfirmed_until_reply() {

    let (mut engine, mut ball, finish, movement, now) = start(-12);
    assert_eq!(movement, (-12, 0));
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restore_pending"));
    let before = engine.auto_parry.pending_restore;
    engine.restore_camera(&mut ball, now + Duration::from_millis(40));
    assert!(engine.auto_parry.pending_restore == before);
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
    engine.observe_pending_camera(&mut ball);
    assert!(!engine.pending_input());
    assert!(engine.auto_parry.pending_restore.is_none());
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restored"));

}

#[test]
fn restore_crosses_expected_pass_generation_without_overwriting_fresh_curve_or_ack() {

    let (mut engine, mut ball, finish, movement, _) = start(-100);
    engine.auto_parry.pass_generation = 8;
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    let completed_at = receipt.completed_at;
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
    ball.input_ack_state = "fresh_ack".into();
    ball.auto_curve_result = Some("fresh_curve".into());
    ball.auto_curve_delta = Some([20, 3]);
    engine.observe_pending_camera(&mut ball);
    let restore = engine.auto_parry.pending_restore.unwrap();
    assert_eq!(restore.restored_x, movement.0);
    assert_eq!(restore.last_step_at, Some(completed_at));
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restored"));
    assert_eq!(ball.auto_curve_result.as_deref(), Some("fresh_curve"));
    assert_eq!(ball.auto_curve_delta, Some([20, 3]));
    assert_eq!(ball.input_ack_state, "fresh_ack");

}

#[test]
fn known_unattempted_cancellation_retries_without_rolling_back_unsent_progress() {

    let (mut engine, mut ball, finish, _, now) = start(-100);
    let (pending, mut receipt) = completion(&mut engine, &finish, Reply::Cancelled);
    receipt.attempted = false;
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
    engine.observe_pending_camera(&mut ball);
    let restore = engine.auto_parry.pending_restore.unwrap();
    assert_eq!(restore.restored_x, 0);
    assert_eq!(restore.last_step_at, None);
    assert!(engine.camera_unknown.is_none());
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restore_cancelled"));
    let step = engine.auto_parry.prepare_restore_step(now + Duration::from_millis(40)).unwrap();
    assert!(step.movement().0 < 0 && step.movement().0 >= -16);
    assert_eq!(engine.auto_parry.pending_restore.unwrap().restored_x, 0);

}

#[test]
fn attempted_cancel_or_error_withholds_restore_across_generation_and_policy_clear() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let (mut engine, mut ball, finish, _, now) = start(-100);
        let (pending, receipt) = completion(&mut engine, &finish, reply);
        assert!(receipt.attempted);
        engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
        engine.observe_pending_camera(&mut ball);
        assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restore_submission_unknown"));
        assert!(engine.auto_parry.pending_restore.is_none());
        engine.auto_parry.pass_generation = 8;
        engine.clear_input();
        engine.restore_camera(&mut ball, now + Duration::from_millis(40));
        assert!(!engine.pending_input());
        assert!(engine.camera_unknown.as_ref().is_some_and(|context| context.restore && context.same_scene(&engine)));
        assert!(engine.auto_parry.fired_generation.is_none());
        assert!(engine.auto_parry.last_action_sequence.is_none());

    }

}

#[test]
fn late_restore_cannot_roll_back_or_replay_a_replacement_tracker() {

    let (mut engine, mut ball, finish, _, now) = start(-100);
    let restore = engine.auto_parry.pending_restore.as_mut().unwrap();
    restore.x = -30;
    restore.at += Duration::from_millis(1);
    let replacement = engine.auto_parry.pending_restore;
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
    engine.observe_pending_camera(&mut ball);
    assert!(engine.auto_parry.pending_restore == replacement);
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("camera_restore_retired"));
    engine.restore_camera(&mut ball, now + Duration::from_millis(40));
    assert!(!engine.pending_input());
    assert!(engine.auto_parry.pending_restore == replacement);

}

#[test]
fn replaced_character_retires_the_original_tracker_without_publishing_its_reply() {

    let (mut engine, mut ball, finish, _, _) = start(-100);
    engine.state.rally_character_epoch += 1;
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, false));
    ball.auto_curve_restore_result = Some("new_scene".into());
    engine.observe_pending_camera(&mut ball);
    assert_eq!(ball.auto_curve_restore_result.as_deref(), Some("new_scene"));
    assert!(engine.auto_parry.pending_restore.is_none());
    assert!(!engine.pending_input());

}

#[test]
fn q_drains_one_eligible_restore_step_and_does_not_wait_for_the_whole_motion() {

    let (mut engine, mut ball, finish, waiting, now) = engine(-100);
    assert!(!engine.prepare_phantom_camera(&mut ball, true, AntiPhantomMode::UseAbility, now + Duration::from_millis(20)));
    let movement = waiting.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(!engine.anti_phantom_latched);
    assert!(engine.phantom_camera.is_some());
    assert!(!engine.prepare_phantom_camera(&mut ball, true, AntiPhantomMode::UseAbility, now + Duration::from_millis(30)));
    assert!(!engine.pending_camera.as_ref().unwrap().revoked);
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_camera(pending, receipt, true));
    engine.observe_pending_camera(&mut ball);
    let after_step = engine.auto_parry.pending_restore;
    assert!(after_step.is_some());
    assert_eq!(after_step.unwrap().restored_x, movement.0);
    assert!(engine.prepare_phantom_camera(&mut ball, true, AntiPhantomMode::UseAbility, now + Duration::from_millis(40)));
    assert!(engine.auto_parry.pending_restore == after_step);
    assert!(!engine.pending_input());
    assert_eq!(engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &ball, true), Some(AntiPhantomMode::UseAbility));
    assert!(engine.anti_phantom_latched);

}

#[test]
fn inactive_cleanup_keeps_valid_restore_and_focus_loss_retires_it_as_unknown() {

    let (mut engine, _, finish, _, _) = start(-100);
    engine.retire_inactive_input(true);
    assert!(engine.pending_input());
    assert!(!engine.pending_camera.as_ref().unwrap().revoked);
    engine.retire_inactive_input(false);
    assert!(!engine.pending_input());
    assert!(engine.auto_parry.pending_restore.is_none());
    assert!(engine.camera_unknown.as_ref().is_some_and(|context| context.restore));
    finish.send(Reply::Cancelled).unwrap();

}

#[test]
fn invalid_teleport_does_not_start_camera_cleanup_or_latch_q() {

    let (mut engine, mut ball, _, waiting, now) = engine(-100);
    ball.real_ball = false;
    let before = engine.auto_parry.pending_restore;
    assert!(engine.prepare_phantom_camera(&mut ball, true, AntiPhantomMode::Teleport, now));
    assert!(engine.auto_parry.pending_restore == before);
    assert!(waiting.try_recv().is_err());
    assert!(!engine.pending_input());
    assert!(!engine.anti_phantom_latched);

}
