use super::*;
use crate::shared::math::Vec2;
use crate::process::WindowBounds;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::shared::math::Mat4;

fn rally_player() -> PlayerSnapshot {

    let mut player = PlayerSnapshot {
        key: PlayerKey { player_address: 2, generation: 1 },
        address: 2,
        character_address: 22,
        name: "opponent".into(),
        health: 100.0,
        position: Some(Vec3 { x: 5.0, y: 0.0, z: 0.0 }),
        updated_at_ms: 1000,
        ..Default::default()
    };
    player.parts.insert("Head".into(), Vec3 { x: 5.0, y: 1.0, z: 0.0 });
    player.parts.insert("HumanoidRootPart".into(), Vec3 { x: 5.0, y: 0.0, z: 0.0 });
    player

}

fn rally_projection() -> (Mat4, WindowBounds, Vec2) {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.1;
    matrix.data[5] = 0.1;
    matrix.data[15] = 1.0;
    (matrix, WindowBounds { x: 30, y: 40, width: 1000, height: 1000 }, Vec2 { x: 750.0, y: 500.0 })

}

#[test]
fn auto_parry_keeps_rally_target_when_projection_is_missing() {

    let player = rally_player();
    let mut shot = spacing_ball(5.0, 100.0);
    shot.updated_at_ms = 1000;
    for returning in [false, true] {

        shot.local_target = returning;
        shot.target = Some(if returning { "local" } else { "opponent" }.into());
        shot.from = Some(if returning { "opponent" } else { "local" }.into());
        let mut engine = CombatEngine::default();
        let target = engine
            .select_cursor_target(
                &[player.clone()],
                1,
                11,
                111,
                true,
                CombatActivity { auto_parry: true, ..Default::default() },
                true,
                &shot,
                None,
                1000,
            )
            .expect("a fresh rally partner must survive camera loss with auto parry alone");
        assert_eq!(target.player_address, 2);
        assert_eq!(target.position, player.position);
        assert!(!target.projected);
        assert_eq!(target.curve_side(), None);
        engine.set_cursor_target(1, 111, Some(target.clone()));
        assert_eq!(engine.auto_parry.return_target.as_ref(), Some(&target));

    }

}

#[test]
fn auto_parry_projection_loss_preserves_return_identity() {

    let mut player = rally_player();
    let mut shot = spacing_ball(5.0, 100.0);
    shot.updated_at_ms = 1000;
    let activity = CombatActivity { auto_parry: true, ..Default::default() };
    let projection = rally_projection();
    let mut engine = CombatEngine::default();
    let selected = engine
        .select_cursor_target(&[player.clone()], 1, 11, 111, true, activity, true, &shot, Some(projection), 1000)
        .unwrap();
    assert!(selected.projected);
    engine.set_cursor_target(1, 111, Some(selected.clone()));
    engine.cursor_clash.observe(&shot, Instant::now(), Duration::from_millis(120));
    engine.auto_parry.opponent_reached = true;
    player.position.as_mut().unwrap().x = 100.0;
    for part in player.parts.values_mut() {
        part.x = 100.0;
    }
    let retained = engine
        .select_cursor_target(&[player.clone()], 1, 11, 111, true, activity, true, &shot, Some(projection), 1000)
        .expect("offscreen projection cannot clear the active return target");
    assert!(retained.same_identity(&selected));
    assert_eq!(retained.position, player.position);
    assert!(!retained.projected);
    assert_eq!(retained.curve_side(), None);
    engine.set_cursor_target(1, 111, Some(retained.clone()));
    assert_eq!(engine.cursor_target(), Some(&retained));
    let cached = engine.auto_parry.return_target.as_ref().unwrap();
    assert!(cached.same_identity(&retained));
    assert_eq!(cached.name, retained.name);
    assert_eq!(cached.position, retained.position);
    assert_eq!(cached.sampled_at_ms, retained.sampled_at_ms);
    assert!(engine.auto_parry.opponent_reached);

}

#[test]
fn rally_fallback_preserves_feature_and_input_gates() {

    let player = rally_player();
    let mut shot = spacing_ball(5.0, 100.0);
    shot.updated_at_ms = 1000;
    let engine = CombatEngine::default();
    let activities = [
        CombatActivity { auto_spam: true, ..Default::default() },
        CombatActivity { auto_spam: true, auto_parry: true, ..Default::default() },
        CombatActivity::default(),
        CombatActivity { assist: true, ..Default::default() },
        CombatActivity { triggerbot: true, ..Default::default() },
        CombatActivity { ability_triggerbot: true, ..Default::default() },
        CombatActivity { manual_spam: true, ..Default::default() },
    ];
    for (index, activity) in activities.into_iter().enumerate() {

        let expected = index < 2;
        for input_allowed in [false, true] {

            let target = engine.select_cursor_target(
                &[player.clone()],
                1,
                11,
                111,
                true,
                activity,
                input_allowed,
                &shot,
                None,
                1000,
            );
            assert_eq!(target.is_some(), expected && input_allowed, "case {index}, input {input_allowed}");

        }

    }

}

#[test]
fn rally_fallback_rejects_stale_or_ambiguous_snapshots() {

    let engine = CombatEngine::default();
    let activity = CombatActivity { auto_parry: true, auto_spam: true, ..Default::default() };
    let player = rally_player();
    let mut shot = spacing_ball(5.0, 100.0);
    shot.updated_at_ms = 1000;
    let target = engine
        .select_cursor_target(&[player.clone()], 1, 11, 111, true, activity, true, &shot, None, 1100)
        .unwrap();
    assert_eq!(target.player_address, 2);
    assert!(engine.select_cursor_target(
        &[player.clone()], 1, 11, 111, true, activity, true, &shot, None, 1101,
    ).is_none());
    for case in 0..21 {

        let mut players = vec![player.clone()];
        let mut ball = shot.clone();
        let mut input_allowed = true;
        let mut local_root = 111;
        match case {

            0 => input_allowed = false,
            1 => local_root = 0,
            2 => ball.updated_at_ms = 899,
            3 => ball.observation_age_ms = Some(101.0),
            4 => ball.snapshot_consistent = false,
            5 => ball.local_alive = false,
            6 => ball.real_ball = false,
            7 => ball.ball_id = None,
            8 => ball.local_player = None,
            9 => ball.target = Some("third".into()),
            10 => players[0].updated_at_ms = 899,
            11 => players[0].updated_at_ms = 1001,
            12 => players[0].health = 0.0,
            13 => players[0].health = f32::NAN,
            14 => players[0].teammate = true,
            15 => players[0].character_address = 0,
            16 => players[0].key.player_address = 0,
            17 => players.push(player.clone()),
            18 => ball.from = None,
            19 => ball.local_target = true,
            20 => ball.observation_age_ms = Some(-1.0),
            _ => unreachable!(),

        }
        assert!(engine.select_cursor_target(
            &players, 1, 11, local_root, true, activity, input_allowed, &ball, None, 1000,
        ).is_none(), "case {case}");

    }

}

#[test]
fn projected_cursor_choice_keeps_priority_over_rally_target() {

    let mut other = rally_player();
    other.key.player_address = 3;
    other.address = 3;
    other.character_address = 33;
    other.name = "other".into();
    other.position.as_mut().unwrap().x = 1.0;
    for part in other.parts.values_mut() {
        part.x = 1.0;
    }
    let mut shot = spacing_ball(5.0, 100.0);
    shot.updated_at_ms = 1000;
    let (matrix, bounds, _) = rally_projection();
    let target = CombatEngine::default()
        .select_cursor_target(
            &[rally_player(), other],
            1,
            11,
            111,
            true,
            CombatActivity { auto_parry: true, ..Default::default() },
            true,
            &shot,
            Some((matrix, bounds, Vec2 { x: 550.0, y: 500.0 })),
            1000,
        )
        .unwrap();
    assert_eq!(target.player_address, 3);
    assert!(target.projected);

}

#[test]
fn physical_return_reuses_the_fresh_close_curve_override() {

    let mut pair = CursorClash::default();
    pair.select(1, 11, Some(selected()));
    let shot = BallTelemetryDto {
        from: Some("opponent".into()),
        distance: Some(10.0),
        reported_velocity_valid: true,
        relative_position: Some(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(Vec3 { x: -180.0, y: 0.0, z: 240.0 }),
        approach_dot: Some(0.20),
        curve_rejected: true,
        curve_override: true,
        curve_hold: Some(false),
        curve_dot: Some(0.60),
        curve_sample_age_ms: Some(0.0),
        observation_age_ms: Some(0.0),
        conservative_tti_ms: Some(30.0),
        send_deadline_ms: Some(70.0),
        required_lead_ms: Some(70.0),
        ..ball("local")
    };
    let window = Duration::from_millis(70);
    assert!(pair.physical_return(&shot, window));
    for invalid in 0..8 {

        let mut current = shot.clone();
        match invalid {

            0 => current.curve_override = false,
            1 => current.curve_hold = Some(true),
            2 => current.observation_age_ms = Some(36.0),
            3 => current.curve_sample_age_ms = Some(26.0),
            4 => current.from = Some("third".into()),
            5 => current.observed_ball_velocity.as_mut().unwrap().x = 180.0,
            6 => current.conservative_tti_ms = Some(71.0),
            7 => current.snapshot_consistent = false,
            _ => unreachable!(),

        }
        assert!(!pair.physical_return(&current, window), "case {invalid}");

    }

}

fn selected() -> CursorTarget {

    CursorTarget {
        player_address: 2,
        character_address: 22,
        generation: 1,
        name: "opponent".into(),
        position: None,
        projected: true,
        screen: Vec2::default(),
        cursor: Vec2::default(),
        view_center: Vec2::default(),
        screen_distance: 0.0,
        sampled_at_ms: 1,
    }

}

fn ball(target: &str) -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball".into()),
        target: Some(target.into()),
        local_player: Some("local".into()),
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        local_target: target == "local",
        // each call represents a freshly sampled role snapshot.
        observation_age_ms: Some(0.0),
        ..Default::default()
    }

}

fn spacing_ball(distance: f32, speed: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        from: Some("local".into()),
        distance: Some(distance),
        speed: Some(speed),
        reported_velocity_valid: true,
        observation_age_ms: Some(0.0),
        required_lead_ms: Some(70.0),
        relative_position: Some(Vec3 { x: distance, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(Vec3 { x: speed, y: 0.0, z: 0.0 }),
        ..ball("opponent")
    }

}

#[test]
fn a_proven_incoming_deadline_survives_an_old_curve_sample() {

    let now = Instant::now();
    for invalid in 0..8 {

        let mut engine = CombatEngine::default();
        let mut target = selected();
        target.sampled_at_ms = unix_ms();
        engine.set_cursor_target(1, 11, Some(target));
        let mut settings = AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            ..Default::default()
        };
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        engine.cursor_spam(&mut ball("local"), Some(10.0), &settings, now);
        engine.cursor_spam(&mut spacing_ball(10.0, 300.0), Some(10.0), &settings, now);
        let mut incoming = BallTelemetryDto {
            from: Some("opponent".into()),
            pass_phase: "armed".into(),
            distance: Some(14.0),
            reported_velocity_valid: true,
            speed: Some(200.0),
            required_lead_ms: Some(70.0),
            conservative_tti_ms: Some(50.0),
            physical_tti_ms: Some(35.0),
            relative_position: Some(Vec3 { x: 14.0, y: 0.0, z: 0.0 }),
            observed_ball_velocity: Some(Vec3 { x: -200.0, y: 0.0, z: 0.0 }),
            command_velocity: Some(Vec3 { x: -250.0, y: 0.0, z: 0.0 }),
            command_velocity_valid: true,
            curve_rejected: true,
            approach_dot: Some(-0.1),
            ..ball("local")
        };
        match invalid {

            1 => incoming.physical_tti_ms = None,
            2 => incoming.observation_age_ms = Some(36.0),
            3 => incoming.observed_ball_velocity.as_mut().unwrap().x = 200.0,
            4 => incoming.command_velocity.as_mut().unwrap().x = 250.0,
            5 => incoming.from = Some("third_player".into()),
            6 => incoming.physical_tti_ms = Some(71.0),
            7 => {

                incoming.from = Some("local".into());
                incoming.approach_dot = Some(1.0);

            }
            _ => {}

        }
        let decision = engine.spam_decision(
            1,
            &mut incoming,
            Some(10.0),
            &settings,
            CombatActivity { auto_spam: true, ..Default::default() },
            CombatGuards::default(),
            false,
            now + Duration::from_millis(20),
        );
        assert_eq!(decision.ready, invalid == 0, "case {invalid}: {}", decision.reason);
        if invalid == 0 {
            assert!(incoming.curve_override);
        } else {
            assert!(!incoming.curve_override);
        }

    }

}

#[test]
fn separating_pair_releases_slow_spam_before_the_hard_distance_cap() {

    let now = Instant::now();
    let mut pair = CursorClash::default();
    let tuning = AutoSpamTuningSettings::default();
    let mut shot = spacing_ball(3.0, 100.0);
    pair.sample_spacing(Some(4.0), now);
    assert!(pair.spacing_ready(&shot, Some(4.0), &tuning, 30.0, now));
    let later = now + Duration::from_millis(50);
    pair.sample_spacing(Some(7.0), later);
    assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0, later));
    assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0,
        later + Duration::from_millis(101)));
    shot.observed_ball_velocity.as_mut().unwrap().x = 600.0;
    shot.speed = Some(600.0);
    assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0,
        later + Duration::from_millis(101)));

}

#[test]
fn separating_pair_releases_fast_spam_and_a_slow_curve() {

    let now = Instant::now();
    let later = now + Duration::from_millis(50);
    let mut pair = CursorClash::default();
    let tuning = AutoSpamTuningSettings::default();
    pair.sample_spacing(Some(6.0), now);
    pair.sample_spacing(Some(7.0), later);
    let mut shot = spacing_ball(3.0, 600.0);
    assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0, later));
    shot.curve_rejected = true;
    shot.command_speed = Some(1_000.0);
    shot.command_velocity_valid = true;
    shot.speed = Some(50.0);
    shot.observed_ball_velocity.as_mut().unwrap().x = 50.0;
    assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0, later));
    assert!(pair.spacing_ready(&shot, Some(0.5), &tuning, 30.0, later));

}

#[test]
fn separation_hold_survives_duplicate_samples_and_releases_when_the_pair_approaches() {

    let now = Instant::now();
    let mut pair = CursorClash::default();
    let tuning = AutoSpamTuningSettings::default();
    let shot = spacing_ball(3.0, 600.0);
    pair.sample_spacing(Some(6.0), now);
    pair.sample_spacing(Some(7.0), now + Duration::from_millis(50));
    for elapsed in [51, 151, 300] {

        let at = now + Duration::from_millis(elapsed);
        pair.sample_spacing(Some(7.0), at);
        assert!(!pair.spacing_ready(&shot, Some(7.0), &tuning, 30.0, at));

    }
    let at = now + Duration::from_millis(350);
    pair.sample_spacing(Some(6.0), at);
    assert!(pair.spacing_ready(&shot, Some(6.0), &tuning, 30.0, at));
    pair.sample_spacing(Some(7.0), at + Duration::from_millis(50));
    assert!(pair.separating);
    pair.observe(&BallTelemetryDto::default(), at, Duration::from_millis(120));
    assert!(!pair.separating);

}

#[test]
fn retreating_after_a_close_parry_stops_due_spam_inside_the_configured_range() {

    let now = Instant::now();
    let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.rps = 100;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.cursor_spam(&mut ball("local"), Some(0.5), &settings, now);
    let mut outgoing = spacing_ball(3.0, 600.0);
    outgoing.command_velocity_valid = true;
    outgoing.command_speed = Some(600.0);
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    assert!(engine.cursor_spam(&mut outgoing, Some(0.5), &settings, now).ready);
    let first = engine.dispatch_cps_spam(outgoing.clone(), &settings, activity, now, Duration::from_millis(500));
    assert_eq!(first.decision, "cursor_preparry");
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);

    for (elapsed, distance) in [(20, 3.0), (50, 7.0), (151, 7.0)] {

        let at = now + Duration::from_millis(elapsed);
        let decision = engine.cursor_spam(&mut outgoing, Some(distance), &settings, at);
        assert!(!decision.ready, "{}", decision.reason);
        assert_eq!(decision.reason, "cursor_spacing_hold");
        let sent = engine.dispatch_cps_spam(outgoing.clone(), &settings, activity, at, Duration::from_millis(500));
        assert_eq!(sent.decision, "cursor_spacing_hold");
        assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
        assert_eq!(engine.cursor_target().unwrap().name, "opponent");

    }

}

#[test]
fn separating_pair_does_not_arm_a_new_outbound_preparry() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut target = selected();
    target.position = Some(Vec3 { x: 8.0, y: 0.0, z: 0.0 });
    target.sampled_at_ms = unix_ms();
    engine.set_cursor_target(1, 11, Some(target));
    let mut settings = AppSettings::default();
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.cursor_spam(&mut ball("local"), Some(4.0), &settings, now);
    let mut outgoing = spacing_ball(3.0, 600.0);
    outgoing.position = outgoing.relative_position;
    outgoing.ball_radius = Some(1.0);
    outgoing.command_velocity_valid = true;
    outgoing.command_speed = Some(600.0);
    outgoing.command_velocity = outgoing.observed_ball_velocity;
    let at = now + Duration::from_millis(50);
    let decision = engine.cursor_spam(&mut outgoing, Some(7.0), &settings, at);
    assert!(!decision.ready);
    assert!(!engine.cursor_clash.preparry_pending());
    assert!(engine.cursor_clash.preclick_position.is_none());
    assert_eq!(engine.cursor_target().unwrap().name, "opponent");

}

#[test]
fn separation_does_not_hide_a_proven_incoming_deadline() {

    let now = Instant::now();
    let later = now + Duration::from_millis(50);
    let mut pair = CursorClash::default();
    pair.select(1, 11, Some(selected()));
    pair.sample_spacing(Some(20.0), now);
    pair.sample_spacing(Some(22.0), later);
    let mut shot = spacing_ball(8.0, 600.0);
    shot.target = Some("local".into());
    shot.from = Some("opponent".into());
    shot.local_target = true;
    shot.observed_ball_velocity.as_mut().unwrap().x = -600.0;
    shot.approach_dot = Some(1.0);
    shot.conservative_tti_ms = Some(10.0);
    shot.physical_tti_ms = Some(10.0);
    let tuning = AutoSpamTuningSettings::default();
    assert!(pair.spacing_ready(&shot, Some(22.0), &tuning, 30.0, later));
    assert!(!pair.spacing_ready(&shot, Some(30.1), &tuning, 30.0, later));
    shot.observation_age_ms = Some(51.0);
    assert!(!pair.spacing_ready(&shot, Some(22.0), &tuning, 30.0, later));

}

#[test]
fn spacing_samples_ignore_duplicates_and_reset_on_replacement() {

    let now = Instant::now();
    let mut pair = CursorClash::default();
    pair.select(1, 11, Some(selected()));
    pair.sample_spacing(Some(6.0), now);
    pair.sample_spacing(Some(7.0), now + Duration::from_millis(50));
    assert_eq!(pair.separation_speed, 20.0);
    assert!(pair.separating);
    pair.sample_spacing(Some(7.0), now + Duration::from_millis(51));
    assert_eq!(pair.separation_speed, 20.0);
    pair.sample_spacing(Some(8.0), now + Duration::from_millis(100));
    assert_eq!(pair.separation_speed, 20.0);
    let mut replacement = selected();
    replacement.generation += 1;
    pair.select(1, 11, Some(replacement));
    assert!(pair.spacing_sample.is_none());
    assert_eq!(pair.separation_speed, 0.0);
    assert!(!pair.separating);
    for invalid in [None, Some(f32::NAN), Some(-1.0), Some(f32::INFINITY)] {

        pair.sample_spacing(invalid, now);
        assert!(pair.spacing_sample.is_none());

    }

}

#[test]
fn spacing_uses_physical_speed_and_the_actual_outbound_path() {

    let now = Instant::now();
    let tuning = AutoSpamTuningSettings::default();
    let mut pair = CursorClash::default();
    let mut target = selected();
    target.position = Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    target.sampled_at_ms = unix_ms();
    pair.select(1, 11, Some(target));
    let mut shot = spacing_ball(5.0, 600.0);
    shot.position = shot.relative_position;
    assert!(pair.spacing_ready(&shot, Some(20.0), &tuning, 30.0, now));
    shot.observed_ball_velocity = Some(Vec3 { x: 0.0, y: 600.0, z: 0.0 });
    assert!(!pair.spacing_ready(&shot, Some(20.0), &tuning, 30.0, now));
    shot.observed_ball_velocity.as_mut().unwrap().x = 50.0;
    shot.observed_ball_velocity.as_mut().unwrap().y = 0.0;
    shot.command_speed = Some(1_000.0);
    shot.command_velocity_valid = true;
    assert!(!pair.spacing_ready(&shot, Some(20.0), &tuning, 30.0, now));
    shot.observed_ball_velocity.as_mut().unwrap().x = 600.0;
    pair.selected.as_mut().unwrap().sampled_at_ms = unix_ms().saturating_sub(101);
    assert!(!pair.spacing_ready(&shot, Some(20.0), &tuning, 30.0, now));

}

#[test]
fn slow_outbound_curve_does_not_preclick_from_a_fast_command() {

    let now = Instant::now();
    let mut state = CursorClash::default();
    state.stage = CursorStage::Opponent;
    state.opponent_at = Some(now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(5.0);
    outgoing.required_lead_ms = Some(80.0);
    outgoing.command_speed = Some(500.0);
    outgoing.command_velocity_valid = true;
    outgoing.reported_velocity_valid = true;
    outgoing.observation_age_ms = Some(0.0);
    outgoing.curve_rejected = true;
    outgoing.observed_ball_velocity = Some(Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    let tuning = AutoSpamTuningSettings::default();
    assert!(!state.preclick(&outgoing, Some(1.0), &tuning, now));
    outgoing.observed_ball_velocity = Some(Vec3 { x: 300.0, y: 0.0, z: 0.0 });
    assert!(!state.preclick(&outgoing, Some(1.0), &tuning, now));
    outgoing.curve_rejected = false;
    assert!(state.preclick(&outgoing, Some(1.0), &tuning, now));
    outgoing.command_speed = Some(86.26907);
    outgoing.observed_ball_velocity = Some(Vec3 { x: -276.59677, y: -1.3491557, z: 26.625732 });
    assert!(!state.preclick(&outgoing, Some(3.050389), &tuning, now));

}

#[test]
fn outbound_preclick_uses_the_remaining_trip_inside_the_configured_range() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut target = selected();
    target.position = Some(Vec3 { x: 25.0, y: 0.0, z: 0.0 });
    target.sampled_at_ms = unix_ms();
    engine.set_cursor_target(1, 11, Some(target));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.rps = 410;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.cursor_spam(&mut ball("local"), Some(25.0), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.position = Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    outgoing.relative_position = outgoing.position;
    outgoing.distance = Some(1.0);
    outgoing.ball_radius = Some(1.0);
    outgoing.command_velocity = Some(Vec3 { x: 500.0, y: 0.0, z: 0.0 });
    outgoing.observed_ball_velocity = outgoing.command_velocity;
    outgoing.command_speed = Some(500.0);
    outgoing.speed = Some(500.0);
    outgoing.command_velocity_valid = true;
    outgoing.reported_velocity_valid = true;
    outgoing.observation_age_ms = Some(0.0);
    outgoing.required_lead_ms = Some(90.0);
    outgoing.curve_rejected = true;
    outgoing.approach_dot = Some(-1.0);
    assert!(!engine.cursor_spam(&mut outgoing, Some(25.0), &settings, now).ready);

    outgoing.position.as_mut().unwrap().x = 12.0;
    outgoing.relative_position = outgoing.position;
    outgoing.distance = Some(12.0);
    let at = now + Duration::from_millis(22);
    let decision = engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at);
    assert!(decision.ready && decision.preparry);
    assert_eq!(engine.state.cursor_clash_reason, "cursor_outbound_preclick");
    assert_eq!(engine.cursor_clash.outbound_preclick_position(
        &outgoing, Some(25.0), &settings.auto_spam.tuning, at,
    ), Some(Vec3 { x: 25.0, y: 0.0, z: 0.0 }));
    engine.cursor_clash.record_input(at, true);
    let continued = engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at + Duration::from_millis(3));
    assert!(continued.ready && continued.predictive_return);

    outgoing.command_velocity.as_mut().unwrap().x = -500.0;
    assert!(engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at + Duration::from_millis(4)).close_spam);
    outgoing.command_velocity.as_mut().unwrap().x = 500.0;
    outgoing.observation_age_ms = Some(36.0);
    assert!(engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at + Duration::from_millis(5)).close_spam);
    outgoing.observation_age_ms = Some(51.0);
    assert!(!engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at + Duration::from_millis(6)).ready);
    outgoing.observation_age_ms = Some(0.0);
    assert!(!engine.cursor_spam(&mut outgoing, Some(31.0), &settings, at + Duration::from_millis(7)).ready);

}

#[test]
fn submitted_outbound_keeps_only_fresh_physical_travel() {

    for case in 0..29 {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let mut target = selected();
        target.position = Some(Vec3 { x: 25.0, y: 0.0, z: 0.0 });
        target.sampled_at_ms = unix_ms();
        engine.set_cursor_target(1, 11, Some(target));
        let mut settings = AppSettings::default();
        settings.auto_spam.max_spam_distance = 30.0;
        engine.cursor_spam(&mut ball("local"), Some(25.0), &settings, now);
        let mut outgoing = spacing_ball(12.0, 500.0);
        outgoing.position = outgoing.relative_position;
        outgoing.ball_radius = Some(1.0);
        outgoing.command_velocity = outgoing.observed_ball_velocity;
        outgoing.command_velocity_valid = true;
        outgoing.command_speed = Some(500.0);
        outgoing.required_lead_ms = Some(90.0);
        outgoing.curve_rejected = true;
        outgoing.approach_dot = Some(-1.0);
        let at = now + Duration::from_millis(22);
        let armed = engine.cursor_spam(&mut outgoing, Some(25.0), &settings, at);
        assert!(armed.ready && armed.preparry, "setup case {case}");
        engine.cursor_clash.record_input(at, true);

        outgoing.command_velocity.as_mut().unwrap().x = -500.0;
        let mut opponent_distance = Some(25.0);
        match case {

            0 => {},
            1 => outgoing.observation_age_ms = Some(36.0),
            2 => outgoing.observation_age_ms = Some(51.0),
            3 => outgoing.observation_age_ms = None,
            4 => outgoing.observation_age_ms = Some(f32::NAN),
            5 => outgoing.reported_velocity_valid = false,
            6 => outgoing.observed_ball_velocity = None,
            7 => outgoing.observed_ball_velocity.as_mut().unwrap().x = -500.0,
            8 => outgoing.observed_ball_velocity = Some(Vec3 { x: 0.0, y: 500.0, z: 0.0 }),
            9 => outgoing.observed_ball_velocity.as_mut().unwrap().x = 5.0,
            10 => engine.cursor_clash.selected.as_mut().unwrap().sampled_at_ms = unix_ms().saturating_sub(101),
            11 => engine.cursor_clash.selected.as_mut().unwrap().position = None,
            12 => outgoing.position = None,
            13 => outgoing.from = Some("third".into()),
            14 => outgoing.target = Some("third".into()),
            15 => outgoing.local_alive = false,
            16 => outgoing.real_ball = false,
            17 => outgoing.snapshot_consistent = false,
            18 => opponent_distance = Some(31.0),
            19 => outgoing.ball_id = Some("replacement".into()),
            20 => {

                let mut replacement = engine.cursor_target().unwrap().clone();
                replacement.generation += 1;
                engine.set_cursor_target(1, 11, Some(replacement));

            },
            21 => engine.cursor_clash.preparry_sent = false,
            22 => engine.cursor_clash.preclick_position = None,
            23 => outgoing.observed_ball_velocity = Some(Vec3::default()),
            24 => opponent_distance = Some(f32::NAN),
            25 => outgoing.distance = Some(31.0),
            26 => outgoing.required_lead_ms = Some(0.0),
            27 => outgoing.slashes_fury_active = true,
            28 => outgoing.ability_takeover_active = true,
            _ => unreachable!(),

        }
        let decision = engine.cursor_spam(&mut outgoing, opponent_distance, &settings, at + Duration::from_millis(4));
        assert_eq!(decision.ready, case < 2, "case {case}: {}", decision.reason);
        assert!(!outgoing.curve_override, "case {case}");

    }

}

#[test]
fn outbound_preclick_uses_physical_departure_before_the_target_edge() {

    for case in 0..8 {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let mut target = selected();
        target.position = Some(Vec3 { x: -305.38748, y: 27.219166, z: -138.68181 });
        target.sampled_at_ms = unix_ms().saturating_sub(if case == 7 { 101 } else { 0 });
        engine.set_cursor_target(1, 11, Some(target));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.max_spam_distance = 30.0;
        engine.cursor_spam(&mut ball("local"), Some(12.0), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        engine.cursor_spam(&mut outgoing, Some(12.0), &settings, now);
        let mut current = ball("local");
        current.from = Some("opponent".into());
        current.pass_generation = 42;
        current.pass_phase = "outbound_proof".into();
        current.outbound_motion_seen = true;
        current.input_ack_state = "input_acknowledged".into();
        current.action_sequence = Some(36);
        current.input_receipt = Some(crate::services::input::InputReceipt {
            sequence: 36,
            requested: 1,
            sent: 1,
            started_at_ms: 1,
            completed_at_ms: 2,
            completed_at: Some(now),
            dispatch_ms: 1.0,
            permit_us: 0,
            ownership_us: 0,
            send_us: 1_000,
            partial: false,
        });
        current.position = Some(Vec3 { x: -302.3646, y: 25.617275, z: -137.10207 });
        current.relative_position = Some(Vec3 { x: 1.5387268, y: -1.6018906, z: -10.328125 });
        current.observed_ball_velocity = Some(Vec3 { x: -191.19028, y: 10.197878, z: -361.6168 });
        current.command_velocity = Some(Vec3 { x: -118.306854, y: 361.0637, z: -403.1851 });
        current.distance = Some(10.564275);
        current.ball_radius = Some(1.5);
        current.speed = Some(554.0);
        current.command_speed = Some(554.0);
        current.reported_velocity_valid = true;
        current.command_velocity_valid = true;
        current.observation_age_ms = Some(0.0);
        current.required_lead_ms = Some(84.54764);
        current.curve_rejected = true;
        match case {

            1 => current.input_ack_state = "input_unconfirmed".into(),
            2 => current.outbound_motion_seen = false,
            3 => current.input_receipt = None,
            4 => current.from = Some("unrelated".into()),
            5 => current.observation_age_ms = Some(36.0),
            6 => current.command_velocity = Some(Vec3 { x: 118.306854, y: -361.0637, z: 403.1851 }),
            _ => {}

        }
        let at = now + Duration::from_millis(200);
        let decision = engine.cursor_spam(&mut current, Some(12.0), &settings, at);
        assert_eq!(decision.ready, case == 0, "case {case}: {}", decision.reason);
        if case == 0 {

            assert!(decision.preparry && decision.predictive_return);
            assert_eq!(engine.state.cursor_clash_reason, "cursor_outbound_preclick");
            assert!(engine.cursor_clash.outbound_preclick_position(
                &current, Some(12.0), &settings.auto_spam.tuning, at,
            ).is_some());

        }
        assert_eq!(current.pass_generation, 42);

    }

}

#[test]
fn retained_cursor_target_requires_the_same_current_rally() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut target = selected();
    target.projected = false;
    engine.set_cursor_target(1, 11, Some(target));
    let mut incoming = ball("local");
    incoming.from = Some("opponent".into());
    incoming.observation_age_ms = Some(0.0);
    engine.cursor_spam(&mut incoming, Some(8.0), &AppSettings::default(), now);
    assert!(engine.cursor_target_in_rally(1, 11, &incoming));

    for case in 0..4 {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.observation_age_ms = Some(0.0);
        engine.cursor_spam(&mut outgoing, Some(8.0), &settings, now);
        assert!(engine.cursor_target_in_rally(1, 11, &outgoing));
        assert!(!engine.cursor_target_in_rally(2, 11, &outgoing));
        let mut retained = selected();
        retained.projected = false;
        engine.set_cursor_target(1, 11, Some(retained));
        match case {

            1 => outgoing.ball_id = Some("new_ball".into()),
            2 => outgoing.target = Some("third".into()),
            3 => outgoing.local_alive = false,
            _ => {}

        }
        engine.cursor_spam(&mut outgoing, Some(8.0), &settings, now);
        assert_eq!(engine.cursor_target().is_some(), case == 0);

    }

}

#[test]
fn self_curve_before_reaching_a_distant_opponent_does_not_preparry() {

    for (opponent, peak, from, expected) in [
        (27.647_459, 6.426_688, "local", false),
        (8.0, 6.426_688, "local", true),
        (27.647_459, 25.0, "local", true),
        (27.647_459, 6.426_688, "opponent", true),
    ] {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(opponent), &settings, now);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.distance = Some(6.426_688);
        outbound.reported_velocity_valid = true;
        outbound.observation_age_ms = Some(0.0);
        outbound.relative_position = Some(crate::shared::math::Vec3 { x: 6.426_688, y: 0.0, z: 0.0 });
        outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
        engine.cursor_spam(&mut outbound, Some(opponent), &settings, now);
        let mut returning = outbound;
        returning.from = Some(from.into());
        returning.distance = Some(3.590_735);
        returning.relative_position.as_mut().unwrap().x = 3.590_735;
        returning.observed_ball_velocity.as_mut().unwrap().x = -60.0;
        returning.outbound_peak_distance = Some(peak);
        returning.approach_dot = Some(0.83);
        returning.conservative_tti_ms = Some(0.0);
        returning.physical_tti_ms = Some(0.0);
        returning.required_lead_ms = Some(70.0);
        returning.current_contact = true;
        let decision = engine.cursor_spam(&mut returning, Some(opponent), &settings, now + Duration::from_millis(100));
        assert_eq!(decision.preparry, expected, "opponent={opponent}, peak={peak}, from={from}");
        assert_eq!(decision.ready, expected);

    }

}

#[test]
fn measured_return_does_not_wait_for_the_smoothed_direction() {

    for age in [0.0, 80.0] {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        settings.auto_spam.max_spam_distance = 30.0;
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(21.285069), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        engine.cursor_spam(&mut outgoing, Some(21.285069), &settings, now);
        let mut incoming = ball("local");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(14.471913);
        incoming.observation_age_ms = Some(0.0);
        incoming.relative_position = Some(crate::shared::math::Vec3 { x: 14.445068, y: -0.27417755, z: 0.83730316 });
        incoming.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -225.77808, y: 9.676633, z: 12.385328 });
        incoming.reported_velocity_valid = true;
        incoming.speed = Some(598.8843);
        incoming.approach_dot = Some(-0.95632374);
        incoming.closing_speed = Some(0.0);
        incoming.curve_dot = Some(0.99337924);
        incoming.curve_sample_age_ms = Some(age);
        incoming.physical_tti_ms = Some(44.938854);
        incoming.conservative_tti_ms = Some(44.938854);
        incoming.required_lead_ms = Some(86.53725);
        let decision = engine.cursor_spam(&mut incoming, Some(21.285069), &settings, now);
        assert_eq!(decision.ready, age == 0.0, "{}", decision.reason);
        assert_eq!(decision.clash_ready, age == 0.0);

    }

}

#[test]
fn selected_opponent_return_recovers_after_a_target_switch() {

    let now = Instant::now();
    for from in ["opponent", "previous_opponent", "local"] {

        let mut engine = CombatEngine::default();
        let mut previous = selected();
        previous.name = "previous_opponent".into();
        previous.character_address = 33;
        engine.set_cursor_target(1, 11, Some(previous));
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut incoming = ball("opponent");
        incoming.from = Some(from.into());
        incoming.distance = Some(12.0);
        incoming.reported_velocity_valid = true;
        incoming.observation_age_ms = Some(0.0);
        incoming.relative_position = Some(crate::shared::math::Vec3 { x: 12.0, y: 0.0, z: 0.0 });
        incoming.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -300.0, y: 0.0, z: 0.0 });
        incoming.player_velocity = Some(crate::shared::math::Vec3::default());
        incoming.approach_dot = Some(1.0);
        incoming.closing_speed = Some(300.0);
        incoming.speed = Some(300.0);
        incoming.conservative_tti_ms = Some(20.0);
        incoming.required_lead_ms = Some(70.0);
        incoming.predicted_miss = Some(0.0);
        let result = engine.cursor_spam(&mut incoming, Some(10.0), &AppSettings::default(), now);
        assert_eq!(
            result.ready,
            from == "opponent",
            "from={from}: {}",
            result.reason
        );
        assert_eq!(result.predictive_return, from == "opponent");

    }

}

#[test]
fn physical_return_requires_a_fresh_sample() {

    for age in [
        None,
        Some(-1.0),
        Some(0.0),
        Some(50.0),
        Some(51.0),
        Some(f32::NAN),
        Some(f32::INFINITY),
    ] {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut incoming = ball("opponent");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(12.0);
        incoming.relative_position = Some(Vec3 { x: 12.0, y: 0.0, z: 0.0 });
        incoming.observed_ball_velocity = Some(Vec3 { x: -300.0, y: 0.0, z: 0.0 });
        incoming.reported_velocity_valid = true;
        incoming.observation_age_ms = age;
        incoming.speed = Some(300.0);
        incoming.approach_dot = Some(1.0);
        incoming.conservative_tti_ms = Some(20.0);
        incoming.physical_tti_ms = Some(20.0);
        incoming.required_lead_ms = Some(70.0);
        let decision = engine.cursor_spam(&mut incoming, Some(10.0), &AppSettings::default(), now);
        let fresh = age.is_some_and(|age| (0.0..=50.0).contains(&age));
        assert_eq!(decision.ready, fresh, "age={age:?}: {}", decision.reason);

    }

}

#[test]
fn fast_close_pair_keeps_a_bounded_pulse_window_through_curve_samples() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    let mut target = selected();
    target.position = Some(Vec3 { x: 4.0, y: 0.0, z: 0.0 });
    target.sampled_at_ms = unix_ms();
    engine.set_cursor_target(1, 11, Some(target));
    engine.cursor_spam(&mut ball("local"), Some(4.0), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(3.0);
    outgoing.position = Some(Vec3 { x: 3.0, y: 0.0, z: 0.0 });
    outgoing.relative_position = outgoing.position;
    outgoing.ball_radius = Some(1.0);
    outgoing.speed = Some(600.0);
    outgoing.observed_ball_velocity = Some(Vec3 { x: 600.0, y: 0.0, z: 0.0 });
    outgoing.reported_velocity_valid = true;
    outgoing.observation_age_ms = Some(0.0);
    outgoing.command_speed = Some(600.0);
    outgoing.command_velocity = outgoing.observed_ball_velocity;
    outgoing.command_velocity_valid = true;
    outgoing.required_lead_ms = Some(70.0);
    outgoing.curve_rejected = true;
    outgoing.curve_dot = Some(-1.0);
    let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, now);
    assert!(decision.ready, "{}", decision.reason);
    assert!(
        !outgoing.curve_override,
        "close spam must not unlock ordinary parry"
    );

    for (distance, speed, fury) in [(20.0, 600.0, false), (3.0, 50.0, false), (3.0, 600.0, true)] {

        let mut rejected = outgoing.clone();
        rejected.distance = Some(distance);
        rejected.position.as_mut().unwrap().x = distance;
        rejected.relative_position = rejected.position;
        rejected.speed = Some(speed);
        rejected.observed_ball_velocity.as_mut().unwrap().x = speed;
        rejected.command_velocity = rejected.observed_ball_velocity;
        rejected.command_speed = Some(speed);
        rejected.slashes_fury_active = fury;
        let decision = engine.cursor_spam(&mut rejected, Some(4.0), &settings, now + Duration::from_millis(1));
        assert!(
            !decision.ready,
            "distance={distance}, speed={speed}, fury={fury}"
        );

    }
    let expired = engine.cursor_spam(
        &mut outgoing,
        Some(4.0),
        &settings,
        now + Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms) + 1),
    );
    assert!(!expired.ready);

}

#[test]
fn submitted_close_exchange_keeps_spam_through_slow_curve() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    engine.cursor_spam(&mut ball("local"), Some(0.000_055), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(7.860_109);
    outgoing.reported_velocity_valid = true;
    outgoing.speed = Some(83.195_98);
    outgoing.observation_age_ms = Some(3.535_8);
    engine.cursor_clash.observe(&outgoing, now, Duration::from_millis(120));
    engine.cursor_clash.force_predicted("ball");
    engine.cursor_clash.record_input(now, false);
    assert!(engine.cursor_spam(&mut outgoing, Some(0.000_055), &settings, now).ready);
    outgoing.curve_rejected = true;
    outgoing.block_cooldown_known = true;
    outgoing.block_cooldown_active = true;
    for (elapsed, distance, speed) in [(31, 8.501_775, 50.811_028), (184, 14.504_246, 43.147_774)] {

        outgoing.distance = Some(distance);
        outgoing.speed = Some(speed);
        outgoing.observation_age_ms = Some(8.780_3);
        let decision =
            engine.cursor_spam(&mut outgoing, Some(0.000_055), &settings, now + Duration::from_millis(elapsed));
        assert!(decision.ready, "{}", decision.reason);
        assert!(!outgoing.curve_override);

    }
    outgoing.observation_age_ms = Some(51.0);
    assert!(!engine.cursor_spam(
        &mut outgoing, Some(0.000_055), &settings, now + Duration::from_millis(200),
    ).ready);
    outgoing.observation_age_ms = Some(0.0);
    outgoing.target = Some("third_player".into());
    assert!(!engine.cursor_spam(
        &mut outgoing, Some(0.000_055), &settings, now + Duration::from_millis(210),
    ).ready);

}

#[test]
fn close_spam_releases_a_slow_curve_after_the_same_pair_separates() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.set_cursor_target(1, 11, Some(selected()));
    engine.cursor_spam(&mut ball("local"), Some(0.000_055), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(3.544);
    outgoing.reported_velocity_valid = true;
    outgoing.speed = Some(120.328_926);
    outgoing.observation_age_ms = Some(0.0);
    engine.cursor_clash.observe(&outgoing, now, Duration::from_millis(120));
    assert!(!engine.cursor_clash.close_spam(
        &outgoing, Some(26.660_833), &settings.auto_spam.tuning, 30.0, now,
    ));
    engine.cursor_clash.force_predicted("ball");
    engine.cursor_clash.record_input(now, false);
    assert!(engine.cursor_spam(&mut outgoing, Some(0.000_055), &settings, now).ready);
    let mut incoming = outgoing.clone();
    incoming.target = Some("local".into());
    incoming.from = Some("opponent".into());
    incoming.local_target = true;
    engine.cursor_spam(&mut incoming, Some(26.660_833), &settings, now + Duration::from_millis(20));

    outgoing.distance = Some(20.498_617);
    outgoing.speed = Some(49.998_043);
    outgoing.curve_rejected = true;
    outgoing.block_cooldown_known = true;
    outgoing.block_cooldown_active = true;
    let decision = engine.cursor_spam(&mut outgoing, Some(26.660_833), &settings, now + Duration::from_millis(30));
    assert!(!decision.ready, "{}", decision.reason);
    assert!(!decision.close_spam);
    assert_eq!(decision.reason, "cursor_spacing_hold");
    assert_eq!(engine.cursor_target().unwrap().name, "opponent");
    assert!(!outgoing.curve_override);
    assert!(!engine.cursor_spam(
        &mut outgoing, Some(30.1), &settings, now + Duration::from_millis(31),
    ).ready);
    outgoing.distance = Some(settings.auto_spam.max_spam_distance + 1.0);
    assert!(!engine.cursor_spam(
        &mut outgoing, Some(0.000_055), &settings, now + Duration::from_millis(35),
    ).ready);
    outgoing.distance = Some(20.498_617);
    outgoing.target = Some("third_player".into());
    assert!(!engine.cursor_spam(
        &mut outgoing, Some(0.000_055), &settings, now + Duration::from_millis(40),
    ).ready);
    assert!(engine.cursor_clash.last_input_at.is_none());

}

#[test]
fn far_outbound_ball_does_not_preclick_just_because_opponent_is_touching() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    engine.cursor_spam(&mut ball("local"), Some(0.48), &settings, now);
    let mut outbound = ball("opponent");
    outbound.from = Some("local".into());
    outbound.distance = Some(19.88);
    outbound.command_speed = Some(73.0);
    outbound.command_velocity_valid = true;
    outbound.required_lead_ms = Some(71.0);
    let decision = engine.cursor_spam(&mut outbound, Some(0.48), &settings, now + Duration::from_millis(1));
    assert!(!decision.ready, "{}", decision.reason);
    assert!(!decision.predictive_return);

}

#[test]
fn refine_curve_rejection_stops_close_spam_without_losing_the_pair() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut local = ball("local");
    local.distance = Some(6.0);
    engine.cursor_spam(&mut local, Some(5.0), &settings, now);
    let mut outbound = ball("opponent");
    outbound.from = Some("local".into());
    outbound.distance = Some(6.0);
    outbound.curve_rejected = true;
    outbound.curve_dot = Some(-0.89);
    let held = engine.cursor_spam(&mut outbound, Some(5.0), &settings, now + Duration::from_millis(10));
    assert!(!held.ready);
    assert!(!held.predictive_return);
    assert_eq!(held.reason, "cursor_curve_hold");
    assert_eq!(engine.cursor_target().unwrap().name, "opponent");
    outbound.curve_rejected = false;
    let recovered = engine.cursor_spam(&mut outbound, Some(5.0), &settings, now + Duration::from_millis(20));
    assert!(recovered.ready);

}

#[test]
fn cursor_spam_respects_dot_protection_without_losing_target_checks() {

    for enabled in [true, false] {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        settings.auto_parry.dot_protection = enabled;
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut local = ball("local");
        local.distance = Some(6.0);
        engine.cursor_spam(&mut local, Some(5.0), &settings, now);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.distance = Some(6.0);
        outbound.curve_rejected = true;
        outbound.curve_dot = Some(-0.89);
        let decision = engine.cursor_spam(&mut outbound, Some(5.0), &settings, now + Duration::from_millis(10));
        assert_eq!(
            decision.ready, !enabled,
            "enabled={enabled}: {}",
            decision.reason
        );
        outbound.target = Some("third_player".into());
        let unrelated = engine.cursor_spam(&mut outbound, Some(5.0), &settings, now + Duration::from_millis(20));
        assert!(!unrelated.ready);

    }

}

#[test]
fn refine_confirmed_close_return_can_resume_spam_during_a_curve_hold() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    engine.cursor_spam(&mut ball("local"), Some(10.0), &settings, now);
    let mut shot = ball("opponent");
    shot.from = Some("local".into());
    shot.distance = Some(12.0);
    shot.reported_velocity_valid = true;
    shot.observation_age_ms = Some(0.0);
    shot.relative_position = Some(crate::shared::math::Vec3 { x: 12.0, y: 0.0, z: 0.0 });
    shot.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 100.0, y: 0.0, z: 0.0 });
    shot.player_velocity = Some(crate::shared::math::Vec3::default());
    shot.curve_rejected = true;
    assert!(
        !engine
            .cursor_spam(
                &mut shot,
                Some(10.0),
                &settings,
                now + Duration::from_millis(4)
            )
            .ready
    );
    shot.observed_ball_velocity.as_mut().unwrap().x = -300.0;
    shot.approach_dot = Some(1.0);
    shot.conservative_tti_ms = Some(20.0);
    shot.required_lead_ms = Some(70.0);
    shot.predicted_miss = Some(0.0);
    let returned = engine.cursor_spam(&mut shot, Some(10.0), &settings, now + Duration::from_millis(16));
    assert!(returned.ready, "{}", returned.reason);
    assert!(returned.predictive_return);
    assert!(shot.curve_override);
    shot.curve_override = false;
    shot.observed_ball_velocity.as_mut().unwrap().x = 20.0;
    shot.player_velocity.as_mut().unwrap().x = 100.0;
    let chasing = engine.cursor_spam(&mut shot, Some(10.0), &settings, now + Duration::from_millis(20));
    assert!(
        !chasing.ready,
        "player pursuit must not manufacture a physical return"
    );

}

#[test]
fn refine_new_opponent_recognizes_a_verified_local_departure() {

    let now = Instant::now();
    for origin in ["local", "third"] {

        let mut pair = CursorClash::default();
        pair.select(1, 11, Some(selected()));
        let mut outbound = ball("opponent");
        outbound.from = Some(origin.into());
        outbound.reported_velocity_valid = true;
        outbound.relative_position = Some(crate::shared::math::Vec3 { x: 8.0, y: 0.0, z: 0.0 });
        outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 300.0, y: 0.0, z: 0.0 });
        let reason = pair.observe(&outbound, now, Duration::from_millis(120));
        assert_eq!(
            reason,
            if origin == "local" {
                "cursor_opponent_turn"
            } else {
                "cursor_target_mismatch"
            }
        );
        assert_eq!(
            pair.turn_generation(),
            if origin == "local" { Some(1) } else { None }
        );

    }

}

#[test]
fn requires_observed_reciprocal_pair() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));
    assert_eq!(
        pair.observe(&ball("opponent"), now, window),
        "cursor_target_mismatch"
    );
    assert_eq!(
        pair.observe(&ball("local"), now, window),
        "cursor_waiting_for_opponent"
    );
    assert_eq!(
        pair.observe(&ball("opponent"), now + Duration::from_millis(10), window,),
        "cursor_opponent_turn"
    );
    assert_eq!(
        pair.observe(&ball("local"), now + Duration::from_millis(20), window,),
        "cursor_return"
    );
    assert_eq!(
        pair.observe(&ball("third"), now, window),
        "cursor_target_mismatch"
    );
    assert_eq!(
        pair.observe(&ball("local"), now, window),
        "cursor_waiting_for_opponent"
    );

}

#[test]
fn a_slow_normal_return_keeps_the_pair_without_opening_spam() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));

    pair.observe(&ball("local"), now, window);
    pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);
    assert_eq!(
        pair.observe(&ball("local"), now + Duration::from_millis(131), window,),
        "cursor_return"
    );
    assert_eq!(
        pair.observe(&ball("local"), now + Duration::from_millis(140), window,),
        "cursor_return"
    );

}

#[test]
fn physical_return_opens_preparry_before_the_target_attribute_changes() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));

    pair.observe(&ball("local"), now, window);
    let mut outbound = ball("opponent");
    outbound.from = Some("local".into());
    outbound.pass_phase = "outbound_proof".into();
    outbound.reported_velocity_valid = true;
    outbound.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 300.0, y: 0.0, z: 0.0 });
    outbound.closing_speed = Some(-300.0);
    assert_eq!(
        pair.observe(&outbound, now + Duration::from_millis(10), window),
        "cursor_opponent_turn"
    );

    let mut returning = outbound;
    returning.pass_phase = "armed".into();
    returning.observed_ball_velocity.as_mut().unwrap().x = -1_000.0;
    returning.closing_speed = Some(1_000.0);
    returning.stable_speed = Some(1_000.0);
    returning.approach_dot = Some(1.0);
    returning.swept_contact = true;
    returning.predicted_miss = Some(0.0);
    returning.conservative_tti_ms = Some(50.0);
    returning.required_lead_ms = Some(36.0);

    assert_eq!(
        pair.observe(&returning, now + Duration::from_millis(20), window),
        "cursor_predictive_return"
    );
    assert_eq!(
        pair.return_deadline_ms(now + Duration::from_millis(20)),
        Some(14.0)
    );

}

#[test]
fn selected_opponent_can_prove_the_return_but_a_third_player_cannot() {

    let now = Instant::now();
    let window = Duration::from_millis(120);
    for (from, expected) in [("opponent", "cursor_predictive_return"), ("third", "cursor_opponent_turn")] {

        let mut pair = CursorClash::default();
        pair.select(1, 11, Some(selected()));
        pair.observe(&ball("local"), now, window);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.reported_velocity_valid = true;
        outbound.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
        outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 300.0, y: 0.0, z: 0.0 });
        pair.observe(&outbound, now + Duration::from_millis(10), window);

        let mut returning = outbound;
        returning.from = Some(from.into());
        returning.observed_ball_velocity.as_mut().unwrap().x = -1_000.0;
        returning.approach_dot = Some(1.0);
        returning.physical_tti_ms = Some(24.0);
        returning.conservative_tti_ms = Some(24.0);
        returning.required_lead_ms = Some(36.0);
        assert_eq!(
            pair.observe(&returning, now + Duration::from_millis(20), window),
            expected
        );

    }

}

#[test]
fn a_far_selected_opponent_keeps_the_pair_until_the_ball_returns() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));

    pair.observe(&ball("local"), now, window);
    pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);

    assert_eq!(
        pair.observe(&ball("local"), now + Duration::from_millis(500), window),
        "cursor_return"
    );

}

#[test]
fn a_completed_clash_opens_a_fresh_opponent_turn() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));

    pair.observe(&ball("local"), now, window);
    pair.observe(&ball("opponent"), now + Duration::from_millis(10), window);
    let incoming = ball("local");
    pair.observe(&incoming, now + Duration::from_millis(20), window);
    pair.record_input(now + Duration::from_millis(20), false);
    assert!(pair.turn_handled(&incoming));

    assert_eq!(
        pair.observe(&ball("opponent"), now + Duration::from_millis(30), window),
        "cursor_opponent_turn"
    );
    assert_eq!(pair.turn_generation(), Some(2));
    assert!(!pair.preparry_sent());

}

#[test]
fn inconsistent_sample_respawn_and_ball_change_break_pair() {

    for cause in 0..4 {

        let mut pair = CursorClash::default();
        let now = Instant::now();
        let window = Duration::from_millis(120);
        pair.select(1, 11, Some(selected()));
        pair.observe(&ball("local"), now, window);
        pair.observe(&ball("opponent"), now, window);
        let mut incoming = ball("local");
        match cause {

            0 => {

                let mut transient = ball("opponent");
                transient.snapshot_consistent = false;
                pair.observe(&transient, now, window);

            }
            1 => {
                pair.select(1, 12, Some(selected()));
            }
            2 => {

                let mut target = selected();
                target.character_address += 1;
                pair.select(1, 11, Some(target));

            }
            _ => incoming.ball_id = Some("replacement".into()),

        }
        assert_eq!(
            pair.observe(&incoming, now, window),
            "cursor_waiting_for_opponent"
        );

    }

}

#[test]
fn cooldown_reset_cannot_complete_or_manufacture_a_cursor_clash() {

    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let settings = AppSettings::default();
    let mut incoming = ball("local");
    incoming.stable_speed = Some(1000.0);
    incoming.closing_speed = Some(1000.0);
    incoming.time_to_impact_ms = Some(15.0);
    incoming.pass_phase = "armed".into();
    incoming.block_cooldown_known = true;
    incoming.block_cooldown_component = Some(-0.4);
    let now = Instant::now();
    assert!(
        !engine
            .cursor_spam(&mut incoming, Some(8.0), &settings, now)
            .ready
    );
    incoming.block_cooldown_component = Some(0.5);
    assert!(
        !engine
            .cursor_spam(&mut incoming, Some(8.0), &settings, now)
            .ready
    );
    let mut opponent = ball("opponent");
    engine.cursor_spam(&mut opponent, Some(8.0), &settings, now + Duration::from_millis(10));
    assert!(
        engine
            .cursor_spam(
                &mut incoming,
                Some(8.0),
                &settings,
                now + Duration::from_millis(20)
            )
            .ready
    );
    incoming.block_cooldown_active = true;
    incoming.block_cooldown_component = Some(-0.4);
    assert!(
        engine
            .cursor_spam(
                &mut incoming,
                Some(8.0),
                &settings,
                now + Duration::from_millis(30)
            )
            .ready
    );
    incoming.block_cooldown_active = false;
    incoming.block_cooldown_component = Some(0.5);
    assert!(
        engine
            .cursor_spam(
                &mut incoming,
                Some(8.0),
                &settings,
                now + Duration::from_millis(40)
            )
            .ready
    );
    incoming.pulse_active = true;
    assert!(
        !engine
            .cursor_spam(
                &mut incoming,
                Some(8.0),
                &settings,
                now + Duration::from_millis(50)
            )
            .ready
    );

}

#[test]
fn fury_release_preclick_requires_a_physical_return() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    let activity = CombatActivity { auto_spam: true, ..Default::default() };
    let guards = CombatGuards::default();
    engine.spam_decision(1, &mut ball("local"), Some(2.0), &settings, activity, guards, false, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.slashes_fury_counter = Some(35);
    outgoing.distance = Some(2.0);
    outgoing.command_speed = Some(300.0);
    outgoing.command_velocity_valid = true;
    outgoing.required_lead_ms = Some(70.0);
    assert!(!engine.slashes_fury.observe(true, true, &outgoing, now));
    outgoing.slashes_fury_active = engine.slashes_fury.blocks_auto_parry();
    assert!(outgoing.slashes_fury_active);
    let decision = engine.spam_decision(1, &mut outgoing, Some(2.0), &settings, activity, guards, false, now);
    assert!(!decision.ready);
    assert_eq!(decision.reason, "slashes_fury_hold");
    assert!(outgoing.slashes_fury_active);
    assert!(engine.slashes_fury.blocks_normal_spam());
    outgoing.reported_velocity_valid = true;
    outgoing.relative_position = Some(crate::shared::math::Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    outgoing.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -1_000.0, y: 0.0, z: 0.0 });
    outgoing.player_velocity = Some(crate::shared::math::Vec3::default());
    outgoing.approach_dot = Some(1.0);
    outgoing.conservative_tti_ms = Some(10.0);
    outgoing.predicted_miss = Some(0.0);
    let decision = engine.spam_decision(
        1,
        &mut outgoing,
        Some(2.0),
        &settings,
        activity,
        guards,
        false,
        now + Duration::from_millis(4),
    );
    assert!(decision.ready, "{}", decision.reason);
    assert!(!outgoing.slashes_fury_active);
    assert!(!engine.slashes_fury.blocks_normal_spam());
    assert!(auto_spam_guard(&outgoing, guards.auto_spam).is_none());

}

#[test]
fn close_cursor_preclick_does_not_wait_for_inbound_motion() {

    let now = Instant::now();
    for case in 0..8 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        let activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(2.0);
        outgoing.command_speed = Some(300.0);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(70.0);
        let mut opponent_distance = Some(2.0);
        match case {

            1 => opponent_distance = Some(60.0),
            2 => settings.auto_spam.max_spam_distance = 1.0,
            3 => outgoing.from = Some("unrelated".into()),
            4 => outgoing.command_speed = Some(5.0),
            5 => outgoing.snapshot_consistent = false,
            6 => settings.auto_spam.tuning.clash_latch_ms = 0,
            7 => settings.auto_spam.tuning.clash_latch_ms = 5,
            _ => {}

        }
        engine.spam_decision(1, &mut ball("local"), opponent_distance, &settings, activity, guards, false, now);
        // the target edge arrived before its origin, so use the motion fallback.
        engine.cursor_clash.observe(&ball("opponent"), now, Duration::from_millis(120));
        let decision =
            engine.spam_decision(1, &mut outgoing, opponent_distance, &settings, activity, guards, false, now);
        assert_eq!(
            decision.ready,
            case == 0,
            "case {case}: {}",
            decision.reason
        );
        if case == 0 {

            assert!(decision.predictive_return);
            assert_eq!(engine.cursor_clash.return_deadline_ms(now), Some(0.0));
            assert!(engine.cursor_clash.preclick_pending());
            engine.cursor_clash.record_input(now, true);
            assert!(!engine.cursor_clash.preclick_pending());
            let repeated = engine.spam_decision(
                1,
                &mut outgoing,
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now + Duration::from_millis(1),
            );
            assert!(repeated.ready);
            assert_eq!(repeated.reason, "cursor_close_spam");
            assert!(!engine.cursor_clash.preparry_pending());

        }

    }

}

#[test]
fn close_target_handoff_starts_spam_when_reported_direction_lags() {

    let now = Instant::now();
    for case in 0..14 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        engine.cursor_spam(&mut ball("local"), Some(10.0), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(12.0);
        engine.cursor_spam(&mut outgoing, Some(10.0), &settings, now);
        let mut incoming = ball("local");
        engine.cursor_spam(&mut incoming, Some(8.719878), &settings, now + Duration::from_millis(37));
        incoming.from = Some("opponent".into());
        incoming.pass_phase = "committed".into();
        incoming.distance = Some(4.5416226);
        incoming.speed = Some(47.75382);
        incoming.conservative_tti_ms = Some(64.0);
        incoming.observation_age_ms = Some(0.0);
        incoming.current_contact = true;
        incoming.curve_rejected = true;
        incoming.approach_dot = Some(-0.1);
        incoming.command_velocity_valid = true;
        incoming.relative_position = Some(crate::shared::math::Vec3 { x: 4.5416226, y: 0.0, z: 0.0 });
        incoming.command_velocity = Some(crate::shared::math::Vec3 { x: -47.75382, y: 0.0, z: 0.0 });
        if case >= 10 {

            incoming.current_contact = false;
            incoming.distance = Some(13.881864);
            incoming.speed = Some(475.20804);
            incoming.conservative_tti_ms = Some(24.66605);
            incoming.relative_position = Some(Vec3 { x: 3.0104065, y: -1.6453285, z: -13.451263 });
            incoming.command_velocity = Some(Vec3 { x: -283.9014, y: 62.879833, z: 375.85742 });
            incoming.observed_ball_velocity = Some(Vec3 { x: -104.186905, y: 17.1692, z: 130.08461 });
            incoming.reported_velocity_valid = true;

        }
        let mut opponent_distance = Some(8.719878);
        match case {

            1 => incoming.command_velocity = None,
            2 => {
                incoming.command_velocity = Some(crate::shared::math::Vec3 {
                    x: 80.0,
                    y: 0.0,
                    z: 0.0,
                })
            }
            3 => incoming.current_contact = false,
            4 => incoming.distance = Some(8.1),
            5 => incoming.observation_age_ms = Some(51.0),
            6 => incoming.from = None,
            7 => incoming.from = Some("unrelated".into()),
            8 => opponent_distance = Some(15.1),
            9 => settings.auto_spam.max_spam_distance = 8.0,
            11 => incoming.observed_ball_velocity = Some(Vec3 { x: 104.186905, y: -17.1692, z: -130.08461 }),
            12 => incoming.conservative_tti_ms = Some(70.1),
            13 => incoming.distance = Some(15.1),
            _ => {}

        }
        let decision = engine.cursor_spam(&mut incoming, opponent_distance, &settings, now + Duration::from_millis(39));
        assert_eq!(
            decision.ready,
            case == 0 || case == 10,
            "case {case}: {}",
            decision.reason
        );
        assert_eq!(decision.close_spam, case == 0 || case == 10);
        assert!(!decision.predictive_return);

    }

}

#[test]
fn close_spam_stops_when_its_pair_or_configured_window_is_lost() {

    let now = Instant::now();
    for case in 0..17 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let mut activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        let mut opponent = Some(7.658869);
        engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
        let mut current = ball("opponent");
        current.from = Some("local".into());
        current.distance = Some(2.7880116);
        current.command_speed = Some(425.29922);
        current.command_velocity_valid = true;
        current.required_lead_ms = Some(71.0);
        assert!(
            engine
                .cursor_spam(&mut current, opponent, &settings, now)
                .ready
        );
        engine.cursor_clash.record_input(now, true);
        let mut at = now + Duration::from_millis(35);
        match case {

            1 => opponent = Some(8.1),
            2 => current.distance = Some(30.1),
            3 => current.target = Some("unrelated".into()),
            4 => current.from = Some("unrelated".into()),
            5 => current.snapshot_consistent = false,
            6 => current.local_alive = false,
            7 => current.ball_id = Some("replacement".into()),
            8 => current.observation_age_ms = Some(101.0),
            9 => current.pulse_active = true,
            10 => at = now + Duration::from_millis(121),
            11 => settings.auto_spam.tuning.contact_rescue_distance = 7.0,
            12 => settings.auto_spam.tuning.clash_latch_ms = 30,
            13 => settings.auto_spam.max_spam_distance = 2.0,
            14 => activity.auto_spam = false,
            15 => opponent = None,
            16 => {

                let mut replacement = selected();
                replacement.character_address += 1;
                engine.set_cursor_target(1, 11, Some(replacement));

            }
            _ => {}

        }
        let decision = engine.spam_decision(1, &mut current, opponent, &settings, activity, guards, false, at);
        assert_eq!(
            decision.ready,
            case == 0,
            "case {case}: {}",
            decision.reason
        );

    }

}

#[test]
fn close_handoff_starts_spam_before_the_slow_command_estimate() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    let opponent = Some(3.6857345);
    engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(4.4436655);
    outgoing.command_speed = Some(61.342);
    outgoing.command_velocity_valid = true;
    outgoing.required_lead_ms = Some(119.3962);
    let decision = engine.cursor_spam(&mut outgoing, opponent, &settings, now);
    assert!(decision.ready, "{}", decision.reason);
    assert!(engine.cursor_clash.preclick_pending());
    assert!(engine.cursor_clash.close_spam(
        &outgoing,
        opponent,
        &settings.auto_spam.tuning,
        30.0,
        now
    ));

}

#[test]
fn missing_velocity_outbound_does_not_start_spam() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    settings.auto_spam.tuning.contact_rescue_window_ms = 40;
    settings.auto_spam.tuning.clash_latch_ms = 120;
    engine.cursor_spam(&mut ball("local"), Some(4.0), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(10.0);
    outgoing.observation_age_ms = Some(0.0);
    let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, now);
    assert!(!decision.ready);
    assert!(!engine.cursor_clash.preparry_pending());

    for elapsed in [41, 80, 120] {

        let at = now + Duration::from_millis(elapsed);
        let decision = engine.cursor_spam(&mut outgoing, Some(4.0), &settings, at);
        assert!(!decision.ready, "at {elapsed}: {}", decision.reason);

    }
    assert!(
        !engine
            .cursor_spam(
                &mut outgoing,
                Some(4.0),
                &settings,
                now + Duration::from_millis(121),
            )
            .ready
    );

}

#[test]
fn close_return_can_start_spam_without_an_earlier_preparry() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.cursor_spam(&mut ball("local"), Some(0.3522587), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(33.061962);
    assert!(
        !engine
            .cursor_spam(&mut outgoing, Some(0.3522587), &settings, now)
            .ready
    );
    let mut incoming = ball("local");
    incoming.from = Some("opponent".into());
    incoming.distance = Some(29.60719);
    incoming.pass_phase = "outbound_proof".into();
    incoming.outbound_motion_seen = true;
    let at = now + Duration::from_millis(38);
    let decision = engine.cursor_spam(&mut incoming, Some(0.3522587), &settings, at);
    assert!(decision.ready, "{}", decision.reason);
    assert_eq!(decision.reason, "cursor_close_spam");
    assert!(!engine.cursor_clash.preparry_sent());

}

#[test]
fn first_close_return_prepares_before_spam_even_with_standalone_preparry_disabled() {

    let now = Instant::now();
    let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_parry.preparry_enabled = false;
    settings.auto_spam.rps = 100;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    let opponent = Some(0.3522587);
    engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(33.061962);
    engine.cursor_spam(&mut outgoing, opponent, &settings, now);
    let mut incoming = ball("local");
    incoming.from = Some("opponent".into());
    incoming.distance = Some(29.60719);
    incoming.pass_phase = "outbound_proof".into();
    incoming.outbound_motion_seen = true;
    let at = now + Duration::from_millis(38);
    let decision = engine.cursor_spam(&mut incoming, opponent, &settings, at);
    assert!(decision.ready, "{}", decision.reason);
    assert!(!engine.cursor_clash.preparry_pending());
    assert!(engine.cursor_clash.first_clash());
    engine.auto_spam.rate = 100;
    engine.auto_spam.last_tick = Some(at);
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let sent = engine.dispatch_cps_spam(incoming, &settings, activity, at, Duration::from_millis(500));
    assert_eq!(sent.decision, "cursor_preparry");
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    assert!(engine.cursor_clash.preparry_sent());
    assert!(!engine.cursor_clash.first_clash());

}

#[test]
fn contact_handoff_requires_a_fresh_pair_inside_user_limits() {

    let now = Instant::now();
    for case in 0..16 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            ..Default::default()
        };
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let mut activity = CombatActivity { auto_spam: true, ..Default::default() };
        let mut opponent = Some(0.35);
        let mut incoming = ball("local");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(29.6);
        if case != 1 {

            engine.cursor_clash.observe(&ball("local"), now, Duration::from_millis(120));
            engine.cursor_clash.observe(&ball("opponent"), now, Duration::from_millis(120));

        }
        match case {

            2 => incoming.from = Some("third".into()),
            3 => incoming.target = Some("third".into()),
            4 => opponent = Some(8.1),
            5 => incoming.distance = Some(30.1),
            6 => incoming.snapshot_consistent = false,
            7 => incoming.local_alive = false,
            8 => incoming.ball_id = Some("replacement".into()),
            9 => incoming.observation_age_ms = Some(101.0),
            10 => incoming.pulse_active = true,
            11 => settings.auto_spam.tuning.contact_rescue_window_ms = 0,
            12 => settings.auto_spam.tuning.clash_latch_ms = 0,
            13 => settings.auto_spam.tuning.contact_rescue_distance = 0.3,
            14 => activity.auto_spam = false,
            15 => opponent = None,
            _ => {}

        }
        let decision =
            engine.spam_decision(1, &mut incoming, opponent, &settings, activity, CombatGuards::default(), false, now);
        assert_eq!(
            decision.ready,
            case == 0,
            "case {case}: {}",
            decision.reason
        );
        if case == 0 {
            assert!(
                !engine
                    .cursor_spam(
                        &mut incoming,
                        opponent,
                        &settings,
                        now + Duration::from_millis(49)
                    )
                    .ready
            );
        }

    }

}

#[test]
fn physical_return_spams_through_cooldown_and_pending_primary() {

    for cooldown_known in [false, true] {

        let now = Instant::now();
        let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
        let mut engine = CombatEngine::default();
        engine.input =
            InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.rps = 410;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let activity = FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        };
        let opponent = Some(20.0);
        engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
        let mut outbound = ball("opponent");
        outbound.from = Some("local".into());
        outbound.distance = Some(20.0);
        outbound.reported_velocity_valid = true;
        outbound.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
        outbound.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 100.0, y: 0.0, z: 0.0 });
        engine.cursor_spam(&mut outbound, opponent, &settings, now);
        engine.auto_parry.pass_generation = 94;
        let mut prior = ball("local");
        prior.pass_generation = 94;
        engine.auto_parry.record_spam_parry(&mut prior, 159, 70, now);
        engine.auto_parry.block_cooldown_known = cooldown_known;
        engine.auto_parry.block_cooldown_active = true;
        let start = now + Duration::from_millis(100);
        for elapsed in 0..=100 {

            let mut current = ball(if elapsed < 50 { "opponent" } else { "local" });
            current.from = Some(if elapsed < 50 { "local" } else { "opponent" }.into());
            current.pass_generation = 94;
            current.pass_phase = "committed".into();
            current.input_ack_state = "input_unconfirmed".into();
            current.block_cooldown_known = cooldown_known;
            current.block_cooldown_active = true;
            current.distance = Some(10.0);
            current.outbound_peak_distance = Some(20.0);
            current.reported_velocity_valid = true;
            current.observation_age_ms = Some(0.0);
            current.relative_position = Some(crate::shared::math::Vec3 { x: 10.0, y: 0.0, z: 0.0 });
            current.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
            current.approach_dot = Some(1.0);
            current.speed = Some(100.0);
            current.physical_tti_ms = Some(80.0);
            current.conservative_tti_ms = Some(80.0);
            current.required_lead_ms = Some(90.0);
            let at = start + Duration::from_millis(elapsed);
            let decision = engine.cursor_spam(&mut current, opponent, &settings, at);
            assert!(decision.ready, "at {elapsed}: {}", decision.reason);
            engine.dispatch_cps_spam(current, &settings, activity, at, Duration::from_millis(500));
            assert_eq!(calls.lock().unwrap().external2_spam.len() as u64, 1 + elapsed * 410 / 1000);
            assert_eq!(engine.auto_parry.pass_generation, 94);
            assert_eq!(engine.auto_parry.input_ack_state.as_str(), "input_unconfirmed");

        }
        let calls = calls.lock().unwrap();
        assert_eq!(calls.external2_single, 0);
        assert!(calls.external2_spam_holds.iter().all(|hold| *hold == 0));

    }

}

#[test]
fn pending_close_clicks_keep_the_exchange_alive_without_replacing_the_primary() {

    let now = Instant::now();
    let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.rps = 410;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut current = ball("local");
    current.ball_id = Some("7000".into());
    engine.cursor_clash.observe(&current, now, Duration::from_millis(120));
    current.target = Some("opponent".into());
    current.from = Some("local".into());
    current.local_target = false;
    engine.cursor_clash.observe(&current, now, Duration::from_millis(120));
    current.target = Some("local".into());
    current.from = Some("opponent".into());
    current.local_target = true;
    current.pass_generation = 94;
    current.distance = Some(25.0);
    current.relative_position = Some(crate::shared::math::Vec3 { x: 25.0, y: 0.0, z: 0.0 });
    current.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -450.0, y: 0.0, z: 0.0 });
    current.reported_velocity_valid = true;
    current.speed = Some(450.0);
    current.observation_age_ms = Some(0.0);
    current.required_lead_ms = Some(90.0);
    current.physical_tti_ms = Some(80.0);
    current.conservative_tti_ms = Some(80.0);
    current.game_fps = Some(100.0);
    current.ping_ms = Some(40.0);
    current.block_cooldown_known = true;
    current.block_cooldown_active = true;
    engine.auto_parry.tracked_ball = Some(0x7000);
    engine.auto_parry.pass_generation = 94;
    current = engine.auto_parry.dispatch_ready(current, &settings.auto_parry, activity, &mut engine.input, now);
    let receipt = current.input_receipt.unwrap();
    for elapsed in 25..=100 {

        let at = now + Duration::from_millis(elapsed);
        let decision = engine.spam_decision(
            1,
            &mut current,
            Some(1.0),
            &settings,
            CombatActivity { auto_spam: true, ..Default::default() },
            CombatGuards::default(),
            false,
            at,
        );
        assert!(decision.ready, "at {elapsed}: {}", decision.reason);
        current = engine.dispatch_cps_spam(current, &settings, activity, at, Duration::from_millis(500));
        assert_eq!(current.input_receipt.unwrap().sequence, receipt.sequence);
        assert_eq!(engine.auto_parry.last_action_sequence, Some(receipt.sequence));

    }
    assert!(calls.lock().unwrap().external2_spam.len() >= 30);
    assert_eq!(engine.auto_parry.pass_generation, 94);

}

#[test]
fn close_preparry_keeps_spam_running_at_the_configured_rate() {

    let now = Instant::now();
    for rate in [20, 100] {

        let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
        let mut engine = CombatEngine::default();
        engine.input =
            InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.rps = rate;
        settings.auto_spam.parry_type = ParryType::Keyboard;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let activity = FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        };
        let opponent = Some(7.658869);
        engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
        for elapsed in 0..=181 {

            let at = now + Duration::from_millis(elapsed);
            let mut current = ball(if elapsed < 60 { "opponent" } else { "local" });
            current.from = Some(if elapsed < 60 { "local" } else { "opponent" }.into());
            current.distance = Some(2.7880116);
            current.command_speed = Some(425.29922);
            current.command_velocity_valid = true;
            current.required_lead_ms = Some(71.0);
            current.pass_phase = "outbound_proof".into();
            current.outbound_motion_seen = true;
            let decision = engine.cursor_spam(&mut current, opponent, &settings, at);
            assert_eq!(
                decision.ready,
                elapsed <= 180,
                "rate {rate}, at {elapsed}: {}",
                decision.reason
            );
            if decision.ready {
                engine.dispatch_cps_spam(current, &settings, activity, at, Duration::from_millis(500));
            }
            let expected = 1 + (elapsed.min(180) * u64::from(rate)) / 1000;
            assert_eq!(
                calls.lock().unwrap().external2_spam.len() as u64,
                expected,
                "rate {rate}, at {elapsed}"
            );

        }
        let calls = calls.lock().unwrap();
        assert!(calls.external2_spam.iter().all(|pulses| *pulses == 1));
        assert!(
            calls
                .external2_spam_types
                .iter()
                .all(|kind| *kind == ParryType::Keyboard)
        );
        assert!(calls.external2_spam_alternating.iter().all(|value| !value));
        assert!(calls.external2_spam_holds.iter().all(|hold| *hold == 0));

    }

}

#[test]
fn touching_pair_counts_down_from_the_target_switch() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    let opponent = Some(2.1036425);
    engine.cursor_spam(&mut ball("local"), opponent, &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(2.1544185);
    outgoing.command_speed = Some(72.864174);
    outgoing.command_velocity_valid = true;
    outgoing.required_lead_ms = Some(71.0);
    engine.cursor_clash.observe(&ball("opponent"), now, Duration::from_millis(120));
    for elapsed in [0, 5, 10, 11] {

        let at = now + Duration::from_millis(elapsed);
        outgoing.observation_age_ms = Some(elapsed as f32);
        let decision = engine.cursor_spam(&mut outgoing, opponent, &settings, at);
        assert_eq!(
            decision.ready,
            elapsed == 11,
            "at {elapsed}: {}",
            decision.reason
        );

    }
    engine.cursor_clash.record_input(now + Duration::from_millis(11), true);
    assert!(
        engine
            .cursor_spam(
                &mut outgoing,
                opponent,
                &settings,
                now + Duration::from_millis(11)
            )
            .ready
    );
    assert!(!engine.cursor_clash.preparry_pending());
    engine.cursor_spam(&mut ball("local"), opponent, &settings, now + Duration::from_millis(20));
    engine
        .cursor_clash
        .observe(&ball("opponent"), now + Duration::from_millis(21), Duration::from_millis(120));
    assert!(
        !engine
            .cursor_spam(
                &mut outgoing,
                opponent,
                &settings,
                now + Duration::from_millis(21)
            )
            .ready
    );
    assert!(
        engine
            .cursor_spam(
                &mut outgoing,
                opponent,
                &settings,
                now + Duration::from_millis(32)
            )
            .ready
    );

}

#[test]
fn touching_pair_preclick_uses_the_fresh_target_switch() {

    let now = Instant::now();
    for case in 0..8 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.min_spam_distance = 30.0;
        settings.auto_spam.max_spam_distance = 30.0;
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(9.0);
        outgoing.command_speed = Some(200.0);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(71.6325);
        let mut opponent_distance = Some(0.48021206);
        match case {

            1 => settings.auto_spam.max_spam_distance = 8.0,
            2 => opponent_distance = Some(9.0),
            3 => settings.auto_spam.tuning.clash_player_distance = 0.4,
            4 => settings.auto_spam.tuning.contact_rescue_window_ms = 10,
            5 => outgoing.from = Some("unrelated".into()),
            _ => {}

        }
        if case != 6 {
            engine.cursor_spam(&mut ball("local"), opponent_distance, &settings, now);
        }
        if case == 7 {

            let mut unread_speed = outgoing.clone();
            unread_speed.from = None;
            unread_speed.command_velocity_valid = false;
            unread_speed.reported_velocity_valid = false;
            engine.cursor_spam(&mut unread_speed, opponent_distance, &settings, now);

        }
        engine.cursor_clash.observe(&ball("opponent"), now, Duration::from_millis(120));
        let at = now + Duration::from_millis(if case == 7 { 49 } else { 1 });
        let decision = engine.cursor_spam(&mut outgoing, opponent_distance, &settings, at);
        assert_eq!(
            decision.ready,
            case == 0,
            "case {case}: {}",
            decision.reason
        );
        if case == 0 {

            let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
            engine.input =
                InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
            settings.auto_spam.rps = 100;
            settings.auto_spam.parry_type = ParryType::Keyboard;
            engine.auto_spam.rate = 100;
            engine.auto_spam.last_tick = Some(now);
            let activity = FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            };
            let sent = engine.dispatch_cps_spam(outgoing.clone(), &settings, activity, at, Duration::from_millis(500));
            assert_eq!(sent.decision, "cursor_preparry");
            assert_eq!(calls.lock().unwrap().external2_spam, [1]);
            assert_eq!(
                calls.lock().unwrap().external2_spam_types,
                [ParryType::Keyboard]
            );
            assert!(
                engine
                    .cursor_spam(&mut outgoing, opponent_distance, &settings, at)
                    .ready
            );
            assert!(!engine.cursor_clash.preparry_pending());
            engine.dispatch_cps_spam(outgoing.clone(), &settings, activity, at, Duration::from_millis(500));
            assert_eq!(calls.lock().unwrap().external2_spam, [1]);
            engine.cursor_spam(&mut ball("local"), opponent_distance, &settings, at);
            outgoing.pass_generation += 1;
            let next = at + Duration::from_millis(2);
            assert!(
                engine
                    .cursor_spam(&mut outgoing, opponent_distance, &settings, next)
                    .ready
            );
            engine.dispatch_cps_spam(outgoing, &settings, activity, next, Duration::from_millis(500));
            assert_eq!(calls.lock().unwrap().external2_spam, [1, 1]);

        }

    }

}

#[test]
fn close_preclick_uses_travel_time_inside_the_configured_ball_window() {

    let now = Instant::now();
    for case in 0..10 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.min_spam_distance = 33.0;
        settings.auto_spam.max_spam_distance = 30.0;
        settings.auto_spam.spam_threshold = 1.5;
        let activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        outgoing.distance = Some(19.880959);
        outgoing.command_speed = Some(429.92285);
        outgoing.command_velocity_valid = true;
        outgoing.required_lead_ms = Some(111.1444);
        let mut opponent_distance = Some(0.48021206);
        match case {

            1 => {

                outgoing.distance = Some(5.597216);
                outgoing.command_speed = Some(478.43683);
                opponent_distance = Some(8.416839);

            }
            2 => settings.auto_spam.max_spam_distance = 19.0,
            3 => settings.auto_spam.tuning.clash_player_distance = 0.4,
            4 => settings.auto_spam.tuning.contact_rescue_window_ms = 1,
            5 => {

                outgoing.command_speed = Some(300.0);
                opponent_distance = Some(14.0);

            }
            6 => opponent_distance = None,
            7 => opponent_distance = Some(16.0),
            8 => outgoing.target = Some("unrelated".into()),
            9 => outgoing.required_lead_ms = Some(1.0),
            _ => {}

        }
        engine.spam_decision(1, &mut ball("local"), opponent_distance, &settings, activity, guards, false, now);
        // the target edge arrived before its origin, so use the motion fallback.
        engine.cursor_clash.observe(&ball("opponent"), now, Duration::from_millis(120));
        let decision =
            engine.spam_decision(1, &mut outgoing, opponent_distance, &settings, activity, guards, false, now);
        assert_eq!(decision.ready, case < 2, "case {case}: {}", decision.reason);
        if case < 2 {

            assert!(engine.cursor_clash.preclick_pending());
            engine.cursor_clash.record_input(now, true);
            let repeated = engine.spam_decision(
                1,
                &mut outgoing,
                opponent_distance,
                &settings,
                activity,
                guards,
                false,
                now + Duration::from_millis(1),
            );
            assert_eq!(repeated.ready, case == 0);
            assert!(!engine.cursor_clash.preparry_pending());

        }

    }

}

#[test]
fn outbound_preclick_does_not_subtract_elapsed_turn_time_twice() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.min_spam_distance = 30.0;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.cursor_spam(&mut ball("local"), Some(0.5), &settings, now);
    let mut outgoing = ball("opponent");
    outgoing.from = Some("local".into());
    outgoing.distance = Some(20.0);
    outgoing.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    outgoing.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 250.0, y: 0.0, z: 0.0 });
    outgoing.reported_velocity_valid = true;
    outgoing.speed = Some(250.0);
    outgoing.command_speed = Some(250.0);
    outgoing.command_velocity_valid = true;
    outgoing.required_lead_ms = Some(70.0);
    let first = engine.cursor_spam(&mut outgoing, Some(0.5), &settings, now);
    assert!(!first.ready);
    let later = engine.cursor_spam(&mut outgoing, Some(0.5), &settings, now + Duration::from_millis(40));
    assert!(!later.ready, "{}", later.reason);
    assert!(!engine.cursor_clash.preclick_pending());
    outgoing.observation_age_ms = Some(40.0);
    outgoing.lag_ball_compensated = true;
    let projected = engine.cursor_spam(&mut outgoing, Some(0.5), &settings, now + Duration::from_millis(40));
    assert!(!projected.ready, "{}", projected.reason);

}

#[test]
fn close_cursor_return_waits_for_physical_departure() {

    let now = Instant::now();
    for case in 0..7 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        let mut incoming = ball("local");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(6.635668);
        incoming.relative_position = Some(crate::shared::math::Vec3 { x: 1.2069855, y: -2.3012714, z: 6.105688 });
        incoming.observed_ball_velocity =
            Some(crate::shared::math::Vec3 { x: -39.98701, y: -31.584438, z: -123.75679 });
        incoming.command_velocity = Some(crate::shared::math::Vec3 { x: -99.932884, y: 32.013023, z: 383.8175 });
        incoming.command_velocity_valid = true;
        incoming.reported_velocity_valid = true;
        incoming.reported_velocity_trusted = true;
        incoming.conservative_tti_ms = Some(9.139582);
        incoming.pass_phase = "outbound_proof".into();
        match case {

            1 => incoming.outbound_motion_seen = true,
            2 => incoming.from = Some("local".into()),
            3 => incoming.reported_velocity_trusted = false,
            4 => incoming.observed_ball_velocity.as_mut().unwrap().z = 123.75679,
            5 => incoming.distance = Some(30.0),
            6 => incoming.player_velocity = incoming.observed_ball_velocity,
            _ => {}

        }
        let activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        for target in ["local", "opponent"] {
            engine.spam_decision(1, &mut ball(target), Some(0.7021751), &settings, activity, guards, false, now);
        }
        // no origin on the target edge: proximity alone cannot arm the pair.
        engine.cursor_clash.observe(&ball("local"), now, Duration::from_millis(120));
        let decision = engine.spam_decision(1, &mut incoming, Some(0.7021751), &settings, activity, guards, false, now);
        assert_eq!(
            decision.ready,
            case == 0,
            "case {case}: {}",
            decision.reason
        );

    }

}

#[test]
fn close_cursor_return_uses_the_configured_contact_window() {

    let now = Instant::now();
    for case in 0..12 {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.max_spam_distance = 30.0;
        let mut incoming = ball("local");
        incoming.from = Some("opponent".into());
        incoming.distance = Some(7.2316117);
        incoming.stable_speed = Some(27.54696);
        incoming.speed = Some(239.4573);
        incoming.command_speed = Some(239.4573);
        incoming.command_velocity_valid = true;
        incoming.command_velocity = Some(crate::shared::math::Vec3 { x: 51.443577, y: -14.179768, z: -233.43585 });
        incoming.relative_position = Some(crate::shared::math::Vec3 { x: 0.27119446, y: -1.824358, z: 6.9924517 });
        incoming.closing_speed = Some(220.20938);
        incoming.approach_dot = Some(0.22814526);
        incoming.conservative_tti_ms = Some(12.975712);
        incoming.pass_phase = "committed".into();
        let mut opponent_distance = Some(4.6118045);
        match case {

            1 => settings.auto_spam.tuning.contact_rescue_distance = 6.0,
            2 => settings.auto_spam.tuning.contact_rescue_window_ms = 10,
            3 => settings.auto_spam.tuning.clash_player_distance = 4.0,
            4 => settings.auto_spam.max_spam_distance = 6.0,
            5 => opponent_distance = None,
            6 => incoming.closing_speed = Some(-220.0),
            7 => incoming.pulse_active = true,
            8 => opponent_distance = Some(60.0),
            9 => {

                incoming.distance = Some(20.0);
                incoming.command_speed = Some(300.0);

            }
            10 => incoming.conservative_tti_ms = Some(-1.0),
            11 => incoming.conservative_tti_ms = Some(f32::NAN),
            _ => {}

        }
        let activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        for target in ["local", "opponent"] {
            engine.spam_decision(1, &mut ball(target), opponent_distance, &settings, activity, guards, false, now);
        }
        // no origin on the target edge: proximity alone cannot arm the pair.
        engine.cursor_clash.observe(&ball("local"), now, Duration::from_millis(120));
        let decision =
            engine.spam_decision(1, &mut incoming, opponent_distance, &settings, activity, guards, false, now);
        assert_eq!(
            decision.ready,
            matches!(case, 0 | 9),
            "case {case}: {}",
            decision.reason
        );
        if case == 0 {

            engine.auto_parry.queue_intent(incoming.clone());
            let decision =
                engine.spam_decision(1, &mut incoming, opponent_distance, &settings, activity, guards, false, now);
            assert!(decision.ready, "{}", decision.reason);
            assert!(engine.auto_parry.has_intent());

        }

    }

}

#[test]
fn cursor_spam_respects_distance_settings_on_every_return() {

    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.min_spam_distance = 0.0;
    settings.auto_spam.max_spam_distance = 40.0;
    settings.auto_spam.spam_threshold = 1.0;
    let activity = CombatActivity { auto_spam: true, ..Default::default() };
    let guards = CombatGuards::default();
    let now = Instant::now();
    let mut incoming = ball("local");
    incoming.stable_speed = Some(1000.0);
    incoming.closing_speed = Some(1000.0);
    incoming.distance = Some(10.0);
    incoming.time_to_impact_ms = Some(15.0);
    incoming.pass_phase = "armed".into();
    engine.spam_decision(1, &mut incoming, Some(8.0), &settings, activity, guards, false, now);
    engine.spam_decision(1, &mut ball("opponent"), Some(8.0), &settings, activity, guards, false, now);

    for distance in [None, Some(90.0), Some(f32::NAN), Some(-1.0)] {

        let decision = engine.spam_decision(1, &mut incoming, distance, &settings, activity, guards, true, now);
        assert!(!decision.ready, "unexpected spam at {distance:?}");

    }
    assert!(
        engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );
    settings.auto_spam.spam_threshold = 0.1;
    assert!(
        !engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );
    settings.auto_spam.spam_threshold = 1.0;
    settings.auto_spam.max_spam_distance = 5.0;
    assert!(
        !engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );
    settings.auto_spam.max_spam_distance = 40.0;
    settings.auto_spam.min_spam_distance_speed_divisor = 100.0;
    assert!(
        !engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );
    settings.auto_spam.min_spam_distance_speed_divisor = 5.0;
    settings.auto_spam.max_speed_divisor = 100.0;
    assert!(
        !engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );
    settings.auto_spam.min_spam_distance = 12.0;
    assert!(
        engine
            .spam_decision(
                1,
                &mut incoming,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );

}

#[test]
fn predicted_return_cannot_bypass_the_spam_distance_limit() {

    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let mut settings = AppSettings::default();
    settings.combat_logic_mode = CombatLogicMode::External2;
    settings.auto_spam.max_spam_distance = 30.0;
    let activity = CombatActivity { auto_spam: true, ..Default::default() };
    let guards = CombatGuards::default();
    let now = Instant::now();
    engine.spam_decision(1, &mut ball("local"), Some(8.0), &settings, activity, guards, false, now);
    let mut returning = ball("opponent");
    returning.from = Some("local".into());
    returning.distance = Some(20.0);
    returning.reported_velocity_valid = true;
    returning.observation_age_ms = Some(0.0);
    returning.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    returning.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 300.0, y: 0.0, z: 0.0 });
    engine.spam_decision(1, &mut returning, Some(8.0), &settings, activity, guards, false, now);
    returning.observed_ball_velocity.as_mut().unwrap().x = -1000.0;
    // the replicated parrier proves this return even when distance is unavailable.
    returning.from = Some("opponent".into());
    returning.approach_dot = Some(1.0);
    returning.swept_contact = true;
    returning.predicted_miss = Some(0.0);
    returning.conservative_tti_ms = Some(24.0);
    returning.required_lead_ms = Some(36.0);
    for distance in [None, Some(90.0)] {

        let decision = engine.spam_decision(1, &mut returning, distance, &settings, activity, guards, false, now);
        assert!(decision.predictive_return);
        assert!(!decision.ready);
        assert_eq!(decision.reason, "spam_out_of_range");

    }
    assert!(
        engine
            .spam_decision(
                1,
                &mut returning,
                Some(8.0),
                &settings,
                activity,
                guards,
                false,
                now
            )
            .ready
    );

}

#[test]
fn valid_cursor_spam_can_own_a_due_primary_turn() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    engine.set_cursor_target(1, 11, Some(selected()));
    let return_window = Duration::from_millis(120);
    engine.cursor_clash.observe(&ball("local"), now, return_window);
    engine.cursor_clash.observe(&ball("opponent"), now, return_window);
    let mut incoming = ball("local");
    incoming.from = Some("opponent".into());
    incoming.distance = Some(18.0);
    incoming.speed = Some(600.0);
    incoming.closing_speed = Some(600.0);
    incoming.approach_dot = Some(1.0);
    incoming.conservative_tti_ms = Some(20.0);
    incoming.required_lead_ms = Some(100.0);
    incoming.pass_phase = "armed".into();
    incoming.reported_velocity_valid = true;
    incoming.observation_age_ms = Some(0.0);
    incoming.relative_position = Some(crate::shared::math::Vec3 { x: 18.0, y: 0.0, z: 0.0 });
    incoming.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -600.0, y: 0.0, z: 0.0 });
    engine.auto_parry.queue_intent(incoming.clone());
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let decision = engine.spam_decision(
        1,
        &mut incoming,
        Some(10.0),
        &settings,
        CombatActivity { auto_parry: true, auto_spam: true, ..Default::default() },
        CombatGuards::default(),
        false,
        now,
    );
    assert!(engine.auto_parry.has_intent());
    assert!(decision.ready, "{}", decision.reason);

}

#[test]
fn target_change_and_death_clear_the_pair_without_nearest_player_fallback() {

    let mut pair = CursorClash::default();
    let now = Instant::now();
    let window = Duration::from_millis(120);
    pair.select(1, 11, Some(selected()));
    pair.observe(&ball("local"), now, window);
    pair.observe(&ball("opponent"), now, window);
    let mut replacement = selected();
    replacement.player_address = 3;
    replacement.name = "third".into();
    pair.select(1, 11, Some(replacement));
    assert_eq!(
        pair.observe(&ball("local"), now, window),
        "cursor_waiting_for_opponent"
    );
    pair.observe(&ball("third"), now, window);
    let mut dead = ball("local");
    dead.local_alive = false;
    assert_eq!(pair.observe(&dead, now, window), "cursor_unavailable");
    assert_eq!(
        pair.observe(&ball("local"), now, window),
        "cursor_waiting_for_opponent"
    );
    pair.select(1, 11, None);
    assert_eq!(
        pair.observe(&ball("local"), now, window),
        "cursor_unavailable"
    );

}

#[test]
fn curve_return_requires_fresh_physical_motion() {

    for age in [
        Some(0.0),
        Some(35.0),
        None,
        Some(35.01),
        Some(-0.01),
        Some(f32::NAN),
        Some(f32::INFINITY),
    ] {

        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(10.0), &settings, now);
        let mut shot = spacing_ball(12.0, 100.0);
        shot.curve_rejected = true;
        engine.cursor_spam(&mut shot, Some(10.0), &settings, now + Duration::from_millis(4));
        shot.observed_ball_velocity.as_mut().unwrap().x = -300.0;
        shot.approach_dot = Some(1.0);
        shot.conservative_tti_ms = Some(20.0);
        shot.predicted_miss = Some(0.0);
        shot.observation_age_ms = age;
        let returned = engine.cursor_spam(&mut shot, Some(10.0), &settings, now + Duration::from_millis(16));
        let fresh = age.is_some_and(|age| (0.0..=35.0).contains(&age));
        assert_eq!(returned.ready, fresh, "age {age:?}: {}", returned.reason);
        assert_eq!(returned.predictive_return, fresh);
        assert_eq!(shot.curve_override, fresh);
        assert_eq!(engine.cursor_target().unwrap().name, "opponent");

    }

}

fn slow_contact_ball(speed: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        from: Some("opponent".into()),
        distance: Some(0.5),
        speed: Some(speed),
        current_contact: true,
        physical_tti_ms: Some(0.0),
        reported_velocity_valid: true,
        observation_age_ms: Some(0.0),
        relative_position: Some(Vec3 { x: 0.5, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(Vec3 { x: -speed, y: 0.0, z: 0.0 }),
        conservative_tti_ms: Some(0.0),
        required_lead_ms: Some(70.0),
        approach_dot: Some(1.0),
        ..ball("local")
    }

}

#[test]
fn slow_contact_return_uses_fresh_physical_motion() {

    let mut pair = CursorClash::default();
    pair.selected = Some(selected());
    for speed in [6.0, 12.0, 20.0, 39.0, 40.0, 80.0] {
        for age in [0.0, 35.0] {

            let mut shot = slow_contact_ball(speed);
            shot.observation_age_ms = Some(age);
            assert!(pair.physical_return(&shot, Duration::from_millis(120)), "speed {speed}, age {age}");

        }
    }

}

#[test]
fn slow_contact_return_rejects_stale_or_unproven_samples() {

    for case in 0..26 {

        let mut pair = CursorClash::default();
        pair.selected = Some(selected());
        let mut shot = slow_contact_ball(20.0);
        match case {

            0 => shot.local_target = false,
            1 => shot.target = None,
            2 => shot.target = Some("third".into()),
            3 => shot.local_player = None,
            4 => shot.from = None,
            5 => shot.from = Some("third".into()),
            6 => shot.from = Some("local".into()),
            7 => shot.real_ball = false,
            8 => shot.local_alive = false,
            9 => shot.snapshot_consistent = false,
            10 => shot.current_contact = false,
            11 => shot.physical_tti_ms = None,
            12 => shot.physical_tti_ms = Some(0.001),
            13 => shot.observation_age_ms = None,
            14 => shot.observation_age_ms = Some(35.001),
            15 => shot.observation_age_ms = Some(-0.001),
            16 => shot.observation_age_ms = Some(f32::NAN),
            17 => shot.reported_velocity_valid = false,
            18 => shot.observed_ball_velocity.as_mut().unwrap().x = 20.0,
            19 => shot.curve_rejected = true,
            20 => pair.selected = None,
            21 => shot.observed_ball_velocity = None,
            22 => shot.player_velocity = Some(Vec3 { x: -20.0, y: 0.0, z: 0.0 }),
            23 => shot.observed_ball_velocity.as_mut().unwrap().x = -4.0,
            24 => shot.relative_position = None,
            25 => shot.observation_age_ms = Some(f32::INFINITY),
            _ => unreachable!(),

        }
        assert!(!pair.physical_return(&shot, Duration::from_millis(120)), "case {case}");

    }

}

#[test]
fn slow_contact_return_opens_cursor_clash_after_the_handoff_window() {

    let now = Instant::now();
    let mut settings = AppSettings::default();
    settings.auto_spam.tuning.contact_rescue_window_ms = 10;
    for speed in [6.0, 20.0, 39.0] {

        let mut engine = CombatEngine::default();
        engine.set_cursor_target(1, 11, Some(selected()));
        engine.cursor_spam(&mut ball("local"), Some(1.0), &settings, now);
        let mut outgoing = ball("opponent");
        outgoing.from = Some("local".into());
        engine.cursor_spam(&mut outgoing, Some(1.0), &settings, now + Duration::from_millis(1));
        let mut returning = slow_contact_ball(speed);
        engine.cursor_spam(&mut returning, Some(1.0), &settings, now + Duration::from_millis(2));
        let decision = engine.cursor_spam(&mut returning, Some(1.0), &settings, now + Duration::from_millis(14));
        assert!(decision.ready, "speed {speed}: {}", decision.reason);
        assert!(decision.clash_ready);
        assert!(!decision.close_spam);

    }

}

#[test]
fn physical_return_keeps_target_priority_without_spam_range() {

    for case in 0..14 {

        let now = Instant::now();
        let calls = std::sync::Arc::new(std::sync::Mutex::new(super::super::tests::FakeCalls::default()));
        let mut engine = CombatEngine::default();
        engine.input =
            InputDispatcher::with_sink(Box::new(super::super::tests::FakeInput { calls: calls.clone() }), now);
        engine.set_cursor_target(1, 11, Some(selected()));
        let mut settings = AppSettings::default();
        settings.combat_logic_mode = CombatLogicMode::External2;
        settings.auto_spam.max_spam_distance = 30.0;
        let activity = CombatActivity { auto_spam: true, ..Default::default() };
        let guards = CombatGuards::default();
        engine.spam_decision(1, &mut ball("local"), Some(8.0), &settings, activity, guards, false, now);
        let mut returning = spacing_ball(20.0, 300.0);
        engine.spam_decision(1, &mut returning, Some(8.0), &settings, activity, guards, false, now);
        returning.from = Some("opponent".into());
        returning.observed_ball_velocity.as_mut().unwrap().x = -1_000.0;
        returning.speed = Some(1_000.0);
        returning.approach_dot = Some(1.0);
        returning.swept_contact = true;
        returning.predicted_miss = Some(0.0);
        returning.conservative_tti_ms = Some(24.0);
        returning.required_lead_ms = Some(36.0);
        let mut opponent_distance = None;
        match case {

            1 => returning.observation_age_ms = Some(50.0),
            2 => returning.observation_age_ms = None,
            3 => returning.observation_age_ms = Some(50.001),
            4 => returning.observation_age_ms = Some(-0.001),
            5 => returning.observation_age_ms = Some(f32::NAN),
            6 => returning.reported_velocity_valid = false,
            7 => returning.from = Some("third".into()),
            8 => returning.observed_ball_velocity.as_mut().unwrap().x = 1_000.0,
            9 => returning.predicted_miss = Some(1.0),
            10 => returning.snapshot_consistent = false,
            11 => opponent_distance = Some(90.0),
            12 => opponent_distance = Some(f32::NAN),
            13 => opponent_distance = Some(-1.0),
            _ => {}

        }
        let decision =
            engine.spam_decision(1, &mut returning, opponent_distance, &settings, activity, guards, false, now);
        let predicted = matches!(case, 0 | 1 | 11 | 12 | 13);
        assert_eq!(decision.predictive_return, predicted, "case {case}: {}", decision.reason);
        assert_eq!(returning.predictive_return, predicted, "case {case}");
        assert_eq!(auto_parry_target_guard(&returning).is_none(), predicted, "case {case}");
        assert!(!decision.ready, "case {case}");
        assert_eq!(decision.reason, "spam_out_of_range");
        let sent = engine.dispatch_cps_spam(
            returning,
            &settings,
            FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            },
            now,
            Duration::from_millis(500),
        );
        assert_eq!(sent.decision, "cursor_spacing_hold", "case {case}");
        let calls = calls.lock().unwrap();
        assert_eq!(calls.single + calls.external2_single, 0);
        assert!(calls.spam.is_empty() && calls.external2_spam.is_empty());

    }

}
