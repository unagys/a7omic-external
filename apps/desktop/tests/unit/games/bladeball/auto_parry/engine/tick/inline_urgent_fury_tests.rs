use super::urgent_fury_parry;
use super::*;

#[test]
fn secondary_fracture_charge_blocks_input_on_both_balls() {

    let mut engine = AutoParryEngine::default();
    let start = Instant::now();
    let player = PlayerState {
        name: "local".into(),
        model: 0x1000,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: None,
        collider_rotation: None,
        fallback_radius: 1.0,
    };
    engine.sync_player(player.model);
    engine.cooldown.ability_name = Some("Fracture".into());
    let activity = FeatureActivity {
        auto_parry: true,
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let scope = reader::FractureScope { player: 2, gui: 3, hotbar: 4 };
    let sample = reader::FractureSample {
        model: player.model,
        player: 2,
        label: 5,
        count: 2,
        observed: start,
    };
    engine.cache.parry_reader = Some(ParryReader::with_fracture(sample, scope));
    engine.update_fracture(2, &player, &[], activity, start);
    let used = start + Duration::from_millis(10);
    engine.cache.parry_reader =
        Some(ParryReader::with_fracture(reader::FractureSample { count: 1, observed: used, ..sample }, scope));
    engine.update_fracture(2, &player, &[], activity, used);

    for address in [0x2000, 0x3000] {

        engine.sync_ball(address, used);
        let ball = BallState {
            address,
            name: "ball".into(),
            target: "local".into(),
            from: Some("opponent".into()),
            position: Vec3 { x: 6.0, y: 0.0, z: 0.0 },
            reported_velocity: Vec3 { x: -40.0, y: 0.0, z: 0.0 },
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: -40.0, y: 0.0, z: 0.0 }),
            radius: 4.0,
            snapshot_consistent: true,
        };
        let mut dribble = engine.dribble.update(
            DribbleObservation {
                scope: DribbleScope {
                    local_model: player.model,
                    ball_address: address,
                    ball_generation: engine.ball_generation,
                },
                observed_at: used,
                ball_position: ball.position,
                measured_velocity: Some(ball.reported_velocity),
                local_position: Vec3::default(),
                target: Some("local"),
                local_target: true,
                snapshot_consistent: true,
                partial_read: false,
                discontinuity: false,
                input_allowed: true,
                ability_key_down: false,
                ability_state_known: true,
                ability_ready: false,
                ability_active: true,
                ability_name: Some("Fracture"),
            },
            DribbleConfig {
                support_mode: DribbleSupportMode::HeuristicOnly,
                ..Default::default()
            },
        );
        assert!(!dribble.hold_parry);
        engine.fracture.apply(&mut dribble);
        let mut telemetry = BallTelemetryDto {
            local_target: true,
            local_alive: true,
            real_ball: true,
            snapshot_consistent: true,
            ..Default::default()
        };
        dribble.apply(&mut telemetry);
        let result = engine
            .tick_frame(TickFrameContext {
                telemetry,
                ball: &ball,
                player: &player,
                dribble: &dribble,
                player_position: Vec3::default(),
                slashes_fury_equipped: false,
                reported_speed: 40.0,
                command_speed: Some(40.0),
                settings: &AutoParrySettings::default(),
                activity,
                now: used,
                ping_ms: None,
                game_fps: Some(60.0),
            })
            .unwrap();
        assert_eq!(result.decision, "ability_takeover_hold");
        assert!(!result.would_fire);
        assert!(!engine.has_intent());

    }

}

#[test]
fn pending_fury_releases_parry_for_a_fast_imminent_local_ball() {

    assert!(urgent_fury_parry(true, true, 40.0, 5.0, 695.0));
    assert!(!urgent_fury_parry(true, true, 90.0, 5.0, 695.0));
    assert!(!urgent_fury_parry(true, true, 10.0, 5.0, 70.0));
    assert!(!urgent_fury_parry(true, false, 40.0, 5.0, 695.0));
    assert!(!urgent_fury_parry(false, true, 40.0, 5.0, 695.0));

}

#[test]
fn ability_hold_tracks_a_return_without_releasing_input() {

    let mut engine = AutoParryEngine::default();
    let start = Instant::now();
    engine.sync_player(0x1000);
    engine.sync_ball(0x2000, start);
    engine.pass_phase = PassPhase::Committed;
    engine.last_local_target = true;
    engine.fired_generation = Some(engine.pass_generation);
    engine.input_ack_state = InputAckState::Cancelled;
    engine.input_ack_reason = "awaiting_physical_evidence";
    let previous_generation = engine.pass_generation;
    let player = PlayerState {
        name: "local".into(),
        model: 0x1000,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 }),
        collider_rotation: None,
        fallback_radius: 1.0,
    };
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut reducer = DribbleReducer::default();
    let hold = reducer.update(
        DribbleObservation {
            scope: DribbleScope {
                local_model: player.model,
                ball_address: 0x2000,
                ball_generation: engine.ball_generation,
            },
            observed_at: start,
            ball_position: Vec3 { x: 40.0, y: 0.0, z: 0.0 },
            measured_velocity: None,
            local_position: Vec3::default(),
            target: Some("local"),
            local_target: true,
            snapshot_consistent: true,
            partial_read: false,
            discontinuity: false,
            input_allowed: true,
            ability_key_down: true,
            ability_state_known: true,
            ability_ready: true,
            ability_active: false,
            ability_name: Some("Fracture"),
        },
        DribbleConfig {
            support_mode: DribbleSupportMode::HeuristicOnly,
            ..Default::default()
        },
    );
    assert!(hold.hold_parry);

    for (millis, x, target, velocity) in [
        (10, 50.0, "opponent", 100.0),
        (30, 70.0, "opponent", 100.0),
        (50, 60.0, "local", -100.0),
    ] {

        let ball = BallState {
            address: 0x2000,
            name: "ball".into(),
            target: target.into(),
            from: Some(if target == "local" { "opponent" } else { "local" }.into()),
            position: Vec3 { x, y: 0.0, z: 0.0 },
            reported_velocity: Vec3 { x: velocity, y: 0.0, z: 0.0 },
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: velocity, y: 0.0, z: 0.0 }),
            radius: 4.0,
            snapshot_consistent: true,
        };
        let mut telemetry = BallTelemetryDto {
            local_target: target == "local",
            local_alive: true,
            real_ball: true,
            snapshot_consistent: true,
            ball_id: Some(format!("{:016x}", ball.address)),
            pass_generation: engine.pass_generation,
            ..Default::default()
        };
        hold.apply(&mut telemetry);
        let result = engine
            .tick_frame(TickFrameContext {
                telemetry,
                ball: &ball,
                player: &player,
                dribble: &hold,
                player_position: Vec3::default(),
                slashes_fury_equipped: false,
                reported_speed: 100.0,
                command_speed: Some(100.0),
                settings: &settings,
                activity,
                now: start + Duration::from_millis(millis),
                ping_ms: None,
                game_fps: Some(60.0),
            })
            .unwrap();
        assert_eq!(result.decision, "ability_takeover_hold");
        assert!(!result.would_fire);
        assert!(!engine.has_intent());

    }

    assert!(engine.pass_generation > previous_generation, "the return during hold must replace the cancelled pass");
    assert_eq!(engine.input_ack_state, InputAckState::Idle);
    assert!(engine.fired_generation.is_none());
    assert!(engine.last_local_target);
    assert_eq!(engine.pass_phase, PassPhase::Armed);

}
