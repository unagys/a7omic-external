use super::*;
use crate::services::input::InputWorker;
use crate::settings::{AutoParrySettings, CurveMode};
use std::sync::{
    Arc, Mutex,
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

        panic!("active curve used the synchronous sink entry");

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
            Reply::Error => Err("opaque camera send error".into()),

        }

    }
}

fn settings() -> AutoParrySettings {

    AutoParrySettings { curve_mode: CurveMode::Accelerated, ..Default::default() }

}

fn engine(input: InputDispatcher, now: Instant) -> (CombatEngine, BallTelemetryDto) {

    let mut engine = CombatEngine::new(input, AutoParryEngine::default());
    engine.auto_parry.pass_generation = 7;
    engine.auto_parry.tracked_player_model = Some(3);
    engine.auto_parry.tracked_ball = Some(0x1000);
    engine.state.rally_session_epoch = 1;
    engine.state.rally_ball_lifecycle = 2;
    engine.state.rally_character_epoch = 3;
    let mut ball = BallTelemetryDto {
        pass_generation: 7,
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    engine.start_curve(&mut ball, &settings(), Some((11, 3, 1)), true, now);
    assert!(!engine.pending_input());
    ball.conservative_tti_ms = Some(300.0);
    (engine, ball)

}

fn start() -> (CombatEngine, BallTelemetryDto, Sender<Reply>, (i32, i32), Instant) {

    let now = Instant::now();
    let (entered, waiting) = mpsc::channel();
    let (finish, reply) = mpsc::channel();
    let input = InputWorker::spawn(GatedCamera { entered, finish: reply });
    let (mut engine, mut ball) = engine(InputDispatcher::with_sink(Box::new(input), now), now);
    engine.start_curve(&mut ball, &settings(), Some((11, 3, 1)), true, now + Duration::from_millis(20));
    let movement = waiting.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(engine.pending_input());
    assert_eq!(engine.auto_parry.pending_curve.unwrap().sent_x, 0);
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
        assert!(Instant::now() < deadline, "camera reply did not arrive");
        std::thread::yield_now();

    }

}

#[test]
fn active_curve_returns_with_one_ticket_and_no_unconfirmed_movement() {

    let (mut engine, mut ball, finish, movement, _) = start();
    assert_eq!(ball.auto_curve_result.as_deref(), Some("camera_input_pending"));
    assert!(engine.auto_parry.pending_restore.is_none());
    assert!(engine.camera_before_phantom(false));
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_curve(pending, receipt, true));
    engine.observe_pending_camera(&mut ball);
    assert!(!engine.pending_input());
    let curve = engine.auto_parry.pending_curve.unwrap();
    assert_eq!((curve.sent_x, curve.sent_y), movement);
    assert_eq!(ball.auto_curve_delta, Some([movement.0, movement.1]));

}

#[test]
fn phantom_takeover_drains_actual_curve_before_q_latch_and_restore() {

    let (mut engine, mut ball, finish, movement, _) = start();
    assert!(!engine.camera_before_phantom(true));
    assert!(!engine.anti_phantom_latched);
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.pending_camera = Some(engine.complete_curve(pending, receipt, true));
    ball.input_ack_state = "fresh_ack".into();
    engine.observe_pending_camera(&mut ball);
    assert!(engine.camera_before_phantom(true));
    assert_eq!(ball.input_ack_state, "fresh_ack");
    assert!(engine.auto_parry.pending_curve.is_none());
    let restore = engine.auto_parry.pending_restore.unwrap();
    assert_eq!((restore.x, restore.y), (-movement.0, -movement.1));
    assert_eq!(ball.auto_curve_result.as_deref(), Some("camera_input_retired"));

}

#[test]
fn attempted_cancel_and_opaque_error_cannot_retry_curve_in_the_same_scene() {

    for reply in [Reply::Cancelled, Reply::Error] {

        let (mut engine, mut ball, finish, _, now) = start();
        let (pending, receipt) = completion(&mut engine, &finish, reply);
        assert!(receipt.attempted);
        engine.pending_camera = Some(engine.complete_curve(pending, receipt, true));
        engine.observe_pending_camera(&mut ball);
        assert!(!engine.pending_input());
        assert!(engine.camera_unknown.is_some());
        engine.start_curve(&mut ball, &settings(), Some((11, 3, 1)), true, now + Duration::from_millis(40));
        assert!(!engine.pending_input());
        assert!(engine.auto_parry.pending_curve.is_none());
        assert_eq!(ball.auto_curve_result.as_deref(), Some("camera_submission_unknown"));
        assert!(engine.auto_parry.fired_generation.is_none());

    }

}

#[test]
fn late_reply_cannot_mutate_a_replaced_model_or_character_scene() {

    for replace_model in [true, false] {

        let (mut engine, mut ball, finish, _, _) = start();
        if replace_model {
            engine.auto_parry.tracked_player_model = Some(4);
        } else {
            engine.state.rally_character_epoch += 1;
        }
        let curve = engine.auto_parry.pending_curve;
        let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
        engine.pending_camera = Some(engine.complete_curve(pending, receipt, false));
        engine.observe_pending_camera(&mut ball);
        assert!(engine.auto_parry.pending_curve == curve);
        assert!(engine.auto_parry.pending_restore.is_none());
        assert!(engine.auto_parry.last_action_sequence.is_none());

    }

}

#[test]
fn late_moved_step_only_adds_its_inverse_without_cancelling_a_new_curve() {

    let (mut engine, _, finish, movement, _) = start();
    engine.auto_parry.pass_generation = 8;
    let curve = engine.auto_parry.pending_curve.as_mut().unwrap();
    curve.generation = 8;
    curve.target_player = 12;
    curve.sent_x = 40;
    let replacement = engine.auto_parry.pending_curve;
    let (pending, receipt) = completion(&mut engine, &finish, Reply::Moved);
    engine.complete_curve(pending, receipt, true);
    assert!(engine.auto_parry.pending_curve == replacement);
    let restore = engine.auto_parry.pending_restore.unwrap();
    assert_eq!((restore.x, restore.y), (-movement.0, -movement.1));

}

#[test]
fn unresolved_clear_records_uncertainty_before_policy_revoke_without_retry() {

    let (mut engine, mut ball, finish, _, now) = start();
    engine.clear_input();
    assert!(!engine.pending_input());
    assert!(engine.camera_unknown.is_some());
    assert_eq!(engine.state.last_input_result.as_deref(), Some("admitted camera outcome unknown"));
    engine.start_curve(&mut ball, &settings(), Some((11, 3, 1)), true, now + Duration::from_millis(40));
    assert!(!engine.pending_input());
    assert_eq!(ball.auto_curve_result.as_deref(), Some("camera_submission_unknown"));
    finish.send(Reply::Cancelled).unwrap();

}

struct ImmediateCamera(Arc<Mutex<Vec<(i32, i32)>>>);

impl InputSink for ImmediateCamera {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let InputRequest::MoveMouse { x, y } = request else {
            panic!("unexpected input");
        };
        self.0.lock().unwrap().push((x, y));
        Ok(InputDispatchReceipt::MouseMoved)

    }
}

#[test]
fn immediate_sink_keeps_the_original_curve_receipt_path() {

    let now = Instant::now();
    let moves = Arc::new(Mutex::new(Vec::new()));
    let (mut engine, mut ball) = engine(InputDispatcher::with_sink(Box::new(ImmediateCamera(moves.clone())), now), now);
    engine.start_curve(&mut ball, &settings(), Some((11, 3, 1)), true, now + Duration::from_millis(20));
    assert!(!engine.pending_input());
    let movement = moves.lock().unwrap()[0];
    assert_eq!(moves.lock().unwrap().len(), 1);
    let curve = engine.auto_parry.pending_curve.unwrap();
    assert_eq!((curve.sent_x, curve.sent_y), movement);
    assert_eq!(ball.auto_curve_result.as_deref(), Some("camera_preparing"));

}
