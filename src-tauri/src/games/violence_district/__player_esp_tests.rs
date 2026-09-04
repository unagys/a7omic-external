use super::*;
use crate::services::players::PlayerKey;
use crate::shared::frame::TextFont;
use crate::shared::shared_math::Vec3;
use std::sync::Arc;

fn roster(team: &str) -> PlayerRosterSnapshot {
    let mut player = PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
        character_address: 11,
        name: "Fixture".to_string(),
        team_name: Some(team.to_string()),
        health: 60.0,
        max_health: 100.0,
        distance: 24.0,
        sequence: 7,
        updated_at_ms: 1_000,
        ..Default::default()
    };
    for part in __R6_SKELETON.iter().copied().chain(["HumanoidRootPart"]) {
        player.parts.insert(part.to_string(), Vec3::default());
    }
    player.parts.get_mut("Head").unwrap().y = 0.5;
    player.part_sizes.insert(
        "Head".to_string(),
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    );
    player.part_sizes.insert(
        "HumanoidRootPart".to_string(),
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 1.0,
        },
    );
    PlayerRosterSnapshot {
        sequence: 7,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([player]),
        ..Default::default()
    }
}

fn settings() -> ViolenceDistrictVisualSettings {
    ViolenceDistrictVisualSettings {
        esp: true,
        name: false,
        health_bar: false,
        player_distance: false,
        survivor_avatar: false,
        survivor_display_name: false,
        killer_avatar: false,
        killer_display_name: false,
        facing_direction: false,
        ..Default::default()
    }
}

fn frame(roster: &PlayerRosterSnapshot, settings: &ViolenceDistrictVisualSettings) -> RenderFrame {
    let mut matrix = Mat4::default();
    matrix.data[0] = 0.2;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    build_frame(
        roster,
        matrix,
        WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        },
        settings,
        1_000,
    )
}

fn labels(frame: &RenderFrame, text: &str) -> usize {
    frame.commands.iter().filter(|command| matches!(command,
        DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == text)
    )).count()
}

#[test]
fn known_roles_honor_each_generic_toggle_independently() {
    for (team, role) in [("Survivors", "Survivor"), ("Killer", "Killer")] {
        let roster = roster(team);
        let base = settings();
        assert!(frame(&roster, &base).commands.is_empty());

        let full = frame(
            &roster,
            &ViolenceDistrictVisualSettings {
                box_enabled: true,
                ..base.clone()
            },
        );
        assert_eq!(full.commands.len(), 1);
        assert!(matches!(full.commands[0], DrawCommand::Rect { .. }));
        let corner = frame(
            &roster,
            &ViolenceDistrictVisualSettings {
                box_enabled: true,
                box_mode: ViolenceDistrictBoxMode::Corner,
                ..base.clone()
            },
        );
        assert_eq!(corner.commands.len(), 8);
        assert!(
            corner
                .commands
                .iter()
                .all(|command| matches!(command, DrawCommand::Line { .. }))
        );

        let skeleton = frame(
            &roster,
            &ViolenceDistrictVisualSettings {
                skeleton: true,
                skeleton_thickness: 2.5,
                ..base.clone()
            },
        );
        assert_eq!(skeleton.commands.len(), 5);
        assert!(
            skeleton
                .commands
                .iter()
                .all(|command| matches!(command, DrawCommand::Line { thickness: 2.5, .. }))
        );
        let tracer = frame(
            &roster,
            &ViolenceDistrictVisualSettings {
                tracer: true,
                tracer_thickness: 2.0,
                ..base.clone()
            },
        );
        assert_eq!(tracer.commands.len(), 1);
        assert!(matches!(
            tracer.commands[0],
            DrawCommand::Line {
                start: Vec2 { x: 400.0, y: 500.0 },
                thickness: 2.0,
                ..
            }
        ));

        assert_eq!(
            labels(
                &frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        name: true,
                        survivor_display_name: true,
                        killer_display_name: true,
                        ..base.clone()
                    }
                ),
                "Fixture"
            ),
            1
        );
        assert_eq!(
            labels(
                &frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        role: true,
                        ..base.clone()
                    }
                ),
                role
            ),
            1
        );
        assert_eq!(
            labels(
                &frame(
                    &roster,
                    &ViolenceDistrictVisualSettings {
                        player_distance: true,
                        ..base.clone()
                    }
                ),
                "7m"
            ),
            1
        );
        assert_eq!(
            frame(
                &roster,
                &ViolenceDistrictVisualSettings {
                    health_bar: true,
                    ..base
                }
            )
            .commands
            .is_empty(),
            team == "Killer"
        );
    }
}

#[test]
fn disabled_roles_and_master_toggle_still_suppress_all_commands() {
    for team in ["Survivors", "Killer"] {
        let roster = roster(team);
        let base = ViolenceDistrictVisualSettings {
            name: true,
            box_enabled: true,
            skeleton: true,
            tracer: true,
            role: true,
            health_bar: true,
            player_distance: true,
            facing_direction: true,
            ..settings()
        };
        assert!(
            frame(
                &roster,
                &ViolenceDistrictVisualSettings {
                    esp: false,
                    ..base.clone()
                }
            )
            .commands
            .is_empty()
        );
        let role_off = ViolenceDistrictVisualSettings {
            survivor_esp: team != "Survivors",
            killer_esp: team != "Killer",
            ..base
        };
        assert!(frame(&roster, &role_off).commands.is_empty());
    }
}

#[test]
fn survivor_side_stats_are_not_duplicated_in_the_pills() {
    let frame = frame(
        &roster("Survivors"),
        &ViolenceDistrictVisualSettings {
            name: true,
            survivor_display_name: true,
            role: true,
            health_bar: true,
            player_distance: true,
            ..settings()
        },
    );
    assert_eq!(labels(&frame, "Fixture"), 1);
    assert_eq!(labels(&frame, "Survivor"), 1);
    assert_eq!(labels(&frame, "7m"), 1);
    assert_eq!(labels(&frame, "60"), 0);
    assert_eq!(
        frame
            .commands
            .iter()
            .filter(|command| matches!(
                command,
                DrawCommand::Line {
                    color: [85, 230, 234, 255],
                    ..
                }
            ))
            .count(),
        17
    );
}

#[test]
fn player_pills_honor_text_style_and_whole_card_opacity() {
    for team in ["Survivors", "Killer"] {
        let mut roster = roster(team);
        Arc::make_mut(&mut roster.players)[0].user_id = Some(77191);
        crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
            key: 77191,
            width: 1,
            height: 1,
            pixels: Arc::from([20, 80, 90, 255]),
        });
        let mut settings = ViolenceDistrictVisualSettings {
            name: true,
            survivor_avatar: true,
            survivor_display_name: true,
            killer_avatar: true,
            killer_display_name: true,
            text_size: 22.0,
            text_outline: false,
            esp_opacity: 50.0,
            ..settings()
        };
        let rendered = frame(&roster, &settings);
        assert!(rendered.commands.iter().any(|command| matches!(command,
            DrawCommand::TextLine { segments, font: TextFont::InterMedium, size: 22.0, outline: false, .. }
                if segments[0].text == "Fixture" && segments[0].color[3] == 128
        )));
        let background = [8, 13, 16, 86];
        assert!(rendered.commands.iter().any(|command| matches!(command,
            DrawCommand::FilledRoundedRect { color, .. } if *color == background
        )));
        assert!(
            rendered
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::AvatarCircle { alpha: 128, .. }))
        );
        settings.text_outline = true;
        assert!(
            frame(&roster, &settings)
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::TextLine { outline: true, .. }))
        );
        settings.esp_opacity = 0.0;
        assert!(frame(&roster, &settings).commands.is_empty());
        settings.esp_opacity = f32::NAN;
        assert!(frame(&roster, &settings).commands.is_empty());
    }
}

#[test]
fn survivor_identity_options_are_independent_and_use_the_actual_avatar() {
    let mut roster = roster("Survivors");
    let player = &mut Arc::make_mut(&mut roster.players)[0];
    player.user_id = Some(77190);
    player.display_name = "Alex Reid".into();
    crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
        key: 77190,
        width: 1,
        height: 1,
        pixels: Arc::from([20, 80, 90, 255]),
    });
    for avatar in [false, true] {
        for display_name in [false, true] {
            let settings = ViolenceDistrictVisualSettings {
                survivor_avatar: avatar,
                survivor_display_name: display_name,
                name: true,
                esp_opacity: 50.0,
                ..settings()
            };
            let rendered = frame(&roster, &settings);
            assert_eq!(labels(&rendered, "Alex Reid"), usize::from(display_name));
            assert_eq!(labels(&rendered, "Fixture"), 0);
            assert_eq!(rendered.commands.iter().filter(|command| matches!(command,
                DrawCommand::AvatarCircle { image: Some(image), alpha: 128, .. } if image.key == 77190
            )).count(), usize::from(avatar));
            assert_eq!(
                rendered
                    .commands
                    .iter()
                    .filter(|command| matches!(
                        command,
                        DrawCommand::FilledRoundedRect {
                            color: [8, 13, 16, 86],
                            ..
                        }
                    ))
                    .count(),
                usize::from(avatar || display_name)
            );
        }
    }
}

#[test]
fn survivor_arc_stays_small_without_glow_or_fake_health() {
    for height in [30.0, 200.0, 1_000.0] {
        let mut output = RenderFrame::default();
        let roster = roster("Survivors");
        let player = &roster.players[0];
        let settings = ViolenceDistrictVisualSettings {
            health_bar: true,
            player_distance: true,
            ..settings()
        };
        let min = Vec2 { x: 100.0, y: 20.0 };
        let max = Vec2 {
            x: 140.0,
            y: 20.0 + height,
        };
        draw_survivor_reference(
            &mut output,
            player,
            min,
            max,
            Some(0.0),
            [85, 230, 234, 255],
            &settings,
        );
        assert_eq!(
            output
                .commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count(),
            28
        );
        assert!(output.commands.iter().all(|command| match command {
            DrawCommand::Line {
                color,
                thickness,
                start,
                end,
            } => {
                *color == [7, 13, 16, 190]
                    && *thickness < 4.0
                    && start.x >= max.x + 7.9
                    && end.x <= max.x + 32.0
                    && (end.y - (min.y + max.y) * 0.5).abs() <= 37.0
            }
            DrawCommand::TextLine { size, .. } => *size <= 14.0,
            _ => false,
        }));
        assert_eq!(labels(&output, "7m"), 1);
    }
}

#[test]
fn survivor_identity_truncates_and_stays_inside_the_viewport() {
    let mut roster = roster("Survivors");
    Arc::make_mut(&mut roster.players)[0].display_name = "界".repeat(100);
    let settings = ViolenceDistrictVisualSettings {
        survivor_display_name: true,
        ..settings()
    };
    let mut output = RenderFrame {
        width: 320,
        height: 240,
        ..Default::default()
    };
    __player_identity::draw(
        &mut output,
        &roster.players[0],
        ViolenceDistrictRole::Survivor,
        Vec2 { x: 310.0, y: 0.0 },
        Vec2 { x: 319.0, y: 150.0 },
        &settings,
    );
    assert!(output.commands.iter().any(|command| matches!(command,
        DrawCommand::FilledRoundedRect { min, max, .. } if min.x >= 4.0 && min.y >= 4.0 && max.x <= 316.0
    )));
    assert!(output.commands.iter().any(|command| matches!(command,
        DrawCommand::TextLine { segments, .. } if segments[0].text.ends_with('…') && segments[0].text.chars().count() < 16
    )));
}

#[test]
fn killer_identity_is_one_compact_card_with_independent_avatar_name_and_distance() {
    let mut roster = roster("Killer");
    let player = &mut Arc::make_mut(&mut roster.players)[0];
    player.user_id = Some(77192);
    player.display_name = "Ghost".into();
    crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
        key: 77192,
        width: 1,
        height: 1,
        pixels: Arc::from([90, 30, 20, 255]),
    });
    for avatar in [false, true] {
        for display_name in [false, true] {
            let settings = ViolenceDistrictVisualSettings {
                killer_avatar: avatar,
                killer_display_name: display_name,
                health_bar: true,
                name: true,
                player_distance: true,
                ..settings()
            };
            let rendered = frame(&roster, &settings);
            assert_eq!(labels(&rendered, "Ghost"), usize::from(display_name));
            assert_eq!(labels(&rendered, "Fixture"), 0);
            assert_eq!(labels(&rendered, "60"), 0);
            assert_eq!(labels(&rendered, "7m"), 1);
            assert_eq!(
                rendered
                    .commands
                    .iter()
                    .filter(|command| matches!(command,
                        DrawCommand::AvatarCircle { image: Some(image), .. } if image.key == 77192
                    ))
                    .count(),
                usize::from(avatar)
            );
            assert_eq!(
                rendered
                    .commands
                    .iter()
                    .filter(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
                    .count(),
                1
            );
            assert!(rendered.commands.iter().all(|command| match command {
                DrawCommand::FilledRoundedRect {
                    min, max, color, ..
                } => min.x > 480.0 && max.y - min.y == 26.0 && *color == [8, 13, 16, 172],
                DrawCommand::Line {
                    thickness, color, ..
                } => *thickness == 1.0 && *color == [92, 103, 109, 130],
                DrawCommand::AvatarCircle { .. } | DrawCommand::TextLine { .. } => true,
                _ => false,
            }));
        }
    }
    let hidden = ViolenceDistrictVisualSettings {
        health_bar: true,
        name: true,
        ..settings()
    };
    assert!(frame(&roster, &hidden).commands.is_empty());
}

#[test]
fn killer_card_handles_missing_avatar_and_edge_placement_without_covering_the_body() {
    let roster = roster("Killer");
    let player = &roster.players[0];
    let mut settings = ViolenceDistrictVisualSettings {
        killer_avatar: true,
        player_distance: true,
        ..settings()
    };
    let pending = frame(&roster, &settings);
    assert_eq!(labels(&pending, "7m"), 1);
    assert!(
        !pending
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::AvatarCircle { .. }))
    );

    settings.killer_display_name = true;
    for (min, max, expect_right) in [
        (
            Vec2 { x: 100.0, y: 10.0 },
            Vec2 { x: 200.0, y: 200.0 },
            true,
        ),
        (
            Vec2 { x: 700.0, y: 10.0 },
            Vec2 { x: 799.0, y: 200.0 },
            false,
        ),
    ] {
        let mut rendered = RenderFrame {
            width: 800,
            height: 500,
            ..Default::default()
        };
        __player_identity::draw(
            &mut rendered,
            player,
            ViolenceDistrictRole::Killer,
            min,
            max,
            &settings,
        );
        assert!(rendered.commands.iter().any(|command| matches!(command,
            DrawCommand::FilledRoundedRect { min: card_min, max: card_max, .. }
                if card_min.y >= 4.0 && card_max.x <= 796.0
                    && if expect_right { card_min.x >= max.x + 12.0 } else { card_max.x <= min.x - 12.0 }
        )));
    }
    let mut long_roster = roster.clone();
    Arc::make_mut(&mut long_roster.players)[0].display_name = "界".repeat(100);
    let rendered = frame(&long_roster, &settings);
    assert_eq!(labels(&rendered, "7m"), 1);
    assert!(rendered.commands.iter().any(|command| matches!(command,
        DrawCommand::TextLine { segments, .. } if segments[0].text.ends_with('…')
    )));
}
