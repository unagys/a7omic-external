use std::collections::HashMap;

use crate::settings::UniversalEspStyle;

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
        ..Default::default()
    }
}

fn external_2_player() -> PlayerData {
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
    player
}

#[test]
fn external2_draws_part_silhouette_and_ignores_standard_decorations() {
    let settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            style: UniversalEspStyle::External2,
            box_enabled: false,
            box_fill: true,
            box_glow: true,
            chams: true,
            glow: true,
            health_bar: false,
            skeleton: true,
            tracers: true,
            sonar: true,
            indicator: true,
            name: false,
            health_text: false,
            distance: false,
            weapons: false,
            flags: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let frame = build_frame(
        &[external_2_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Line { .. }))
    );
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledCircle { color, .. } if *color == [255, 90, 99, 176]
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Rect { color, thickness, .. }
            if *color == [32, 32, 32, 232] && (*thickness - 1.0).abs() < 0.001
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledRect { color, .. } if *color == [53, 197, 107, 255]
    )));
    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Polygon { .. } | DrawCommand::Polyline { .. } | DrawCommand::Circle { .. }
    )));
}

#[test]
fn external2_does_not_fallback_to_a_red_box_when_limbs_are_missing() {
    let settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            style: UniversalEspStyle::External2,
            name: false,
            health_text: false,
            distance: false,
            weapons: false,
            flags: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledCircle { .. }))
    );
    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FilledRect { color, .. } if *color == [255, 90, 99, 176]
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
    );
    assert_eq!(stacked.y, -12.0);
}

#[test]
fn prediction_modes_match_recovered_percent_math() {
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
fn bezier_tracer_keeps_exact_endpoints() {
    let start = Vec2 { x: 10.0, y: 20.0 };
    let end = Vec2 { x: 80.0, y: 120.0 };
    let points = bezier_points(start, end, 0.7);

    assert_eq!(points.len(), 17);
    assert_eq!(points.first().copied(), Some(start));
    assert_eq!(points.last().copied(), Some(end));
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
        &settings,
        true,
        false,
        false,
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
        predicted_world: Vec3::default(),
        predicted_screen: Vec2::default(),
        screen_distance: 80.0,
        world_distance: 10.0,
    };
    let closest_cursor = ProjectedTarget {
        player: &closest_cursor,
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
        y: 6.0,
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
fn esp_numeric_controls_change_the_generated_primitives() {
    let settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            box_type: UniversalBoxType::Corner,
            name: false,
            health_bar: false,
            distance: false,
            tracers: true,
            tracer_origin: UniversalTracerOrigin::Custom,
            tracer_thickness: 2.5,
            origin_x: 0.25,
            origin_y: 0.75,
            sonar: true,
            sonar_base_radius: 10.0,
            sonar_pulse_multiplier: 2.0,
            sonar_thickness: 3.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let state = UniversalStateDto {
        updated_at_ms: 500,
        ..Default::default()
    };

    let frame = build_frame(
        &[test_player()],
        test_matrix(),
        test_bounds(),
        &settings,
        &state,
        None,
    );

    assert!(
        !frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line { start, thickness, .. }
            if *start == Vec2 { x: 200.0, y: 450.0 } && (*thickness - 2.5).abs() < 0.001
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Circle { radius, thickness, .. }
            if (*radius - 20.0).abs() < 0.001 && (*thickness - 3.0).abs() < 0.001
    )));
}

#[test]
fn offscreen_indicator_suppresses_regular_player_primitives() {
    let mut player = test_player();
    for position in player.parts.values_mut() {
        position.x = 20.0;
    }
    let settings = UniversalSettings {
        esp: UniversalEspSettings {
            enabled: true,
            indicator: true,
            ..Default::default()
        },
        ..Default::default()
    };

    let frame = build_frame(
        &[player],
        test_matrix(),
        test_bounds(),
        &settings,
        &UniversalStateDto::default(),
        None,
    );

    assert_eq!(frame.commands.len(), 1);
    assert!(matches!(frame.commands[0], DrawCommand::Polygon { .. }));
}
