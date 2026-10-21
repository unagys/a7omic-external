use super::*;
use crate::games::bladeball::auto_parry::tests::generation::return_fixture;
use crate::shared::math::Vec2;

fn fixture(now: Instant) -> CombatEngine {

    let (_, mut auto_parry) = return_fixture(now, 12.0, 1, 1.0);
    let template = auto_parry.cache.ball.clone().unwrap();
    for address in [0x7000, 0x17000] {

        let mut cached = template.clone();
        cached.address = address;
        cached.primitive = address + 0x1000;
        auto_parry.cache.ball_candidates.insert(address, cached);

    }
    auto_parry.start_ball(0x7000, now);
    let mut engine = CombatEngine { auto_parry, ..Default::default() };
    engine.set_cursor_target(
        0x1000,
        0xb000,
        Some(CursorTarget {
            player_address: 2,
            character_address: 22,
            generation: 1,
            name: "opponent".into(),
            position: Some(Vec3 { x: 8.0, y: 0.0, z: 0.0 }),
            projected: true,
            screen: Vec2::default(),
            cursor: Vec2::default(),
            view_center: Vec2::default(),
            screen_distance: 0.0,
            sampled_at_ms: unix_ms(),
        }),
    );
    engine

}

fn sample(engine: &mut CombatEngine, address: usize, outbound: bool, distance: f32, at: Instant) -> BallTelemetryDto {

    engine.auto_parry.sync_ball(address, at);
    engine.auto_parry.tracked_primitive = Some(address + 0x1000);
    assert_eq!(engine.auto_parry.ball_generation_at(address), Some(engine.auto_parry.ball_generation));
    let speed: f32 = if outbound { 400.0 } else { -400.0 };
    let velocity = Vec3 { x: speed, y: 0.0, z: 0.0 };
    let impact = (!outbound).then(|| ((distance - 4.0) / speed.abs()).max(0.0) * 1_000.0);
    BallTelemetryDto {
        ball_id: Some(format!("{address:016x}")),
        target: Some(if outbound { "opponent" } else { "local" }.into()),
        from: Some(if outbound { "local" } else { "opponent" }.into()),
        local_player: Some("local".into()),
        local_target: !outbound,
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        active_ball_count: 2,
        pass_generation: engine.auto_parry.pass_generation,
        pass_phase: "tracking".into(),
        distance: Some(distance),
        position: Some(Vec3 { x: distance, y: 0.0, z: 0.0 }),
        relative_position: Some(Vec3 { x: distance, y: 0.0, z: 0.0 }),
        ball_radius: Some(1.0),
        player_collision_radius: Some(3.0),
        speed: Some(speed.abs()),
        observed_ball_velocity: Some(velocity),
        reported_velocity_valid: true,
        reported_velocity_trusted: true,
        command_velocity: Some(velocity),
        command_speed: Some(speed.abs()),
        command_velocity_valid: true,
        observation_age_ms: Some(0.0),
        physical_tti_ms: impact,
        conservative_tti_ms: impact,
        required_lead_ms: Some(70.0),
        ..Default::default()
    }

}

fn decide(engine: &mut CombatEngine, ball: &mut BallTelemetryDto, now: Instant) -> SourceSpamDecision {

    engine.spam_decision(
        0x1000,
        ball,
        Some(8.0),
        &AppSettings {
            combat_logic_mode: CombatLogicMode::External2,
            ..Default::default()
        },
        CombatActivity { auto_spam: true, ..Default::default() },
        CombatGuards::default(),
        false,
        now,
    )

}

#[test]
fn switching_active_balls_preserves_each_physical_cursor_exchange() {

    let now = Instant::now();
    let mut engine = fixture(now);

    for (index, (address, outbound, distance)) in [
        (0x7000, false, 12.0),
        (0x7000, true, 5.0),
        (0x17000, false, 14.0),
        (0x7000, false, 10.0),
    ]
    .into_iter()
    .enumerate()
    {

        let at = now + Duration::from_millis(index as u64 * 10);
        let mut ball = sample(&mut engine, address, outbound, distance, at);
        let decision = decide(&mut engine, &mut ball, at);
        if index == 1 {
            assert!(engine.cursor_clash.outbound_seen, "the first ball must establish actual departure");
        } else if index == 2 {
            assert_eq!(engine.cursor_clash.stage(), "local", "the second ball cannot inherit the first exchange");
        } else if index == 3 {

            assert_eq!(engine.cursor_clash.stage(), "clash", "another ball cannot erase this return");
            assert!(decision.ready, "the proven return needs a spam opportunity: {}", decision.reason);

        }

    }

}

#[test]
fn removed_or_replaced_balls_cannot_restore_an_old_exchange() {

    let now = Instant::now();
    for replaced in [false, true] {

        let mut engine = fixture(now);
        let mut outgoing = sample(&mut engine, 0x7000, true, 5.0, now);
        decide(&mut engine, &mut outgoing, now);
        assert!(engine.cursor_clash.outbound_seen);
        let mut other = sample(&mut engine, 0x17000, false, 14.0, now);
        decide(&mut engine, &mut other, now);
        assert_eq!(engine.cursor_turns.len(), 1);
        if replaced {
            engine.auto_parry.cache.ball_candidates.get_mut(&0x7000).unwrap().primitive = 0x28000;
        } else {
            engine.auto_parry.cache.ball_candidates.remove(&0x7000);
        }
        assert_eq!(engine.auto_parry.ball_generation_at(0x7000), None);
        decide(&mut engine, &mut other, now);
        assert!(engine.cursor_turns.is_empty(), "detached identity must be evicted");

    }
    let mut engine = fixture(now);
    let mut outgoing = sample(&mut engine, 0x7000, true, 5.0, now);
    decide(&mut engine, &mut outgoing, now);
    let old_generation = engine.cursor_clash.ball_generation;
    let mut other = sample(&mut engine, 0x17000, false, 14.0, now);
    decide(&mut engine, &mut other, now);
    engine.auto_parry.sync_ball(0x7000, now);
    engine.auto_parry.start_ball(0x7000, now);
    let mut replacement = sample(&mut engine, 0x7000, false, 12.0, now);
    decide(&mut engine, &mut replacement, now);
    assert_ne!(engine.cursor_clash.ball_generation, old_generation);
    assert_eq!(engine.cursor_clash.stage(), "local", "address reuse cannot revive the former return");
    assert!(!engine.cursor_clash.outbound_seen);

}

#[test]
fn character_target_policy_and_disable_changes_drop_retained_turns() {

    let now = Instant::now();
    for change in 0..5 {

        let mut engine = fixture(now);
        let mut outgoing = sample(&mut engine, 0x7000, true, 5.0, now);
        decide(&mut engine, &mut outgoing, now);
        let mut other = sample(&mut engine, 0x17000, false, 14.0, now);
        decide(&mut engine, &mut other, now);
        assert_eq!(engine.cursor_turns.len(), 1);
        match change {

            0 => {

                let mut target = engine.cursor_target().cloned().unwrap();
                target.generation += 1;
                engine.set_cursor_target(0x1000, 0xb000, Some(target));

            }
            1 => engine.set_cursor_target(0x1000, 0xb100, engine.cursor_target().cloned()),
            2 => engine.set_cursor_target(0x2000, 0xb000, engine.cursor_target().cloned()),
            3 => engine.clear_input(),
            _ => {
                engine.spam_decision(
                    0x1000,
                    &mut other,
                    Some(8.0),
                    &AppSettings::default(),
                    CombatActivity::default(),
                    CombatGuards::default(),
                    false,
                    now,
                );
            }

        }
        assert!(engine.cursor_turns.is_empty());
        assert_eq!(engine.cursor_clash.stage(), "waiting");
        assert!(!engine.cursor_clash.outbound_seen);

    }

}

#[test]
fn cursor_turns_stay_bounded_by_the_verified_ball_catalog() {

    let now = Instant::now();
    let mut engine = fixture(now);
    let template = engine.auto_parry.cache.ball_candidates[&0x7000].clone();
    for index in 2..16 {

        let address = 0x7000 + index * 0x10000;
        let mut cached = template.clone();
        cached.address = address;
        cached.primitive = address + 0x1000;
        engine.auto_parry.cache.ball_candidates.insert(address, cached);

    }
    for _ in 0..3 {
        for index in 0..16 {

            let mut ball = sample(&mut engine, 0x7000 + index * 0x10000, false, 14.0, now);
            ball.active_ball_count = 16;
            decide(&mut engine, &mut ball, now);
            assert!(engine.cursor_turns.len() <= 15);

        }
    }
    assert_eq!(engine.cursor_turns.len(), 15);
    engine.auto_parry.cache.ball_candidates.retain(|address, _| *address == 0xf7000);
    let mut ball = sample(&mut engine, 0xf7000, false, 14.0, now);
    ball.active_ball_count = 1;
    decide(&mut engine, &mut ball, now);
    assert!(engine.cursor_turns.is_empty());

}
