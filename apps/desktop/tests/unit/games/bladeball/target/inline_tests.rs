use super::*;
use crate::shared::math::Vec3;

#[test]
fn retained_target_keeps_only_fresh_identity_without_camera_projection() {

    let mut current = player(1, 1.0, 1.0);
    current.name = "opponent".into();
    let previous = select(&[current.clone()], None, 1000).unwrap();
    current.parts.get_mut("Head").unwrap().x = 100.0;
    current.parts.get_mut("HumanoidRootPart").unwrap().x = 100.0;
    assert!(select(&[current.clone()], Some(&previous), 1000).is_none());
    let retained = retain_target(&[current.clone()], 999, true, &previous, 1000).unwrap();
    assert!(retained.same_identity(&previous));
    assert!(!retained.projected);
    assert_eq!(retained.curve_side(), None);
    for case in 0..5 {

        let mut invalid = current.clone();
        match case {

            0 => invalid.health = 0.0,
            1 => invalid.teammate = true,
            2 => invalid.character_address += 1,
            3 => invalid.key.generation += 1,
            _ => invalid.updated_at_ms = 899,

        }
        assert!(retain_target(&[invalid], 999, true, &previous, 1000).is_none());

    }
    let mut ball = super::super::auto_parry::BallTelemetryDto {
        ball_id: Some("1".into()),
        local_player: Some("local".into()),
        target: Some("opponent".into()),
        from: Some("local".into()),
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        observation_age_ms: Some(0.0),
        ..Default::default()
    };
    assert!(retained.in_rally(&ball));
    let rally = rally_target(&[current.clone()], 999, true, &ball, 1000).unwrap();
    assert!(rally.same_identity(&previous));
    assert!(!rally.projected);
    assert_eq!(rally.curve_side(), None);
    assert!(rally_target(&[current.clone(), current.clone()], 999, true, &ball, 1000).is_none());
    assert!(rally_target(&[current.clone()], 999, true, &ball, 1101).is_none());
    ball.target = Some("third".into());
    assert!(!retained.in_rally(&ball));
    assert!(rally_target(&[current.clone()], 999, true, &ball, 1000).is_none());
    ball.target = Some("local".into());
    ball.from = Some("opponent".into());
    ball.local_target = true;
    assert!(retained.in_rally(&ball));
    assert!(rally_target(&[current.clone()], 999, true, &ball, 1000).is_some());
    for case in 0..4 {

        let mut invalid = current.clone();
        match case {

            0 => invalid.health = 0.0,
            1 => invalid.teammate = true,
            2 => invalid.character_address = 0,
            _ => invalid.updated_at_ms = 1001,

        }
        assert!(rally_target(&[invalid], 999, true, &ball, 1000).is_none());

    }
    ball.observation_age_ms = Some(101.0);
    assert!(!retained.in_rally(&ball));
    assert!(rally_target(&[current], 999, true, &ball, 1000).is_none());

}

#[test]
fn curve_side_uses_the_camera_center_even_when_the_cursor_crosses_the_target() {

    let mut target = select(&[player(1, 1.0, 1.0)], None, 1000).unwrap();
    target.screen.x = 600.0;
    target.cursor.x = 650.0;
    assert_eq!(target.view_center.x, 500.0);
    assert_eq!(target.view_center.y, 500.0);
    assert_eq!(target.curve_side(), Some(1));
    target.screen.x = 450.0;
    assert_eq!(target.curve_side(), Some(-1));
    target.screen.x = 510.0;
    assert_eq!(target.curve_side(), None);

}

fn player(id: usize, x: f32, distance: f32) -> PlayerSnapshot {

    let mut player = PlayerSnapshot {
        key: crate::services::players::PlayerKey { player_address: id, generation: 1 },
        address: id,
        character_address: id + 100,
        health: 100.0,
        distance: Some(distance),
        updated_at_ms: 1000,
        ..Default::default()
    };
    player.parts.insert("Head".into(), Vec3 { x, y: 1.0, z: 0.0 });
    player.parts.insert("HumanoidRootPart".into(), Vec3 { x, y: 0.0, z: 0.0 });
    player

}

fn select(players: &[PlayerSnapshot], previous: Option<&CursorTarget>, now: u64) -> Option<CursorTarget> {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.1;
    matrix.data[5] = 0.1;
    matrix.data[15] = 1.0;
    select_target(
        players,
        999,
        matrix,
        WindowBounds { x: 30, y: 40, width: 1000, height: 1000 },
        Vec2 { x: 550.0, y: 500.0 },
        true,
        previous,
        now,
    )

}

#[test]
fn cursor_wins_over_world_distance_and_empty_space_is_allowed() {

    let players = [player(1, -2.0, 1.0), player(2, 1.0, 10000.0)];
    assert_eq!(select(&players, None, 1000).unwrap().player_address, 2);

}

#[test]
fn ties_preserve_identity_but_not_respawn() {

    let players = [player(1, 1.0, 1.0), player(2, 1.0, 1.0)];
    let previous = select(&players[1..], None, 1000).unwrap();
    assert_eq!(
        select(&players, Some(&previous), 1000)
            .unwrap()
            .player_address,
        2
    );
    let mut respawn = players.clone();
    respawn[1].character_address += 1;
    assert_eq!(
        select(&respawn, Some(&previous), 1000)
            .unwrap()
            .player_address,
        1
    );

}

#[test]
fn rejects_dead_team_offscreen_and_stale_players() {

    let mut players = [player(1, 1.0, 1.0), player(2, 1.0, 1.0), player(3, 100.0, 1.0)];
    players[0].health = 0.0;
    players[1].teammate = true;
    assert!(select(&players, None, 1000).is_none());
    assert!(select(&[player(4, 1.0, 1.0)], None, 1101).is_none());

}
