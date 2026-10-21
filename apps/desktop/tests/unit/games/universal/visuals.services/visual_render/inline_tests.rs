use super::*;

#[test]
fn glow_falloff_precedes_and_preserves_source_lines() {

    let source = DrawCommand::Line {
        start: Vec2 { x: 1.0, y: 2.0 },
        end: Vec2 { x: 3.0, y: 4.0 },
        color: [255, 255, 255, 255],
        thickness: 1.0,
    };
    let mut commands = vec![source.clone()];
    let settings = UniversalEspSettings {
        glow_color: "#5588FF".to_string(),
        glow_thickness: 3.0,
        ..Default::default()
    };

    insert_glow(&mut commands, 0, &settings);

    assert_eq!(commands.len(), 4);
    assert!(
        matches!(&commands[0], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 18] && *thickness == 10.0)
    );
    assert!(
        matches!(&commands[1], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 32] && *thickness == 7.0)
    );
    assert!(
        matches!(&commands[2], DrawCommand::Line { color, thickness, .. } if *color == [0x55, 0x88, 0xFF, 54] && *thickness == 4.0)
    );
    assert!(
        matches!(&commands[3], DrawCommand::Line { color, thickness, .. } if *color == [255, 255, 255, 255] && *thickness == 1.0)
    );

}

#[test]
fn glow_does_not_repeat_falloff_for_an_outline_pair() {

    let mut commands = vec![
        DrawCommand::Line {
            start: Vec2 { x: 1.0, y: 2.0 },
            end: Vec2 { x: 3.0, y: 4.0 },
            color: [0, 0, 0, 210],
            thickness: 3.0,
        },
        DrawCommand::Line {
            start: Vec2 { x: 1.0, y: 2.0 },
            end: Vec2 { x: 3.0, y: 4.0 },
            color: [255, 255, 255, 255],
            thickness: 1.0,
        },
    ];

    insert_glow(&mut commands, 0, &UniversalEspSettings { glow_thickness: 3.0, ..Default::default() });

    assert_eq!(commands.len(), 5);
    assert!(matches!(
        &commands[0],
        DrawCommand::Line { thickness, .. } if *thickness == 10.0
    ));
    assert!(matches!(
        &commands[3],
        DrawCommand::Line { thickness, .. } if *thickness == 3.0
    ));
    assert!(matches!(
        &commands[4],
        DrawCommand::Line { thickness, .. } if *thickness == 1.0
    ));

}

#[test]
fn cube_bounds_follow_the_character_root_rotation() {

    let rotation = Mat3 { data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0] };
    let player = PlayerData {
        parts: [("HumanoidRootPart".to_string(), Vec3::default())].into(),
        part_rotations: [("HumanoidRootPart".to_string(), rotation)].into(),
        part_sizes: [("HumanoidRootPart".to_string(), Vec3 { x: 4.0, y: 2.0, z: 2.0 })].into(),
        ..Default::default()
    };

    let corners = cube_world_corners(&player).expect("rotated bounds");
    let root_x = subtract_vec3(corners[1], corners[0]);
    let root_y = subtract_vec3(corners[3], corners[0]);
    let root_z = subtract_vec3(corners[4], corners[0]);

    assert!(root_x.x.abs() < 0.001);
    assert!((root_x.z + 4.0).abs() < 0.001);
    assert!((root_y.y - 2.0).abs() < 0.001);
    assert!((root_z.x - 2.0).abs() < 0.001);

}

#[test]
fn fixed_cube_scaling_preserves_shape_and_uses_requested_height() {

    let mut points = vec![
        Vec2 { x: 10.0, y: 20.0 },
        Vec2 { x: 30.0, y: 20.0 },
        Vec2 { x: 30.0, y: 60.0 },
        Vec2 { x: 10.0, y: 60.0 },
    ];

    scale_cube_points(&mut points, Vec2 { x: 20.0, y: 60.0 }, 100.0);

    let minimum = points.iter().map(|point| point.y).fold(f32::INFINITY, f32::min);
    let maximum = points.iter().map(|point| point.y).fold(f32::NEG_INFINITY, f32::max);
    assert!((maximum - minimum - 100.0).abs() < 0.001);
    assert_eq!(points[2], Vec2 { x: 45.0, y: 60.0 });

}

#[test]
fn local_player_bypasses_remote_friend_and_team_filters() {

    let player = PlayerData {
        user_id: Some(1),
        health: 100.0,
        max_health: 100.0,
        distance: 10.0,
        control: crate::services::players::PlayerControlState { friend: true, ..Default::default() },
        ..Default::default()
    };
    let projection = crate::games::esp::CoreProjection {
        top: Vec2 { x: 50.0, y: 20.0 },
        bottom: Vec2 { x: 50.0, y: 80.0 },
        center: Vec2 { x: 50.0, y: 50.0 },
        min: Vec2 { x: 38.0, y: 20.0 },
        max: Vec2 { x: 62.0, y: 80.0 },
    };
    let bounds = WindowBounds { width: 100, height: 100, ..Default::default() };
    let settings = UniversalEspSettings {
        enemy_esp: false,
        team_esp: false,
        ignore_friends: true,
        health_bar: false,
        name: false,
        distance: false,
        ..Default::default()
    };
    let mut remote = RenderFrame::default();
    let mut local = RenderFrame::default();

    draw_player(&mut remote, &player, projection, Mat4::default(), bounds, &settings, false, None, false, false);
    draw_player(&mut local, &player, projection, Mat4::default(), bounds, &settings, false, None, false, true);

    assert!(remote.commands.is_empty());
    assert!(!local.commands.is_empty());

}
