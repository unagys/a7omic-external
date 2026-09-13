use std::collections::HashMap;
use std::sync::Arc;

use super::combat::*;
use super::*;

fn test_matrix() -> Mat4 {
    let mut matrix = Mat4::default();
    matrix.data[0] = 0.1;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    matrix
}

fn test_bounds() -> WindowBounds {
    WindowBounds {
        x: 0,
        y: 0,
        width: 800,
        height: 600,
    }
}

fn test_player() -> PlayerData {
    PlayerData {
        address: 0x1234,
        display_name: "Target Display".to_string(),
        name: "Target".to_string(),
        health: 80.0,
        max_health: 100.0,
        distance: 25.0,
        visible: Some(true),
        part_visibility: HashMap::from([
            ("Head".to_string(), true),
            ("HumanoidRootPart".to_string(), true),
        ]),
        parts: HashMap::from([
            (
                "Head".to_string(),
                Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                },
            ),
            ("HumanoidRootPart".to_string(), Vec3::default()),
        ]),
        part_addresses: HashMap::from([
            ("Head".to_string(), 0x2000),
            ("HumanoidRootPart".to_string(), 0x3000),
        ]),
        ..Default::default()
    }
}

fn rig_player() -> PlayerData {
    let mut player = test_player();
    player.parts.extend(HashMap::from([
        (
            "UpperTorso".to_string(),
            Vec3 {
                y: 0.65,
                ..Default::default()
            },
        ),
        (
            "LowerTorso".to_string(),
            Vec3 {
                y: 0.25,
                ..Default::default()
            },
        ),
        (
            "LeftUpperArm".to_string(),
            Vec3 {
                x: -0.3,
                y: 0.6,
                ..Default::default()
            },
        ),
        (
            "LeftLowerArm".to_string(),
            Vec3 {
                x: -0.4,
                y: 0.3,
                ..Default::default()
            },
        ),
        (
            "LeftHand".to_string(),
            Vec3 {
                x: -0.5,
                y: 0.05,
                ..Default::default()
            },
        ),
        (
            "RightUpperArm".to_string(),
            Vec3 {
                x: 0.3,
                y: 0.6,
                ..Default::default()
            },
        ),
        (
            "RightLowerArm".to_string(),
            Vec3 {
                x: 0.4,
                y: 0.3,
                ..Default::default()
            },
        ),
        (
            "RightHand".to_string(),
            Vec3 {
                x: 0.5,
                y: 0.05,
                ..Default::default()
            },
        ),
        (
            "LeftUpperLeg".to_string(),
            Vec3 {
                x: -0.18,
                y: 0.0,
                ..Default::default()
            },
        ),
        (
            "LeftLowerLeg".to_string(),
            Vec3 {
                x: -0.18,
                y: -0.45,
                ..Default::default()
            },
        ),
        (
            "LeftFoot".to_string(),
            Vec3 {
                x: -0.18,
                y: -0.7,
                ..Default::default()
            },
        ),
        (
            "RightUpperLeg".to_string(),
            Vec3 {
                x: 0.18,
                y: 0.0,
                ..Default::default()
            },
        ),
        (
            "RightLowerLeg".to_string(),
            Vec3 {
                x: 0.18,
                y: -0.45,
                ..Default::default()
            },
        ),
        (
            "RightFoot".to_string(),
            Vec3 {
                x: 0.18,
                y: -0.7,
                ..Default::default()
            },
        ),
    ]));
    for name in player.parts.keys().cloned().collect::<Vec<_>>() {
        let size = match name.as_str() {
            "Head" => Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            "UpperTorso" => Vec3 {
                x: 1.2,
                y: 0.8,
                z: 0.6,
            },
            "LowerTorso" => Vec3 {
                x: 1.0,
                y: 0.6,
                z: 0.5,
            },
            "HumanoidRootPart" => Vec3 {
                x: 1.0,
                y: 1.0,
                z: 0.5,
            },
            _ => Vec3 {
                x: 0.35,
                y: 0.55,
                z: 0.35,
            },
        };
        player.part_sizes.insert(name, size);
    }
    player
}

#[test]
fn aimbot_fov_renders_before_aimbot_activation() {
    let mut settings = UniversalSettings::default();

    settings.aimbot.enabled = false;
    settings.aimbot.show_fov_circle = true;
    settings.aimbot.fov = 175.0;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Circle { radius, .. } if (*radius - 175.0).abs() < 0.001
    )));
}

#[test]
fn silent_aim_fov_renders_before_silent_aim_activation() {
    let mut settings = UniversalSettings::default();

    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.enabled = false;
    settings.silent_aim.show_fov_circle = true;
    settings.silent_aim.fov = 190.0;

    let frame = build_frame(
        &[],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Circle { radius, .. } if (*radius - 190.0).abs() < 0.001
    )));
}

#[test]
fn crosshair_renders_without_esp_at_the_viewport_center() {
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = false;
    settings.utilities.crosshair.enabled = true;
    settings.utilities.crosshair.color = "#336699".to_string();
    settings.utilities.crosshair.size = 8.0;
    settings.utilities.crosshair.gap = 4.0;
    settings.utilities.crosshair.thickness = 2.0;

    let frame = build_frame(
        &[],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        Some(Vec2 { x: 50.0, y: 70.0 }),
    );
    let lines = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Line {
                start,
                end,
                color,
                thickness,
            } => Some((*start, *end, *color, *thickness)),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(lines.len(), 4);
    assert!(lines.contains(&(
        Vec2 { x: 388.0, y: 300.0 },
        Vec2 { x: 396.0, y: 300.0 },
        [51, 102, 153, 255],
        2.0,
    )));
    assert!(lines.contains(&(
        Vec2 { x: 400.0, y: 304.0 },
        Vec2 { x: 400.0, y: 312.0 },
        [51, 102, 153, 255],
        2.0,
    )));
}

#[test]
fn crosshair_segments_and_follow_target_use_the_live_predicted_point() {
    let mut player = rig_player();
    player.key = PlayerKey {
        player_address: 77,
        generation: 1,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = false;
    settings.utilities.crosshair.enabled = true;
    settings.utilities.crosshair.dot = true;
    settings.utilities.crosshair.follow_target = true;
    settings.utilities.crosshair.lines = true;
    settings.utilities.crosshair.outline = false;
    settings.utilities.crosshair.segments = 6;
    let target = Vec2 { x: 470.0, y: 255.0 };
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            target_player_address: Some(77),
            target_generation: Some(1),
            predicted_screen_point: Some(target),
            ..Default::default()
        }),
        ..Default::default()
    };

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &state,
        None,
    );

    assert_eq!(
        frame
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Line { .. }))
            .count(),
        6
    );
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledCircle { center, .. } if *center == target
    )));
}

#[test]
fn confirmed_health_loss_draws_a_fading_world_space_damage_reticle() {
    let started = Instant::now();
    let reticles = [DamageReticle {
        created_at: started,
        damage: 27.5,
        position: Vec3::default(),
        sequence: 2,
    }];
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_damage_reticles(
        &mut frame,
        test_matrix(),
        test_bounds(),
        reticles.iter(),
        started + Duration::from_millis(100),
    );

    assert_eq!(
        frame
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Line { .. }))
            .count(),
        4
    );
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::TextLine { segments, .. }
            if segments.len() == 1 && segments[0].text == "-27.5"
    )));
}

#[test]
fn crosshair_dot_outline_opacity_and_target_color_use_live_target_receipt() {
    let mut player = rig_player();
    player.key = PlayerKey {
        player_address: 77,
        generation: 1,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.utilities.crosshair.enabled = true;
    settings.utilities.crosshair.dot = true;
    settings.utilities.crosshair.lines = false;
    settings.utilities.crosshair.opacity = 0.5;
    settings.utilities.crosshair.outline = true;
    settings.utilities.crosshair.outline_color = "#010203".to_string();
    settings.utilities.crosshair.target_color = "#AABBCC".to_string();
    settings.utilities.crosshair.target_color_enabled = true;
    settings.utilities.crosshair.thickness = 2.0;
    settings.utilities.crosshair.dot_scale = 1.5;
    settings.utilities.crosshair.outline_thickness = 2.0;
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            target_player_address: Some(77),
            target_generation: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };

    let frame = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &state,
        None,
    );

    assert_eq!(frame.commands.len(), 2);
    assert!(matches!(
        frame.commands[0],
        DrawCommand::FilledCircle {
            center: Vec2 { x: 400.0, y: 300.0 },
            radius: 5.5,
            color: [1, 2, 3, 128],
        }
    ));
    assert!(matches!(
        frame.commands[1],
        DrawCommand::FilledCircle {
            center: Vec2 { x: 400.0, y: 300.0 },
            radius: 3.0,
            color: [170, 187, 204, 128],
        }
    ));
}

#[test]
fn target_receipt_without_a_current_roster_uses_the_base_crosshair_only() {
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.utilities.crosshair.enabled = true;
    settings.utilities.crosshair.dot = true;
    settings.utilities.crosshair.lines = false;
    settings.utilities.crosshair.outline = false;
    settings.utilities.crosshair.color = "#112233".to_string();
    settings.utilities.crosshair.target_color = "#AABBCC".to_string();
    settings.utilities.crosshair.target_color_enabled = true;
    settings.esp.enabled = true;
    settings.esp.target_line = true;
    settings.esp.target_part_dot = true;
    settings.esp.prediction_dot = true;
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            target_player_address: Some(77),
            target_generation: Some(1),
            current_screen_point: Some(Vec2 { x: 450.0, y: 260.0 }),
            predicted_screen_point: Some(Vec2 { x: 470.0, y: 255.0 }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let frame = build_frame(&[], test_matrix(), test_bounds(), &settings, &state, None);

    assert!(matches!(
        frame.commands.as_slice(),
        [DrawCommand::FilledCircle {
            center: Vec2 { x: 400.0, y: 300.0 },
            color: [17, 34, 51, 255],
            ..
        }]
    ));
}

#[test]
fn esp_corner_fill_mouse_tracer_team_color_and_fade_reach_draw_commands() {
    let mut player = rig_player();
    player.distance = 900.0;
    player.teammate = true;
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.team_esp = true;
    settings.esp.box_type = "corner".to_string();
    settings.esp.box_outline = false;
    settings.esp.box_filled = true;
    settings.esp.box_fill_opacity = 0.4;
    settings.esp.box_thickness = 2.5;
    settings.esp.fade_distance = 800.0;
    settings.esp.max_distance = 1_000.0;
    settings.esp.team_color = "#204060".to_string();
    settings.esp.health_bar = false;
    settings.esp.name = false;
    settings.esp.distance = false;
    settings.esp.tracers = true;
    settings.esp.tracer_origin = "mouse".to_string();
    settings.esp.tracer_thickness = 3.0;

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        Some(Vec2 { x: 25.0, y: 35.0 }),
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledRoundedRect {
            color: [32, 64, 96, 51],
            ..
        }
    )));
    assert_eq!(
        frame
            .commands
            .iter()
            .filter(|command| matches!(
                command,
                DrawCommand::Line {
                    color: [32, 64, 96, 128],
                    thickness: 2.5,
                    ..
                }
            ))
            .count(),
        8
    );
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line {
            start: Vec2 { x: 25.0, y: 35.0 },
            color: [32, 64, 96, 128],
            thickness: 3.0,
            ..
        }
    )));
}

#[test]
fn ignore_team_hides_real_teammates_for_commands_and_counts() {
    let mut player = rig_player();
    player.teammate = true;
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.team_check = false;
    settings.esp.team_esp = false;

    let hidden = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        0
    );
    settings.esp.team_esp = true;
    let shown = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(hidden.commands.is_empty());
    assert!(!shown.commands.is_empty());
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        1
    );
}

#[test]
fn hypershot_lobby_characters_do_not_render_or_count_as_enemies() {
    let mut player = rig_player();
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.enemy_esp = true;
    settings.esp.team_esp = true;
    player.control.in_lobby = Some(true);

    let hidden = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(hidden.commands.is_empty());
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        0
    );

    player.control.in_lobby = Some(false);
    let shown = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(!shown.commands.is_empty());
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        1
    );
}

#[test]
fn ignore_team_keeps_hypershot_enemy_bots_visible() {
    let mut player = rig_player();
    player.bot = true;
    player.teammate = true;
    player.control.profile_actor = true;
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.enemy_esp = true;
    settings.esp.team_esp = false;
    settings.esp.render_bots = false;

    let shown = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(!shown.commands.is_empty());
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        1
    );
}

#[test]
fn esp_ignore_friends_hides_humans_and_hypershot_bot_identities() {
    let mut human = rig_player();
    human.control.friend = true;
    let mut bot = rig_player();
    bot.key.player_address += 1;
    bot.address += 1;
    bot.character_address += 1;
    bot.name = "Friend__Bot".to_string();
    bot.bot = true;
    bot.control.profile_actor = true;
    bot.control.friend = true;
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.enemy_esp = true;
    settings.esp.ignore_friends = true;

    let hidden = build_frame(
        &[human.clone(), bot.clone()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(hidden.commands.is_empty());
    assert_eq!(
        count_esp_players(&[human.clone(), bot.clone()], &settings.esp),
        0
    );

    settings.esp.ignore_friends = false;
    let shown = build_frame(
        &[human.clone(), bot.clone()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(!shown.commands.is_empty());
    assert_eq!(count_esp_players(&[human, bot], &settings.esp), 2);
}

#[test]
fn manually_ignored_players_do_not_render_count_or_target() {
    let mut player = rig_player();
    player.control.ignored = true;
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.enemy_esp = true;

    let hidden = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(hidden.commands.is_empty());
    assert_eq!(
        count_esp_players(std::slice::from_ref(&player), &settings.esp),
        0
    );
    assert!(!allowed(
        &player,
        Vec3::default(),
        false,
        true,
        1_000.0,
        true,
        false,
    ));
}

#[test]
fn hypershot_profile_actor_reaches_legacy_targeting_with_bot_and_team_filters_off() {
    let mut player = test_player();
    player.bot = true;
    player.teammate = true;
    player.control.profile_actor = true;

    assert!(allowed(
        &player,
        Vec3::default(),
        true,
        false,
        1_000.0,
        true,
        false,
    ));
}

#[test]
fn inactive_chams_never_bypasses_legacy_wallcheck_filtering() {
    let player = rig_player();
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.wallcheck = true;
    settings.esp.chams_enabled = true;

    settings.esp.chams_through_walls = false;
    let through_walls_off = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    settings.esp.chams_through_walls = true;
    settings.esp.chams_fill = false;
    settings.esp.chams_outline = false;
    let layers_off = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(through_walls_off.commands.is_empty());
    assert!(layers_off.commands.is_empty());
}

#[test]
fn target_visuals_require_and_use_v2_target_telemetry() {
    let mut player = rig_player();
    player.key = PlayerKey {
        player_address: 77,
        generation: 1,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.target_color = "#CC5500".to_string();
    settings.esp.target_highlight = true;
    settings.esp.target_line = true;
    settings.esp.target_part_dot = true;
    settings.esp.prediction_dot = true;
    settings.esp.health_bar = false;
    settings.esp.name = false;
    settings.esp.distance = false;
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            target_player_address: Some(77),
            target_generation: Some(1),
            current_screen_point: Some(Vec2 { x: 450.0, y: 260.0 }),
            predicted_screen_point: Some(Vec2 { x: 470.0, y: 255.0 }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &state,
        None,
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Rect {
            color: [204, 85, 0, 255],
            ..
        }
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line {
            start: Vec2 { x: 400.0, y: 300.0 },
            end: Vec2 { x: 450.0, y: 260.0 },
            color: [204, 85, 0, 255],
            ..
        }
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledCircle {
            center: Vec2 { x: 470.0, y: 255.0 },
            radius: 3.0,
            color: [204, 85, 0, 255],
        }
    )));
}

#[test]
fn every_target_visual_rejects_a_reused_player_address_from_an_old_generation() {
    let mut player = rig_player();
    player.key = PlayerKey {
        player_address: 77,
        generation: 2,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = true;
    settings.esp.target_color = "#CC5500".to_string();
    settings.esp.target_highlight = true;
    settings.esp.target_line = true;
    settings.esp.target_part_dot = true;
    settings.esp.prediction_dot = true;
    settings.esp.health_bar = false;
    settings.esp.name = false;
    settings.esp.distance = false;
    settings.utilities.crosshair.enabled = true;
    settings.utilities.crosshair.dot = true;
    settings.utilities.crosshair.lines = false;
    settings.utilities.crosshair.outline = false;
    settings.utilities.crosshair.color = "#112233".to_string();
    settings.utilities.crosshair.target_color = "#CC5500".to_string();
    settings.utilities.crosshair.target_color_enabled = true;
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            target_player_address: Some(77),
            target_generation: Some(1),
            current_screen_point: Some(Vec2 { x: 450.0, y: 260.0 }),
            predicted_screen_point: Some(Vec2 { x: 470.0, y: 255.0 }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let frame = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &state,
        None,
    );

    assert!(
        validated_target(
            std::slice::from_ref(&player),
            state.combat_v2_telemetry.as_ref()
        )
        .is_none()
    );
    assert!(frame.commands.iter().all(|command| {
        match command {
            DrawCommand::TextLine { segments, .. } => segments
                .iter()
                .all(|segment| segment.color != [204, 85, 0, 255]),
            DrawCommand::Line { color, .. }
            | DrawCommand::Rect { color, .. }
            | DrawCommand::FilledRoundedRect { color, .. }
            | DrawCommand::FilledMesh { color, .. }
            | DrawCommand::Circle { color, .. }
            | DrawCommand::FilledCircle { color, .. }
            | DrawCommand::Polygon { color, .. } => *color != [204, 85, 0, 255],
            DrawCommand::AvatarCircle { .. } | DrawCommand::TextureRect { .. } => true,
        }
    }));
    assert!(frame.commands.iter().all(|command| !matches!(
        command,
        DrawCommand::Line {
            end: Vec2 { x: 450.0, y: 260.0 },
            ..
        } | DrawCommand::FilledCircle {
            center: Vec2 { x: 450.0, y: 260.0 },
            ..
        } | DrawCommand::FilledCircle {
            center: Vec2 { x: 470.0, y: 255.0 },
            ..
        }
    )));
}

#[test]
fn ability_esp_renders_when_universal_esp_is_disabled() {
    let mut player = test_player();
    player.equipped_ability = Some("Rapture".to_string());
    let bounds = test_bounds();
    let source = crate::games::game_runtime::GameFrameSource {
        profile: crate::state::GameProfile::Universal,
        roster_sequence: 7,
        roster: crate::services::players::PlayerRosterSnapshot {
            sequence: 7,
            status: crate::services::players::PlayerRosterStatus::Ready,
            players: Arc::from([player]),
            ..Default::default()
        },
        local_player: None,
        place_id: None,
        camera_forward: None,
        view_projection: test_matrix(),
        bounds,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = false;
    let ability_esp = crate::settings::BladeBallEspSettings {
        enabled: true,
        ability_esp: true,
        ability_esp_color: "#FF6B6B".to_string(),
    };

    let frame = build_runtime_frame(
        &mut UniversalEngine::default(),
        Some(&source),
        None,
        &settings,
        &ability_esp,
        true,
        bounds,
        None,
    );

    assert!(frame.commands.iter().any(|command| {
        matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments.iter().any(|segment| segment.text == "Rapture")
        )
    }));
}

#[test]
fn ability_esp_does_not_render_outside_blade_ball() {
    let mut player = test_player();
    player.equipped_ability = Some("Rapture".to_string());
    let bounds = test_bounds();
    let source = crate::games::game_runtime::GameFrameSource {
        profile: crate::state::GameProfile::Universal,
        roster_sequence: 7,
        roster: crate::services::players::PlayerRosterSnapshot {
            sequence: 7,
            status: crate::services::players::PlayerRosterStatus::Ready,
            players: Arc::from([player]),
            ..Default::default()
        },
        local_player: None,
        place_id: None,
        camera_forward: None,
        view_projection: test_matrix(),
        bounds,
    };
    let mut settings = UniversalSettings::default();
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    settings.esp.enabled = false;
    let ability_esp = crate::settings::BladeBallEspSettings {
        enabled: true,
        ability_esp: true,
        ability_esp_color: "#FF6B6B".to_string(),
    };

    let frame = build_runtime_frame(
        &mut UniversalEngine::default(),
        Some(&source),
        None,
        &settings,
        &ability_esp,
        false,
        bounds,
        None,
    );

    assert!(!frame.commands.iter().any(|command| {
        matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments.iter().any(|segment| segment.text == "Rapture")
        )
    }));
}

#[test]
fn wallcheck_never_falls_back_to_white_rectangles() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: true,
            wallcheck: true,
            visible_color: "#202020".to_string(),
            not_visible_color: "#FFFFFF".to_string(),
            health_bar: false,
            name: false,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let mut player = rig_player();
    player.visible = Some(false);
    player.part_visibility.extend(HashMap::from([
        ("Head".to_string(), false),
        ("UpperTorso".to_string(), false),
        ("LowerTorso".to_string(), false),
        ("HumanoidRootPart".to_string(), false),
    ]));

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Rect { .. } | DrawCommand::FilledRoundedRect { .. }
    )));
}

#[test]
fn wallcheck_does_not_glow_a_visible_player() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            wallcheck: true,
            box_enabled: true,
            skeleton: true,
            health_bar: false,
            name: false,
            display_name: false,
            health_text: false,
            distance: false,
            weapons: false,
            tracers: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[PlayerData {
            visible: Some(true),
            ..rig_player()
        }],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(
        frame.commands.is_empty(),
        "visible wallcheck target leaked ESP commands: {:?}",
        frame.commands
    );
}

#[test]
fn wallcheck_does_not_glow_when_core_body_parts_are_visible() {
    let mut player = rig_player();
    player.visible = Some(false);
    player.part_visibility.extend(HashMap::from([
        ("Head".to_string(), false),
        ("UpperTorso".to_string(), true),
        ("LowerTorso".to_string(), true),
        ("HumanoidRootPart".to_string(), true),
    ]));
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            wallcheck: true,
            box_enabled: true,
            health_bar: false,
            name: false,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledCircle { color, .. }
            | DrawCommand::FilledRoundedRect { color, .. }
            | DrawCommand::Polygon { color, .. }
            if color[3] == 48 || color[3] == 176
    )));
}

#[test]
fn prediction_matches_the_recovered_axis_split() {
    let settings = UniversalAimbotSettings {
        prediction_enabled: true,
        prediction_time_x: 20.0,
        prediction_time_y: 40.0,
        ..Default::default()
    };
    let predicted = predict_aim_position(
        Vec3 {
            x: 10.0,
            y: 20.0,
            z: 30.0,
        },
        Some(Vec3 {
            x: 5.0,
            y: -2.0,
            z: 10.0,
        }),
        &settings,
        0,
    );

    assert_eq!(
        predicted,
        Vec3 {
            x: 11.0,
            y: 19.2,
            z: 32.0,
        }
    );
}

#[test]
fn username_and_display_name_share_one_clean_row() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            name: true,
            display_name: true,
            health_bar: false,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let labels = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::TextLine { segments, size, .. } => {
                Some((segments[0].text.as_str(), *size))
            }
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(labels, vec![("Target · Target Display", 10.0)]);
}

#[test]
fn esp_info_pills_share_one_aligned_row() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: true,
            display_name: false,
            health_bar: false,
            health_text: true,
            distance: true,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let labels = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::TextLine {
                position,
                segments,
                size,
                font,
                outline,
                ..
            } => Some((segments[0].text.as_str(), *position, *size, *font, *outline)),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        labels.iter().map(|label| label.0).collect::<Vec<_>>(),
        vec!["80", "Target", "7m"]
    );
    assert!(labels.iter().all(|label| (label.2 - 10.0).abs() < 0.001));
    assert!(labels.iter().all(|label| label.1.y == labels[0].1.y));
    assert!(labels[0].1.x < labels[1].1.x && labels[1].1.x < labels[2].1.x);
    assert!(
        labels
            .iter()
            .all(|label| { label.3 == crate::shared::frame::TextFont::InterMedium && !label.4 })
    );
}

#[test]
fn small_esp_text_shadow_uses_the_same_effective_size_as_its_foreground() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: true,
            display_name: false,
            health_bar: false,
            health_text: false,
            distance: false,
            weapons: false,
            font_size: 8.0,
            text_shadow: true,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let text = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::TextLine {
                position,
                segments,
                size,
                ..
            } => Some((*position, segments[0].color, *size)),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(text.len(), 2);
    assert_eq!(text[0].2, 8.0);
    assert_eq!(text[1].2, 8.0);
    assert_eq!(text[0].1, [0, 0, 0, 180]);
    assert_eq!(text[1].1, [255, 255, 255, 255]);
    assert_eq!(text[0].0.x, text[1].0.x + 1.0);
    assert_eq!(text[0].0.y, text[1].0.y + 1.0);
}

#[test]
fn esp_info_pills_keep_spacing_and_user_colors() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: true,
            display_name: false,
            health_bar: false,
            health_text: true,
            health_bar_color: "#2FD4B1".to_string(),
            distance: true,
            visible_color: "#FF3344".to_string(),
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let pills = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::FilledRoundedRect {
                min,
                max,
                radius,
                color: [8, 9, 10, 232],
            } => Some((*min, *max, *radius)),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(pills.len(), 3);
    assert!(
        pills
            .iter()
            .all(|(min, max, radius)| (max.y - min.y - 18.0).abs() < 0.001
                && (*radius - 9.0).abs() < 0.001
                && min.y == pills[0].0.y
                && max.y == pills[0].1.y)
    );
    assert!((pills[1].0.x - pills[0].1.x - 4.0).abs() < 0.001);
    assert!((pills[2].0.x - pills[1].1.x - 4.0).abs() < 0.001);
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledMesh {
            color: [47, 212, 177, 255],
            ..
        }
    )));
    assert!(
        frame
            .commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::TextLine { segments, .. } => Some(&segments[0].color),
                _ => None,
            })
            .all(|color| *color == [255, 255, 255, 255])
    );
}

#[test]
fn username_pill_uses_the_cached_roblox_avatar() {
    let user_id = 9_001;
    crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
        key: user_id,
        width: 1,
        height: 1,
        pixels: std::sync::Arc::from([255, 255, 255, 255]),
    });
    let mut player = test_player();
    player.user_id = Some(user_id);
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: true,
            display_name: false,
            health_bar: false,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::AvatarCircle {
            image: Some(image),
            ..
        } if image.key == user_id
    )));
}

#[test]
fn weapon_keeps_own_pill_below_distance_row() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: false,
            display_name: false,
            health_bar: false,
            health_text: false,
            distance: true,
            weapons: true,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let labels = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::TextLine { segments, size, .. } => {
                Some((segments[0].text.as_str(), *size))
            }
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(labels, vec![("7m", 10.0), ("Unarmed", 10.0)]);
}

#[test]
fn box_and_health_bar_have_crisp_outlines() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: true,
            name: false,
            display_name: false,
            health_bar: true,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let box_outlines = frame
        .commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::Rect { .. }))
        .count();
    let health_layers = frame
        .commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
        .count();

    assert_eq!(box_outlines, 2);
    assert_eq!(health_layers, 3);
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Rect { color: [0, 0, 0, _], thickness, .. } if *thickness >= 2.5
    )));
}

#[test]
fn health_bar_hugs_the_leftmost_avatar_edge() {
    let mut player = rig_player();
    for name in ["LeftUpperArm", "LeftLowerArm", "LeftHand"] {
        player.parts.get_mut(name).unwrap().x = -2.0;
    }
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: false,
            display_name: false,
            health_bar: true,
            health_text: false,
            distance: false,
            weapons: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    let health_right = frame
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::FilledRoundedRect {
                max,
                color: [0, 0, 0, 220],
                ..
            } => Some(max.x),
            _ => None,
        })
        .unwrap();

    assert!((health_right - 310.0).abs() < 0.001);
}

#[test]
fn prediction_compensates_snapshot_age_but_caps_extrapolation() {
    let settings = UniversalAimbotSettings {
        prediction_enabled: true,
        ..Default::default()
    };
    let velocity = Some(Vec3 {
        x: 100.0,
        ..Default::default()
    });

    assert_eq!(prediction_age_ms(1_000, 1_015), 15);
    assert_eq!(prediction_age_ms(1_000, 2_000), 20);
    assert_eq!(prediction_age_ms(0, 2_000), 0);
    assert_eq!(
        predict_aim_position(Vec3::default(), velocity, &settings, 50).x,
        2.0
    );
}

#[test]
fn prediction_rejects_non_finite_velocity() {
    let settings = UniversalAimbotSettings {
        prediction_enabled: true,
        prediction_time_x: 100.0,
        ..Default::default()
    };

    assert_eq!(
        predict_aim_position(
            Vec3 {
                x: 4.0,
                ..Default::default()
            },
            Some(Vec3 {
                x: f32::INFINITY,
                ..Default::default()
            }),
            &settings,
            10,
        ),
        Vec3 {
            x: 4.0,
            ..Default::default()
        }
    );
}

#[test]
fn fall_controls_have_real_prediction_effects() {
    let velocity = Some(Vec3 {
        y: -10.0,
        ..Default::default()
    });
    let base = UniversalAimbotSettings {
        prediction_enabled: true,
        prediction_time_y: 100.0,
        ..Default::default()
    };
    let dampened = predict_aim_position(
        Vec3::default(),
        velocity,
        &UniversalAimbotSettings {
            dampen_fall: true,
            dampen_fall_multiplier: 0.5,
            ..base.clone()
        },
        0,
    );
    assert_eq!(dampened.y, -12.0);

    let multiplied = predict_aim_position(
        Vec3::default(),
        velocity,
        &UniversalAimbotSettings {
            fall_multiplier_enabled: true,
            fall_multiplier_value: 2.0,
            ..base.clone()
        },
        0,
    );
    assert_eq!(multiplied.y, -12.0);

    let inverted = predict_aim_position(
        Vec3::default(),
        velocity,
        &UniversalAimbotSettings {
            invert_fall: true,
            invert_fall_multiplier: 2.0,
            ..base.clone()
        },
        0,
    );
    assert_eq!(inverted.y, -8.0);

    let stacked = predict_aim_position(
        Vec3::default(),
        velocity,
        &UniversalAimbotSettings {
            dampen_fall: true,
            dampen_fall_multiplier: 0.5,
            fall_multiplier_enabled: true,
            fall_multiplier_value: 2.0,
            invert_fall: true,
            invert_fall_multiplier: 2.0,
            ..base
        },
        0,
    );
    assert_eq!(stacked.y, -12.0);
}

#[test]
fn legacy_prediction_math_stays_frozen_for_rollback_only() {
    assert_eq!(
        prediction_factors(
            20.0,
            40.0,
            UniversalPredictionType::Linear,
            UniversalPredictionMathMode::Multiply,
        ),
        (0.2, 0.4)
    );
    assert_eq!(
        prediction_factors(
            20.0,
            25.0,
            UniversalPredictionType::Linear,
            UniversalPredictionMathMode::Divide,
        ),
        (5.0, 4.0)
    );
    assert_eq!(
        prediction_factors(
            50.0,
            25.0,
            UniversalPredictionType::Exponential,
            UniversalPredictionMathMode::Multiply,
        ),
        (0.25, 0.0625)
    );
    assert_eq!(
        prediction_factors(
            0.0,
            0.0,
            UniversalPredictionType::Exponential,
            UniversalPredictionMathMode::Divide,
        ),
        (0.0, 0.0)
    );
}

#[test]
fn hitchance_roll_is_bounded_and_repeatable() {
    let roll = hitchance_roll(42, 0x1234);

    assert!((1..=100).contains(&roll));
    assert_eq!(roll, hitchance_roll(42, 0x1234));
}

#[test]
fn configured_missing_bone_is_rejected_instead_of_silently_replaced() {
    let player = test_player();
    let settings = UniversalAimbotSettings {
        target_bone: crate::settings::UniversalAimPart::UpperTorso,
        ..Default::default()
    };

    assert!(
        project_target(
            &player,
            Vec3::default(),
            test_matrix(),
            test_bounds(),
            &settings,
            screen_center(test_bounds()),
            true,
            1,
        )
        .is_none()
    );
}

#[test]
fn blocked_triggerbot_does_not_consume_the_target_latch() {
    let player = test_player();
    let mut engine = UniversalEngine::default();
    let settings = UniversalTriggerbotSettings {
        threshold: 40.0,
        ..Default::default()
    };

    engine.update_triggerbot(
        &[player],
        Vec3::default(),
        test_matrix(),
        test_bounds(),
        screen_center(test_bounds()),
        None,
        &settings,
        true,
        false,
        false,
        false,
        Duration::from_millis(8),
        Instant::now(),
        1,
    );

    assert_eq!(engine.state.triggerbot_status, "input_blocked");
    assert_eq!(engine.trigger_fired, None);
}

#[test]
fn aim_logic_switches_between_world_and_cursor_distance() {
    let closest_player = test_player();
    let mut closest_cursor = test_player();
    closest_cursor.address = 0x5678;
    let closest_player = ProjectedTarget {
        player: &closest_player,
        bone: UniversalAimPart::Head,
        predicted_world: Vec3::default(),
        predicted_screen: Vec2::default(),
        screen_distance: 80.0,
        world_distance: 10.0,
    };
    let closest_cursor = ProjectedTarget {
        player: &closest_cursor,
        bone: UniversalAimPart::Head,
        predicted_world: Vec3::default(),
        predicted_screen: Vec2::default(),
        screen_distance: 5.0,
        world_distance: 100.0,
    };

    assert!(
        aim_metric(&closest_player, UniversalAimLogic::ClosestPlayer)
            < aim_metric(&closest_cursor, UniversalAimLogic::ClosestPlayer)
    );
    assert!(
        aim_metric(&closest_cursor, UniversalAimLogic::ClosestToFov)
            < aim_metric(&closest_player, UniversalAimLogic::ClosestToFov)
    );
}

#[test]
fn recovered_part_modes_support_r6_random_and_closest_part() {
    let mut player = test_player();
    let torso = Vec3 {
        x: 2.0,
        y: 2.0,
        z: 0.0,
    };
    player.parts.insert("Torso".to_string(), torso);

    assert_eq!(
        fixed_part(&player, UniversalAimPart::UpperTorso),
        Some(torso)
    );
    assert_eq!(
        select_part(
            &player,
            UniversalAimPart::ClosestPart,
            test_matrix(),
            test_bounds(),
            screen_center(test_bounds()),
            1,
        ),
        Some(Vec3::default())
    );
    let random = select_part(
        &player,
        UniversalAimPart::Random,
        test_matrix(),
        test_bounds(),
        screen_center(test_bounds()),
        12,
    );
    assert!(random.is_some());
    assert_eq!(
        random,
        select_part(
            &player,
            UniversalAimPart::Random,
            test_matrix(),
            test_bounds(),
            screen_center(test_bounds()),
            12,
        )
    );
}

#[test]
fn airpart_uses_vertical_velocity_threshold() {
    let mut player = test_player();
    player.root_velocity = Some(Vec3 {
        y: 6.1,
        ..Default::default()
    });
    let target = project_target(
        &player,
        Vec3::default(),
        test_matrix(),
        test_bounds(),
        &UniversalAimbotSettings {
            target_bone: UniversalAimPart::Head,
            airpart_enabled: true,
            air_target_bone: UniversalAimPart::HumanoidRootPart,
            ..Default::default()
        },
        screen_center(test_bounds()),
        true,
        1,
    )
    .unwrap();

    assert_eq!(target.predicted_world, Vec3::default());
}

#[test]
fn camera_rotation_math_keeps_recovered_look_at_basis() {
    let identity = Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let look_at = look_at_rotation(
        Vec3::default(),
        Vec3 {
            z: -1.0,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(look_at, identity);

    let quaternion = quaternion_from_matrix(identity).unwrap();
    assert_eq!(matrix_from_quaternion(quaternion), identity);
    assert_eq!(slerp(quaternion, quaternion, 0.25), quaternion);
}

#[test]
fn esp_line_uses_the_simple_fixed_origin_and_width() {
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: false,
            name: false,
            health_bar: false,
            distance: false,
            tracers: true,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line { start, thickness, .. }
            if *start == Vec2 { x: 400.0, y: 600.0 } && (*thickness - 1.0).abs() < 0.001
    )));
}

#[test]
fn offscreen_indicator_suppresses_regular_player_primitives() {
    let mut player = test_player();
    for position in player.parts.values_mut() {
        position.x = 20.0;
    }
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            indicator: true,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    settings.esp.offscreen_style = "minimal_chevron".to_string();
    let minimal = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(
        minimal
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Line { .. }))
    );
    assert!(
        minimal
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::TextLine { .. }))
    );
    assert!(
        !minimal
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );

    settings.esp.offscreen_style = "avatar_chip".to_string();
    let avatar = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(
        avatar
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::AvatarCircle { .. }))
    );
    assert!(
        avatar
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
    );

    settings.esp.offscreen_style = "segmented_arc".to_string();
    let segmented = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(
        segmented
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Polygon { .. }))
            .count()
            >= 10
    );
    assert!(
        !segmented
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );
}

#[test]
fn esp_keeps_a_partial_avatar_when_its_center_crosses_the_screen_edge() {
    let mut player = test_player();
    for (name, position) in &mut player.parts {
        position.x = 10.2;
        player.part_sizes.insert(
            name.clone(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 2.0,
            },
        );
    }
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_enabled: true,
            indicator: false,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;
    let partial = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(
        partial
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );
    for position in player.parts.values_mut() {
        position.x = 20.0;
    }
    let outside = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );
    assert!(outside.commands.is_empty());
}

#[test]
fn runtime_frame_keeps_the_visibility_enriched_snapshot() {
    let mut raw = test_player();
    raw.visible = None;
    raw.part_visibility.clear();

    let mut enriched = raw.clone();
    enriched.visible = Some(false);
    enriched.part_visibility.insert("Head".to_string(), false);

    let mut engine = UniversalEngine::default();
    engine.render_players = Some((7, vec![enriched].into()));

    let players = engine
        .render_players
        .as_ref()
        .map(|(_, players)| players.as_ref())
        .unwrap_or(std::slice::from_ref(&raw));

    assert_eq!(players[0].visible, Some(false));
    assert_eq!(players[0].part_visibility.get("Head"), Some(&false));
}

#[test]
fn esp_waits_for_confirmed_occlusion() {
    let mut player = test_player();
    player.visible = None;
    player.part_visibility.clear();
    let mut settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            wallcheck: true,
            ..Default::default()
        },
        ..Default::default()
    };
    settings.aimbot.show_fov_circle = false;
    settings.silent_aim.show_fov_circle = false;

    let frame = build_frame(
        std::slice::from_ref(&player),
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert_eq!(count_esp_players(&[player], &settings.esp), 1);
    assert!(frame.commands.is_empty());
}

#[test]
fn combat_filters_make_health_optional_but_visibility_fail_closed() {
    let mut player = test_player();
    player.health = 0.0;
    player.visible = None;
    player.part_visibility.clear();

    assert!(allowed(
        &player,
        Vec3::default(),
        true,
        true,
        100.0,
        false,
        false,
    ));
    assert!(!allowed(
        &player,
        Vec3::default(),
        true,
        true,
        100.0,
        true,
        false,
    ));
    assert!(!part_is_visible(&player, UniversalAimPart::Head));
}

#[test]
fn visibility_segment_uses_oriented_box_geometry() {
    let identity = Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let obstacle = VisibilityObb::fixture(
        1,
        1,
        true,
        true,
        None,
        Vec3 {
            z: 5.0,
            ..Default::default()
        },
        identity,
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 2.0,
        },
    );

    assert!(segment_intersects_obb(
        Vec3::default(),
        Vec3 {
            z: 10.0,
            ..Default::default()
        },
        obstacle,
    ));
    assert!(!segment_intersects_obb(
        Vec3 {
            x: 3.0,
            ..Default::default()
        },
        Vec3 {
            x: 3.0,
            z: 10.0,
            ..Default::default()
        },
        obstacle,
    ));
}

#[test]
fn resolver_uses_five_sample_median_and_flags_spikes() {
    let samples = VecDeque::from([
        Vec3 {
            x: 9.0,
            y: 1.0,
            z: 2.0,
        },
        Vec3 {
            x: 10.0,
            y: 1.0,
            z: 2.0,
        },
        Vec3 {
            x: 11.0,
            y: 1.0,
            z: 2.0,
        },
        Vec3 {
            x: 12.0,
            y: 1.0,
            z: 2.0,
        },
        Vec3 {
            x: 200.0,
            y: 1.0,
            z: 2.0,
        },
    ]);
    let median = median_velocity(&samples);

    assert_eq!(
        median,
        Vec3 {
            x: 11.0,
            y: 1.0,
            z: 2.0
        }
    );
    assert!(velocity_is_spike(
        Vec3 {
            x: 200.0,
            ..Default::default()
        },
        median,
    ));

    let mut resolver = VelocityResolver::default();
    let mut player = test_player();
    for x in [9.0, 10.0, 11.0] {
        player.root_velocity = Some(Vec3 {
            x,
            ..Default::default()
        });
        resolver.sample(std::slice::from_ref(&player));
    }
    player.root_velocity = Some(Vec3 {
        x: 200.0,
        ..Default::default()
    });
    resolver.sample(std::slice::from_ref(&player));
    let resolved = resolver.resolved_players(&[player]);

    assert_eq!(resolved[0].root_velocity.unwrap().x, 10.0);
}

#[test]
fn aimbot_smoothness_is_independent_per_axis() {
    let horizontal = smooth_axis_factor(true, 0.2, 1.0);
    let vertical = smooth_axis_factor(true, 0.8, 1.0);

    assert!(horizontal > vertical);
    assert_eq!(smooth_axis_factor(false, 0.99, 1.5), 1.5);
}

#[test]
fn aimbot_smoothing_keeps_the_same_trajectory_across_control_rates() {
    let full = smooth_axis_factor_dt(true, 0.35, 1.0, Duration::from_millis(4));
    let half = smooth_axis_factor_dt(true, 0.35, 1.0, Duration::from_millis(2));
    let full_remaining = 1.0 - full;
    let two_half_remaining = (1.0 - half).powi(2);

    assert!((full - smooth_axis_factor(true, 0.35, 1.0)).abs() < 0.000_001);
    assert!((full_remaining - two_half_remaining).abs() < 0.000_001);
}

#[test]
fn visibility_work_only_runs_when_a_wallcheck_consumer_needs_it() {
    let mut settings = UniversalSettings::default();
    settings.aimbot.wallcheck = false;
    settings.silent_aim.wallcheck = false;
    settings.triggerbot.wallcheck = false;
    settings.esp.enabled = false;
    settings.esp.wallcheck = false;

    assert!(!visibility_required(
        &settings,
        UniversalActivity::default()
    ));

    settings.triggerbot.wallcheck = true;
    assert!(!visibility_required(
        &settings,
        UniversalActivity::default()
    ));
    assert!(visibility_required(
        &settings,
        UniversalActivity {
            triggerbot: true,
            ..Default::default()
        }
    ));

    settings.combat_v2.runtime_mode = UniversalCombatRuntimeMode::V2;
    settings.triggerbot.wallcheck = false;
    settings.combat_v2.trigger.targeting.wallcheck = true;
    assert!(visibility_required(
        &settings,
        UniversalActivity {
            triggerbot: true,
            ..Default::default()
        }
    ));

    settings.combat_v2.runtime_mode = UniversalCombatRuntimeMode::Shadow;
    settings.combat_v2.trigger.targeting.wallcheck = false;
    settings.triggerbot.wallcheck = true;
    assert!(visibility_required(
        &settings,
        UniversalActivity {
            triggerbot: true,
            ..Default::default()
        }
    ));
}

#[test]
fn trigger_hitbox_multiplier_expands_projected_bounds() {
    let mut player = test_player();
    player.parts.insert(
        "LeftHand".to_string(),
        Vec3 {
            x: -1.0,
            ..Default::default()
        },
    );
    player.parts.insert(
        "RightHand".to_string(),
        Vec3 {
            x: 1.0,
            ..Default::default()
        },
    );
    let crosshair = Vec2 { x: 470.0, y: 300.0 };

    assert!(!trigger_hitbox_contains(
        &player,
        test_matrix(),
        test_bounds(),
        crosshair,
        1.0,
        0.0,
    ));
    assert!(trigger_hitbox_contains(
        &player,
        test_matrix(),
        test_bounds(),
        crosshair,
        2.0,
        0.0,
    ));
}

#[test]
fn silent_redirect_keeps_camera_rotation_unchanged() {
    let rotation = Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let point = redirect_point(
        Vec3::default(),
        rotation,
        Vec3 {
            x: 3.0,
            z: -4.0,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(
        point,
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: -5.0
        }
    );
    assert_eq!(rotation.data, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn mouse_hook_recursion_marker_is_ignored() {
    assert!(hook_ignores(1, 0));
    assert!(hook_ignores(0, __synthetic_mouse_marker));
    assert!(!hook_ignores(0, 0));
}

#[test]
fn silent_restore_rejects_reused_part_addresses_from_a_new_generation() {
    let mut player = test_player();
    player.key = PlayerKey {
        player_address: player.address,
        generation: 7,
    };
    player.character_address = 0x4000;

    assert!(silent_identity_matches(
        &[player.clone()],
        player.key,
        player.character_address,
        0x2000,
    ));
    assert!(!silent_identity_matches(
        &[PlayerData {
            key: PlayerKey {
                generation: 8,
                ..player.key
            },
            ..player.clone()
        }],
        player.key,
        player.character_address,
        0x2000,
    ));
}

#[test]
fn silent_restore_stops_after_three_attempts_or_deadline() {
    let now = Instant::now();

    assert!(restore_retry_allowed(
        1,
        now,
        now + Duration::from_millis(25)
    ));
    assert!(!restore_retry_allowed(
        3,
        now,
        now + Duration::from_millis(25)
    ));
    assert!(!restore_retry_allowed(
        1,
        now,
        now - Duration::from_millis(1)
    ));
}

#[test]
fn exact_scene_build_only_runs_in_the_present_path() {
    let source = include_str!("visuals.services.rs");
    let update_start = source.find("pub(crate) fn update_runtime(").unwrap();
    let frame_start = source.find("pub(crate) fn build_runtime_frame(").unwrap();
    let frame_end = source.find("fn apply_exact_build(").unwrap();
    let update = &source[update_start..frame_start];
    let frame = &source[frame_start..frame_end];

    assert!(!update.contains("exact_scene.build("));
    assert_eq!(frame.matches("exact_scene.build(").count(), 1);
}

#[test]
fn v2_overlay_draws_fov_prediction_and_selected_shape_from_real_telemetry() {
    let mut settings = UniversalSettings::default();
    settings.combat_v2.runtime_mode = UniversalCombatRuntimeMode::V2;
    settings.combat_v2.aimbot.binding.enabled = true;
    settings.combat_v2.aimbot.targeting.fov.circle_visible = true;
    settings.combat_v2.aimbot.targeting.fov.unit = crate::settings::UniversalFovUnit::Pixels;
    settings.combat_v2.aimbot.targeting.fov.radius = 123.0;
    settings.combat_v2.aimbot.targeting.fov.thickness = 2.5;
    settings.combat_v2.aimbot.targeting.fov.opacity = 0.4;
    settings.combat_v2.aimbot.targeting.prediction.debug_point = true;
    settings.combat_v2.trigger.binding.enabled = false;
    settings.combat_v2.silent.binding.enabled = false;
    let state = UniversalStateDto {
        combat_v2_telemetry: Some(TargetingTelemetryDto {
            frame_id: 41,
            target_player_address: Some(77),
            target_generation: Some(1),
            channel: Some(CombatTargetChannel::Aimbot),
            current_screen_point: Some(Vec2 { x: 390.0, y: 300.0 }),
            predicted_screen_point: Some(Vec2 { x: 420.0, y: 305.0 }),
            trajectory_screen_points: vec![
                Vec2 { x: 400.0, y: 300.0 },
                Vec2 { x: 410.0, y: 290.0 },
                Vec2 { x: 420.0, y: 305.0 },
            ],
            selected_shape_min: Some(Vec2 { x: 380.0, y: 270.0 }),
            selected_shape_max: Some(Vec2 { x: 430.0, y: 340.0 }),
            selected_shape_points: vec![
                Vec2 { x: 400.0, y: 270.0 },
                Vec2 { x: 430.0, y: 300.0 },
                Vec2 { x: 400.0, y: 340.0 },
                Vec2 { x: 380.0, y: 300.0 },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let combat_frame = CombatFrame {
        frame_id: 41,
        timestamp_qpc: Duration::from_millis(1_000),
        process: CombatProcessIdentity {
            pid: 77,
            generation: 4,
            image_identity: 9,
        },
        settings_revision: 3,
        world_sequence: 9,
        world_timestamp_qpc: Duration::from_millis(1_000),
        viewport_generation: 2,
        viewport_anchor_mode: ViewportAnchorMode::Free,
        viewport_timestamp_qpc: Duration::from_millis(1_000),
        visibility_generation: 5,
        visibility_timestamp_qpc: Duration::from_millis(1_000),
        render_interval: Duration::from_millis(4),
        control_interval: Duration::from_millis(4),
        matrix: Mat4::default(),
        bounds: test_bounds(),
        anchor: Vec2 { x: 400.0, y: 300.0 },
        crosshair_anchor: Vec2 { x: 400.0, y: 300.0 },
        cursor_anchor: Some(Vec2 { x: 410.0, y: 310.0 }),
        camera_position: Vec3::default(),
        camera_forward: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
        camera_address: 500,
        camera_rotation: Mat3::default(),
        local_position: Vec3::default(),
        ping_ms: Some(40.0),
        ping_timestamp_qpc: Some(Duration::from_millis(1_000)),
        physical_mouse_down: false,
        physical_events: Arc::from([]),
        capabilities: CombatCapabilities::all(),
        players: Arc::from([{
            let mut player = rig_player();
            player.key = PlayerKey {
                player_address: 77,
                generation: 1,
            };
            player
        }]),
        target_allowed: None,
        screen_targets_only: false,
        aim_mouse: None,
    };
    let mut render = RenderFrame {
        width: 800,
        height: 600,
        commands: Vec::new(),
        exact_scene: None,
        world_scene: None,
    };

    let target = validated_target(
        combat_frame.players.as_ref(),
        state.combat_v2_telemetry.as_ref(),
    );
    draw_combat_v2_overlay(&mut render, &combat_frame, &settings, target);

    assert!(render.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Circle {
            color,
            radius,
            thickness,
            ..
        } if (*radius - 123.0).abs() < 0.001
            && (*thickness - 2.5).abs() < 0.001
            && color[3] == 102
    )));
    assert_eq!(
        render
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Line { .. }))
            .count(),
        7
    );
    assert!(
        !render
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );
    assert!(
        render
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledCircle { .. }))
    );

    let mut engine = UniversalEngine::default();
    let mut silent = settings.combat_v2.silent.clone();
    engine.state.silent_aim_active = true;
    silent.binding.enabled = true;
    silent.targeting.fov.circle_visible = true;
    silent.targeting.fov.radius = 77.0;
    silent.targeting.fov.filled = false;
    silent.targeting.fov.glow = false;
    render.commands.clear();
    draw_silent_fov(&engine, &mut render, &silent);
    assert!(
        render.commands.is_empty(),
        "a profile FOV needs the shared combat viewport"
    );
    engine.combat_frame_v2 = Some(combat_frame);
    draw_silent_fov(&engine, &mut render, &silent);
    assert!(
        matches!(render.commands.as_slice(), [DrawCommand::Circle { center, radius, .. }]
        if *center == Vec2 { x: 400.0, y: 300.0 } && *radius == 77.0)
    );
    render.commands.clear();
    silent.binding.enabled = false;
    draw_silent_fov(&engine, &mut render, &silent);
    assert!(render.commands.is_empty());
    silent.binding.enabled = true;
    silent.targeting.fov.circle_visible = false;
    draw_silent_fov(&engine, &mut render, &silent);
    assert!(render.commands.is_empty());
    silent.targeting.fov.circle_visible = true;
    render.width += 1;
    draw_silent_fov(&engine, &mut render, &silent);
    assert!(
        render.commands.is_empty(),
        "resizing cannot reuse the old viewport"
    );
}
