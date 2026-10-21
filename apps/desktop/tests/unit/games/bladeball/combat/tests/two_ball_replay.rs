use super::*;
use crate::games::bladeball::auto_parry::tests::{FakeProcess, generation::return_fixture};
use crate::games::bladeball::auto_parry::{ParrySample, PassPhase};
use crate::games::bladeball::target::CursorTarget;
use crate::offsets;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::settings::AutoParrySettings;
use crate::shared::math::{Mat3, Vec2, Vec3};

#[path = "two_ball_replay/delayed_physics.rs"]
mod delayed_physics;

#[derive(Deserialize)]
struct Capture {
    settings: AutoParrySettings,
    sampled_accuracy: Option<f32>,
    humanizer_seed: Option<u64>,
    return_us: Option<u64>,
    early_until_us: Option<u64>,
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
struct Frame {
    at_us: u64,
    local: Vec3,
    collider_size: Option<Vec3>,
    collider_rotation: Option<Mat3>,
    balls: Vec<Ball>,
    opponent: Option<Opponent>,
    parrying: Option<bool>,
    parry_age_ms: Option<f32>,
    cooldown_component: Option<f32>,
    ping_ms: Option<f32>,
    game_fps: Option<f32>,
    closest: Option<f32>,
}

#[derive(Deserialize)]
struct Ball {
    id: usize,
    position: Vec3,
    velocity: Vec3,
    command: Option<Vec3>,
    radius: f32,
    target: String,
    from: Option<String>,
}

#[derive(Deserialize)]
struct Opponent {
    position: Option<Vec3>,
    age_ms: u64,
    generation: u64,
}

struct ReplayInput {
    input: FakeInput,
}

impl InputSink for ReplayInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let mut result = self.input.send_input(request)?;
        if matches!(request, InputRequest::Parry { press: InputPress::Hold(_), .. })
            && let InputDispatchReceipt::Parry(receipt) = &mut result
        {

            // a held primary reports its inserted down event before release.
            receipt.requested = 1;
            receipt.sent = receipt.sent.min(1);

        }
        Ok(result)

    }

    fn release(&mut self, parry_type: ParryType, key: u16) {

        self.input.release(parry_type, key);

    }
}

fn write_string(process: &FakeProcess, address: usize, value: &str) {

    assert!(value.len() < 16, "the replay uses inline anonymized names");
    for (index, byte) in value.bytes().enumerate() {
        process.set(address + index, byte);
    }
    process.set(address + offsets::misc::string_length(), value.len() as u64);

}

fn fixture(now: Instant) -> (FakeProcess, CombatEngine, Arc<Mutex<FakeCalls>>) {

    let (process, mut auto_parry) = return_fixture(now, 50.0, 19, 1.0);
    auto_parry.motion.reset();
    auto_parry.reset_generation();
    auto_parry.pass_generation = 1;
    auto_parry.pass_phase = PassPhase::Armed;
    auto_parry.fired_generation = None;
    auto_parry.diagnostic_capture = true;
    let template = auto_parry.cache.ball.clone().unwrap();
    for id in 0..2 {

        let base = 0x100000 + id * 0x10000;
        let mut ball = template.clone();
        ball.address = 0x7000 + id * 0x10000;
        ball.primitive = 0x8000 + id * 0x10000;
        ball.real_attribute = Some(base + 0x400);
        ball.target_attribute = Some(base + 0x458);
        ball.from_attribute = Some(base + 0x4b0);
        ball.linear_velocity = Some(base + 0x2000);
        process.set(ball.address + offsets::instance::parent(), ball.folder);
        process.set(ball.address + offsets::base_part::primitive(), ball.primitive);
        process.set(ball.address + 0x38, base);
        process.set(base, base + 0x100);
        process.set(base + 8, base + 0x110);
        process.set(base + 0x100, base + 0x200);
        process.set(base + 0x210, base + 0x400);
        for (index, name) in ["realBall", "target", "from"].into_iter().enumerate() {

            let key = base + 0x1000 + index * 0x100;
            process.set(base + 0x400 + index * 0x58, key);
            write_string(&process, key + 8, name);

        }
        process.set(base + 0x418, 1_u8);
        process.set(base + 0x2000 + offsets::instance::parent(), ball.address);
        process.set(base + 0x2000 + offsets::instance::class_descriptor(), 0x350000_usize);
        if id == 0 {
            auto_parry.cache.ball = Some(ball.clone());
        }
        auto_parry.cache.ball_candidates.insert(ball.address, ball);

    }
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let input = ReplayInput { input: FakeInput { calls: calls.clone() } };
    let engine = CombatEngine::with_input(Box::new(input), auto_parry, now);
    (process, engine, calls)

}

fn apply_frame(process: &FakeProcess, engine: &mut CombatEngine, frame: &Frame, at: Instant) -> PlayerRosterSnapshot {

    let auto = &mut engine.auto_parry;
    auto.cache.last_ball_scan = Some(at);
    auto.cache.player.as_mut().unwrap().validated_at = at;
    auto.cache.player.as_mut().unwrap().collider_size = frame.collider_size;
    process.set(0xb000 + offsets::primitive::rotation(), frame.collider_rotation.unwrap_or_default());
    process.set(0xb000 + offsets::primitive::position(), frame.local);
    auto.cooldown.local_player = 0x2000;
    auto.cooldown.resolved_at = Some(at);
    auto.cooldown.gradient = frame.cooldown_component.map(|_| 0x60000);
    if let Some(component) = frame.cooldown_component {
        process.set(0x60000 + offsets::ui_gradient::offset() + size_of::<f32>(), component);
    }
    let age = Duration::from_secs_f32(frame.parry_age_ms.unwrap_or(0.0).max(0.0) / 1000.0);
    auto.observe_parry_input(ParrySample {
        model: 0x3000,
        started: at - age,
        observed: at,
        parrying: frame.parrying,
    });
    for ball in &frame.balls {

        let address = 0x7000 + ball.id * 0x10000;
        let base = 0x100000 + ball.id * 0x10000;
        let primitive = 0x8000 + ball.id * 0x10000;
        for cached in auto
            .cache
            .ball_candidates
            .get_mut(&address)
            .into_iter()
            .chain(auto.cache.ball.as_mut().filter(|cached| cached.address == address))
        {

            cached.validated_at = at;
            cached.target_resolved_at = at;
            cached.radius = ball.radius;
            cached.linear_velocity = ball.command.map(|_| base + 0x2000);

        }
        write_string(process, base + 0x470, &ball.target);
        write_string(process, base + 0x4c8, ball.from.as_deref().unwrap_or_default());
        process.set(primitive + offsets::primitive::position(), ball.position);
        process.set(primitive + offsets::primitive::assembly_linear_velocity(), ball.velocity);
        process.set(base + 0x2000 + offsets::linear_velocity::vector_velocity(), ball.command.unwrap_or_default());

    }
    let stamp = unix_ms();
    let target = frame.opponent.as_ref().map(|opponent| CursorTarget {
        player_address: 0x21000,
        character_address: 0x31000,
        generation: opponent.generation,
        name: "selected".into(),
        projected: true,
        screen: Vec2::default(),
        cursor: Vec2::default(),
        view_center: Vec2::default(),
        screen_distance: 0.0,
        sampled_at_ms: stamp.saturating_sub(opponent.age_ms),
        position: opponent.position,
    });
    let players = target.as_ref().map(|target| PlayerSnapshot {
        key: PlayerKey {
            player_address: target.player_address,
            generation: target.generation,
        },
        address: target.player_address,
        character_address: target.character_address,
        name: target.name.clone(),
        position: target.position,
        distance: target.position.map(|position| {
            ((position.x - frame.local.x).powi(2)
                + (position.y - frame.local.y).powi(2)
                + (position.z - frame.local.z).powi(2))
            .sqrt()
        }),
        health: 100.0,
        updated_at_ms: target.sampled_at_ms,
        ..Default::default()
    });
    engine.set_cursor_target(0x1000, 0x3000, target);
    PlayerRosterSnapshot {
        updated_at_ms: stamp,
        players: players.into_iter().collect(),
        ..Default::default()
    }

}

#[test]
fn old_diagnostic_records_keep_unknown_local_geometry() {

    let capture: serde_json::Value = serde_json::from_str(include_str!("clash_turn.json")).unwrap();
    let ball: BallTelemetryDto = serde_json::from_value(capture["ball"].clone()).unwrap();
    let record = serde_json::to_value(ball).unwrap();
    for field in ["player_collider_size", "player_collider_rotation", "player_collision_radius"] {
        assert_eq!(record.get(field), Some(&serde_json::Value::Null));
    }

}

#[test]
fn recorded_two_ball_deadlines_reach_the_combat_dispatcher() {

    let capture: Capture = serde_json::from_str(include_str!("two_ball_replay.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine, calls) = fixture(now);
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        auto_parry: capture.settings,
        ..Default::default()
    };
    let activity = CombatActivity { auto_parry: true, humanizer: true, ..Default::default() };
    let mut submitted = [0; 2];
    let mut passes = std::collections::HashMap::new();
    let mut trace = Vec::new();
    for frame in capture.frames {

        let at = now + Duration::from_micros(frame.at_us);
        let players = apply_frame(&process, &mut engine, &frame, at);
        let before = calls.lock().unwrap().external2_single;
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                frame.ping_ms,
                frame.game_fps,
                &settings,
                activity,
                CombatGuards::default(),
                &players,
                frame.closest,
                true,
                4.0,
                at,
            )
            .unwrap();
        let after = calls.lock().unwrap().external2_single;
        assert_eq!(result.ball.active_ball_count, 2);
        if after != before {

            let index = usize::from(result.ball.ball_id.as_deref() == Some("0000000000017000"));
            submitted[index] += after - before;
            let count = passes.entry((index, result.ball.pass_generation)).or_insert(0);
            *count += after - before;
            assert!(*count <= 2, "a recorded pass cannot receive more than its primary and one deadline retry");
            assert_eq!(result.combat.primary_ledger_state, "submitted");
            assert!(result.ball.input_receipt.is_some_and(|receipt| {
                receipt.sent > 0 && receipt.sent == receipt.requested && !receipt.partial
            }));

        }
        if std::env::var_os("FATOMIC_TEST_TWO_BALL_TRACE").is_some() {
            trace.push(serde_json::json!({
                "at_us": frame.at_us, "ball": result.ball, "combat": result.combat,
                "submitted": after - before, "balls": engine.diagnostic_balls(),
            }));
        }

    }
    if let Some(path) = std::env::var_os("FATOMIC_TEST_TWO_BALL_TRACE") {
        std::fs::write(path, serde_json::to_vec(&trace).unwrap()).unwrap();
    }
    assert!(submitted.iter().all(|count| *count > 0), "each recorded ball must reach dispatch: {submitted:?}");

}

#[test]
fn recorded_slow_second_ball_reaches_dispatch_while_the_player_runs_away() {

    replay_slow(include_str!("slow_moving_target.json"), "FATOMIC_TEST_MOVING_TARGET_TRACE");

}

#[test]
fn recorded_curved_second_ball_beats_the_deadline_while_the_other_block_is_active() {

    replay_slow(include_str!("slow_blocked_return.json"), "FATOMIC_TEST_BLOCKED_RETURN_TRACE");

}

#[test]
fn recorded_fast_second_ball_is_not_held_past_the_previous_input_budget() {

    replay_slow(include_str!("fast_blocked_return.json"), "FATOMIC_TEST_BLOCK_BUDGET_TRACE");

}

#[test]
fn recorded_return_on_the_last_parried_ball_releases_the_old_shared_block() {

    replay_slow(include_str!("resumed_blocked_return.json"), "FATOMIC_TEST_RESUMED_RETURN_TRACE");

}

#[test]
fn recorded_target_switches_do_not_spend_a_far_return_on_old_motion() {

    let captures: Vec<Capture> = serde_json::from_str(include_str!("early_returns.json")).unwrap();
    let mut trace = Vec::new();
    let mut actions = Vec::new();
    for (index, capture) in captures.into_iter().enumerate() {

        let now = Instant::now();
        let (process, mut engine, calls) = fixture(now);
        let mut settings = AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            auto_parry: capture.settings,
            ..Default::default()
        };
        settings.auto_parry.randomized_accuracy_min = capture.sampled_accuracy.unwrap();
        settings.auto_parry.randomized_accuracy_max = capture.sampled_accuracy.unwrap();
        let activity = CombatActivity { auto_parry: true, humanizer: true, ..Default::default() };
        let return_us = capture.return_us.unwrap();
        let early_until = capture.early_until_us.unwrap();
        let mut first = None;
        let mut end = 0;
        for frame in capture.frames {

            end = frame.at_us;
            let at = now + Duration::from_micros(frame.at_us);
            engine.auto_parry.humanizer_rng_state = capture.humanizer_seed.unwrap();
            let players = apply_frame(&process, &mut engine, &frame, at);
            let before = calls.lock().unwrap().external2_single;
            let result = engine
                .update(
                    &process,
                    0x1000,
                    0x2000,
                    frame.ping_ms,
                    frame.game_fps,
                    &settings,
                    activity,
                    CombatGuards::default(),
                    &players,
                    frame.closest,
                    true,
                    4.0,
                    at,
                )
                .unwrap();
            let submitted = calls.lock().unwrap().external2_single - before;
            if submitted > 0
                && frame.at_us >= return_us
                && result.ball.ball_id.as_deref() == Some("0000000000017000")
                && first.is_none()
            {
                first = Some(frame.at_us);
            }
            if std::env::var_os("FATOMIC_TEST_EARLY_RETURN_TRACE").is_some() {
                trace.push(serde_json::json!({"case": index, "at_us": frame.at_us,
                    "submitted": submitted, "ball": result.ball, "combat": result.combat}));
            }

        }
        actions.push((first, early_until, end));

    }
    if let Some(path) = std::env::var_os("FATOMIC_TEST_EARLY_RETURN_TRACE") {
        std::fs::write(path, serde_json::to_vec(&trace).unwrap()).unwrap();
    }
    for (index, (first, early_until, end)) in actions.into_iter().enumerate() {
        assert!(first.is_some_and(|at| at >= early_until && at < end),
            "case {index} must wait for the physical window and still dispatch on this return: {first:?}, {early_until}, {end}");
    }

}

fn replay_slow(source: &str, trace_variable: &str) {

    let capture: Capture = serde_json::from_str(source).unwrap();
    let return_us = capture.return_us.unwrap_or_default();
    let humanizer_seed = capture.humanizer_seed;
    let now = Instant::now();
    let (process, mut engine, calls) = fixture(now);
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        auto_parry: capture.settings,
        ..Default::default()
    };
    // replay this ball's recorded draw instead of sampling a different send window.
    settings.auto_parry.randomized_accuracy_min = capture.sampled_accuracy.unwrap();
    settings.auto_parry.randomized_accuracy_max = capture.sampled_accuracy.unwrap();
    let activity = CombatActivity { auto_parry: true, humanizer: true, ..Default::default() };
    let mut first = None;
    let mut last = None;
    let mut trace = Vec::new();
    for frame in capture.frames {

        let at = now + Duration::from_micros(frame.at_us);
        if let Some(seed) = humanizer_seed {
            engine.auto_parry.humanizer_rng_state = seed;
        }
        let players = apply_frame(&process, &mut engine, &frame, at);
        let before = calls.lock().unwrap().external2_single;
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                frame.ping_ms,
                frame.game_fps,
                &settings,
                activity,
                CombatGuards::default(),
                &players,
                frame.closest,
                true,
                4.0,
                at,
            )
            .unwrap();
        let after = calls.lock().unwrap().external2_single;
        if result.ball.ball_id.as_deref() == Some("0000000000017000") {

            if after > before && frame.at_us >= return_us && first.is_none() {

                assert_eq!(result.combat.primary_ledger_state, "submitted");
                first = Some(frame.at_us);

            }
            last = Some((result.ball.decision.clone(), result.ball.conservative_tti_ms));

        }
        if std::env::var_os(trace_variable).is_some() {
            trace.push(serde_json::json!({
                "at_us": frame.at_us, "ball": result.ball, "combat": result.combat,
                "submitted": after - before, "balls": engine.diagnostic_balls(),
            }));
        }

    }
    if let Some(path) = std::env::var_os(trace_variable) {
        std::fs::write(path, serde_json::to_vec(&trace).unwrap()).unwrap();
    }
    assert!(first.is_some_and(|at| at < 3_900_000), "the second ball needs input before death: {first:?}, {last:?}");

}

#[test]
fn auto_spam_keeps_the_return_when_engine_selection_switches_balls() {

    let now = Instant::now();
    let (process, mut engine, calls) = fixture(now);
    engine.auto_parry.start_ball(0x7000, now);
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let activity = CombatActivity { auto_spam: true, ..Default::default() };
    let mut stages = Vec::new();
    let mut return_submissions = 0;
    for (index, (first_x, first_target, first_from, first_speed, second_x, second_target, second_speed)) in [
        (12.0, "local", "selected", -400.0, 80.0, "other", 400.0),
        (16.0, "selected", "local", 400.0, 84.0, "other", 400.0),
        (20.0, "selected", "local", 400.0, 88.0, "local", -400.0),
        (16.0, "local", "selected", -400.0, 84.0, "other", -400.0),
        (12.0, "local", "selected", -400.0, 80.0, "other", -400.0),
    ]
    .into_iter()
    .enumerate()
    {

        let at = now + Duration::from_millis(index as u64 * 10);
        let frame = Frame {
            at_us: index as u64 * 10_000,
            local: Vec3::default(),
            collider_size: Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 }),
            collider_rotation: Some(Mat3::default()),
            balls: vec![
                Ball {
                    id: 0, position: Vec3 { x: first_x, y: 0.0, z: 0.0 },
                    velocity: Vec3 { x: first_speed, y: 0.0, z: 0.0 },
                    command: Some(Vec3 { x: first_speed, y: 0.0, z: 0.0 }),
                    radius: 1.0, target: first_target.into(), from: Some(first_from.into()),
                },
                Ball {
                    id: 1, position: Vec3 { x: second_x, y: 0.0, z: 0.0 },
                    velocity: Vec3 { x: second_speed, y: 0.0, z: 0.0 },
                    command: Some(Vec3 { x: second_speed, y: 0.0, z: 0.0 }),
                    radius: 1.0, target: second_target.into(), from: Some("selected".into()),
                },
            ],
            opponent: Some(Opponent {
                position: Some(Vec3 { x: 15.0, y: 0.0, z: 0.0 }),
                age_ms: 0,
                generation: 1,
            }),
            parrying: Some(false),
            parry_age_ms: Some(0.0),
            cooldown_component: None,
            ping_ms: Some(40.0),
            game_fps: Some(240.0),
            closest: Some(15.0),
        };
        let players = apply_frame(&process, &mut engine, &frame, at);
        let before = calls.lock().unwrap().external2_spam.len();
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                frame.ping_ms,
                frame.game_fps,
                &settings,
                activity,
                CombatGuards::default(),
                &players,
                frame.closest,
                true,
                4.0,
                at,
            )
            .unwrap();
        assert_eq!(result.ball.active_ball_count, 2);
        assert_eq!(
            engine.auto_parry.ball_generation_at(engine.auto_parry.tracked_ball.unwrap()),
            Some(engine.auto_parry.ball_generation),
            "the fixture must use a verified runtime ball lifecycle",
        );
        let expected = if index == 2 {
            "0000000000017000"
        } else {
            "0000000000007000"
        };
        assert_eq!(result.ball.ball_id.as_deref(), Some(expected), "selection at {index}: {stages:?}");
        stages.push((result.combat.cursor_clash_stage.clone(), result.ball.decision.clone()));
        if index == 2 {
            assert_eq!(result.combat.cursor_clash_stage, "local", "B cannot inherit A's exchange");
        }
        if index >= 3 {

            return_submissions += calls.lock().unwrap().external2_spam.len() - before;
            assert_eq!(result.combat.cursor_clash_stage, "clash", "A's return must survive selection: {stages:?}");

        }

    }
    assert!(return_submissions > 0, "the complete engine must dispatch the restored return: {stages:?}");
    assert_eq!(calls.lock().unwrap().external2_single, 0, "Auto Parry remains disabled in this spam test");

}

#[test]
fn engine_handoff_keeps_same_numbered_passes_with_their_ball() {

    let now = Instant::now();
    let (process, mut engine, calls) = fixture(now);
    engine.auto_parry.tracked_ball = None;
    engine.auto_parry.pass_generation = 0;
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.rps = 10;
    let mut frame = Frame {
        at_us: 0,
        local: Vec3::default(),
        collider_size: Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 }),
        collider_rotation: Some(Mat3::default()),
        balls: vec![
            Ball {
                id: 0, position: Vec3 { x: 12.0, y: 0.0, z: 0.0 },
                velocity: Vec3 { x: -400.0, y: 0.0, z: 0.0 },
                command: Some(Vec3 { x: -400.0, y: 0.0, z: 0.0 }),
                radius: 1.0, target: "local".into(), from: Some("selected".into()),
            },
            Ball {
                id: 1, position: Vec3 { x: 20.4, y: 0.0, z: 0.0 },
                velocity: Vec3 { x: -400.0, y: 0.0, z: 0.0 },
                command: Some(Vec3 { x: -400.0, y: 0.0, z: 0.0 }),
                radius: 1.0, target: "local".into(), from: Some("selected".into()),
            },
        ],
        opponent: Some(Opponent {
            position: Some(Vec3 { x: 30.0, y: 0.0, z: 0.0 }),
            age_ms: 0,
            generation: 1,
        }),
        parrying: Some(false),
        parry_age_ms: Some(0.0),
        cooldown_component: Some(0.5),
        ping_ms: Some(40.0),
        game_fps: Some(240.0),
        closest: Some(30.0),
    };
    let players = apply_frame(&process, &mut engine, &frame, now);
    let mut first = engine
        .update(
            &process,
            0x1000,
            0x2000,
            frame.ping_ms,
            frame.game_fps,
            &settings,
            CombatActivity::default(),
            CombatGuards::default(),
            &players,
            frame.closest,
            true,
            4.0,
            now,
        )
        .unwrap()
        .ball;
    assert!(engine.operational);
    assert_eq!(calls.lock().unwrap().external2_single, 0);
    assert_eq!(first.ball_id.as_deref(), Some("0000000000007000"));
    assert_eq!(first.active_ball_count, 2);
    let first_generation = engine.auto_parry.ball_generation;
    assert_eq!(engine.auto_parry.ball_generation_at(0x7000), Some(first_generation));
    let (sequence, completed) = engine
        .dispatch_spam(
            CombatOwner::AutoSpam,
            1,
            ParryType::Keyboard,
            settings.auto_parry.game_parry_key,
            true,
            first.pass_generation,
            now,
            source_parry_window,
        )
        .unwrap();
    assert_eq!(completed, 1);
    assert_eq!(engine.auto_rate.samples.back().map(|(at, _)| *at), Some(now));
    engine.auto_parry.record_spam_parry(&mut first, sequence, settings.auto_parry.game_parry_key, now);
    let at = now + Duration::from_millis(1);
    frame.at_us = 1_000;
    frame.balls[0].position.x = 12.4;
    frame.balls[0].velocity.x = 400.0;
    frame.balls[0].command.as_mut().unwrap().x = 400.0;
    frame.balls[0].target = "selected".into();
    frame.balls[0].from = Some("local".into());
    frame.balls[1].position.x = 20.0;
    let players = apply_frame(&process, &mut engine, &frame, at);
    let result = engine
        .update(
            &process,
            0x1000,
            0x2000,
            frame.ping_ms,
            frame.game_fps,
            &settings,
            CombatActivity { auto_parry: true, ..Default::default() },
            CombatGuards::default(),
            &players,
            frame.closest,
            true,
            4.0,
            at,
        )
        .unwrap();
    assert_eq!(result.ball.active_ball_count, 2);
    assert_eq!(result.ball.ball_id.as_deref(), Some("0000000000017000"));
    assert_eq!(result.ball.pass_generation, first.pass_generation, "the two real ball tracks must share the pass number");
    assert_ne!(engine.auto_parry.ball_generation, first_generation);
    assert_eq!(engine.auto_parry.ball_generation_at(0x17000), Some(engine.auto_parry.ball_generation));
    assert_eq!(engine.auto_rate.samples.back().map(|(at, _)| *at), Some(now));
    assert_ne!(result.ball.decision, "spam_handoff_wait");
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert!(result.ball.input_receipt.is_some_and(|receipt| receipt.sent == 1 && receipt.requested == 1 && !receipt.partial));

}
