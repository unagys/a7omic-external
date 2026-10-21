use super::*;
use crate::services::players::PlayerKey;
use crate::shared::frame::TextFont;
use crate::shared::shared_math::{Mat3, Vec3};
use std::sync::Arc;

#[test]
fn hook_labels_follow_current_survivor_state_and_do_not_guess_occupancy() {

    let mut player = roster("Survivors").players[0].clone();
    player.state_updated_at_ms = 1_000;
    player.life_state = PlayerLifeState::Hooked;
    player.control.hook_count = Some(2);
    assert_eq!(
        status_label(&player, 1_000).as_deref(),
        Some("Hooked · Hooks 2")
    );
    player.life_state = PlayerLifeState::Injured;
    assert_eq!(status_label(&player, 1_000).as_deref(), Some("Hooks 2"));
    player.control.hook_count = None;
    assert_eq!(status_label(&player, 1_000), None);
    player.life_state = PlayerLifeState::Carried;
    assert_eq!(status_label(&player, 1_000).as_deref(), Some("Carried"));
    player.control.hook_count = Some(0);
    assert_eq!(
        status_label(&player, 1_000).as_deref(),
        Some("Carried · Hooks 0")
    );
    assert_eq!(status_label(&player, 999), None);
    assert_eq!(status_label(&player, 1_501), None);
    player.character_address = 0;
    assert_eq!(status_label(&player, 1_000), None);
    player.character_address = 11;
    player.key.generation = 0;
    assert_eq!(status_label(&player, 1_000), None);
    player.key.generation = 1;
    player.team_name = Some("Killers".into());
    assert_eq!(status_label(&player, 1_000), None);

}

#[test]
fn survivor_status_obeys_the_existing_indicator_control() {

    let mut player = roster("Survivors").players[0].clone();
    player.state_updated_at_ms = 1_000;
    player.life_state = PlayerLifeState::Hooked;
    player.control.hook_count = Some(1);
    let mut settings = settings();
    settings.role = false;
    settings.equipped_item = false;
    settings.item_readiness = false;
    settings.downed_indicator = false;
    assert_eq!(
        player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_000),
        None
    );
    settings.downed_indicator = true;
    assert_eq!(
        player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_000).as_deref(),
        Some("Hooked · Hooks 1")
    );

}

fn build_frame(
    roster: &PlayerRosterSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
    now_ms: u64,
) -> RenderFrame {

    super::build_frame(roster, matrix, bounds, settings, now_ms, None)

}

fn roster(team: &str) -> PlayerRosterSnapshot {

    let mut player = PlayerSnapshot {
        key: PlayerKey { player_address: 1, generation: 1 },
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
    for part in __r6_skeleton.iter().copied().chain(["HumanoidRootPart"]) {
        player.parts.insert(part.to_string(), Vec3::default());
    }
    player.parts.get_mut("Head").unwrap().y = 0.5;
    player.part_sizes.insert("Head".to_string(), Vec3 { x: 1.0, y: 1.0, z: 1.0 });
    player.part_sizes.insert("HumanoidRootPart".to_string(), Vec3 { x: 2.0, y: 2.0, z: 1.0 });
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
    build_frame(roster, matrix, WindowBounds { width: 800, height: 500, ..Default::default() }, settings, 1_000)

}

fn labels(frame: &RenderFrame, text: &str) -> usize {

    frame
        .commands
        .iter()
        .filter(|command| matches!(command,
    DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == text)
))
        .count()

}

#[test]
fn known_roles_honor_each_generic_toggle_independently() {

    for (team, role) in [("Survivors", "Survivor"), ("Killer", "Killer")] {

        let roster = roster(team);
        let base = settings();
        assert!(frame(&roster, &base).commands.is_empty());

        let full = frame(&roster, &ViolenceDistrictVisualSettings { box_enabled: true, ..base.clone() });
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

        let skeleton =
            frame(&roster, &ViolenceDistrictVisualSettings { skeleton: true, skeleton_thickness: 2.5, ..base.clone() });
        assert_eq!(skeleton.commands.len(), 5);
        assert!(
            skeleton
                .commands
                .iter()
                .all(|command| matches!(command, DrawCommand::Line { thickness: 2.5, .. }))
        );
        let tracer =
            frame(&roster, &ViolenceDistrictVisualSettings { tracer: true, tracer_thickness: 2.0, ..base.clone() });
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
fn equipped_item_follows_the_current_snapshot_and_clears_after_drop() {

    let mut roster = roster("Survivors");
    let mut settings = settings();
    settings.equipped_item = true;
    let player = &mut Arc::make_mut(&mut roster.players)[0];
    player.equipped_tool = Some("Twist of Fate".into());
    player.state_updated_at_ms = 1_000;
    assert_eq!(labels(&frame(&roster, &settings), "Twist of Fate"), 1);
    Arc::make_mut(&mut roster.players)[0].equipped_tool = Some("Flashlight".into());
    let changed = frame(&roster, &settings);
    assert_eq!(labels(&changed, "Twist of Fate"), 0);
    assert_eq!(labels(&changed, "Flashlight"), 1);
    Arc::make_mut(&mut roster.players)[0].equipped_tool = None;
    let dropped = frame(&roster, &settings);
    assert_eq!(labels(&dropped, "Flashlight"), 0);
    assert_eq!(labels(&dropped, "Item unknown"), 1);
    settings.equipped_item = false;
    assert!(frame(&roster, &settings).commands.is_empty());

}

#[test]
fn equipped_item_uses_state_age_instead_of_newer_motion() {

    let mut player = roster("Survivors").players[0].clone();
    player.equipped_tool = Some("Flashlight".into());
    player.state_updated_at_ms = 1_000;
    player.updated_at_ms = 1_501;
    let mut settings = settings();
    settings.equipped_item = true;
    assert_eq!(
        player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_500).as_deref(),
        Some("Flashlight")
    );
    assert_eq!(
        player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501).as_deref(),
        Some("Item unknown")
    );
    for timestamp in [0, 1_502] {

        player.state_updated_at_ms = timestamp;
        assert_eq!(
            player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501).as_deref(),
            Some("Item unknown")
        );

    }
    player.state_updated_at_ms = 1_501;
    player.character_address = 0;
    assert_eq!(
        player_detail(&player, ViolenceDistrictRole::Survivor, &settings, 1_501).as_deref(),
        Some("Item unknown")
    );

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
fn readiness_labels_follow_resources_and_expire_without_new_state() {

    let mut roster = roster("Killer");
    let mut settings = settings();
    settings.item_readiness = true;
    let player = &mut Arc::make_mut(&mut roster.players)[0];
    player.state_updated_at_ms = 1_000;
    player.control.spear_count = Some(3);
    player.control.spear_passive = Some(true);
    assert_eq!(
        labels(&frame(&roster, &settings), "Spears 3 · Passive ready"),
        1
    );
    Arc::make_mut(&mut roster.players)[0].control.spear_count = Some(0);
    let depleted = frame(&roster, &settings);
    assert_eq!(labels(&depleted, "Spears 3 · Passive ready"), 0);
    assert_eq!(labels(&depleted, "Spears 0 · Passive ready"), 1);
    Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 499;
    let stale = frame(&roster, &settings);
    assert_eq!(labels(&stale, "Spears 0 · Passive ready"), 0);
    assert_eq!(labels(&stale, "Readiness unknown"), 1);
    settings.item_readiness = false;
    assert!(frame(&roster, &settings).commands.is_empty());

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
                    color: [242, 196, 94, 255],
                    ..
                }
            ))
            .count(),
        17
    );

}

#[test]
fn half_health_keeps_the_lower_half_of_the_survivor_arc() {

    let roster = roster("Survivors");
    let player = &roster.players[0];
    let mut frame = RenderFrame::default();
    draw_survivor_reference(
        &mut frame,
        player,
        Vec2 { x: 100.0, y: 100.0 },
        Vec2 { x: 200.0, y: 300.0 },
        Some(50.0),
        [242, 196, 94, 255],
        &ViolenceDistrictVisualSettings { health_bar: true, ..settings() },
    );
    let colored: Vec<_> = frame
        .commands
        .iter()
        .filter_map(|command| match command {

            DrawCommand::Line { start, end, color: [242, 196, 94, 255], .. } => Some((start, end)),
            _ => None,

        })
        .collect();
    assert!(!colored.is_empty());
    assert!(
        colored
            .iter()
            .all(|(start, end)| start.y >= 200.0 && end.y >= 200.0)
    );
    assert!((colored.first().unwrap().0.y - 200.0).abs() < 0.001);
    assert!(
        (colored.last().unwrap().1.y - (200.0 + __survivor_arc_end.sin() * 26.0)).abs() < 0.001
    );

}

#[test]
fn name_switch_hides_role_display_names_without_hiding_role_tags() {

    for team in ["Survivors", "Killer"] {

        let roster = roster(team);
        let mut settings = ViolenceDistrictVisualSettings {
            name: false,
            survivor_display_name: true,
            killer_display_name: true,
            ..settings()
        };
        assert_eq!(labels(&frame(&roster, &settings), "Fixture"), 0);
        settings.name = true;
        assert_eq!(labels(&frame(&roster, &settings), "Fixture"), 1);

    }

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
        let settings = ViolenceDistrictVisualSettings { health_bar: true, player_distance: true, ..settings() };
        let min = Vec2 { x: 100.0, y: 20.0 };
        let max = Vec2 { x: 140.0, y: 20.0 + height };
        draw_survivor_reference(&mut output, player, min, max, Some(0.0), [85, 230, 234, 255], &settings);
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
    let settings = ViolenceDistrictVisualSettings { name: true, survivor_display_name: true, ..settings() };
    let mut output = RenderFrame { width: 320, height: 240, ..Default::default() };
    player_identity::draw(
        &mut output,
        &roster.players[0],
        ViolenceDistrictRole::Survivor,
        Vec2 { x: 310.0, y: 0.0 },
        Vec2 { x: 319.0, y: 150.0 },
        &settings,
        1_000,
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
    let hidden = ViolenceDistrictVisualSettings { health_bar: true, name: true, ..settings() };
    assert!(frame(&roster, &hidden).commands.is_empty());

}

#[test]
fn killer_card_handles_missing_avatar_and_edge_placement_without_covering_the_body() {

    let roster = roster("Killer");
    let player = &roster.players[0];
    let mut settings = ViolenceDistrictVisualSettings { killer_avatar: true, player_distance: true, ..settings() };
    let pending = frame(&roster, &settings);
    assert_eq!(labels(&pending, "7m"), 1);
    assert!(
        !pending
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::AvatarCircle { .. }))
    );

    settings.killer_display_name = true;
    settings.name = true;
    for (min, max, expect_right) in [
        (Vec2 { x: 100.0, y: 10.0 }, Vec2 { x: 200.0, y: 200.0 }, true),
        (Vec2 { x: 700.0, y: 10.0 }, Vec2 { x: 799.0, y: 200.0 }, false),
    ] {

        let mut rendered = RenderFrame { width: 800, height: 500, ..Default::default() };
        player_identity::draw(&mut rendered, player, ViolenceDistrictRole::Killer, min, max, &settings, 1_000);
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

fn declutter_matrix() -> Mat4 {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.2;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    matrix

}

fn declutter_bounds() -> WindowBounds {

    WindowBounds { width: 800, height: 500, ..Default::default() }

}

fn declutter_player(
    team: &str,
    address: usize,
    distance: f32,
    x_offset: f32,
    life_state: PlayerLifeState,
) -> PlayerSnapshot {

    let mut player = roster("Survivors").players[0].clone();
    player.key = PlayerKey { player_address: address, generation: 1 };
    player.address = address;
    player.character_address = 1_000 + address;
    player.name = format!("Player {address}");
    player.display_name = player.name.clone();
    player.team_name = Some(team.to_string());
    player.distance = distance;
    player.life_state = life_state;
    player.state_updated_at_ms = 1_000;
    player.updated_at_ms = 1_000;
    player.sequence = 7;
    for position in player.parts.values_mut() {
        position.x += x_offset;
    }
    player

}

fn declutter_roster(players: Vec<PlayerSnapshot>) -> PlayerRosterSnapshot {

    PlayerRosterSnapshot {
        sequence: 7,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from(players),
        ..Default::default()
    }

}

fn rect_markers(frame: &RenderFrame) -> Vec<(Vec2, [u8; 4])> {

    frame
        .commands
        .iter()
        .filter_map(|command| match command {

            DrawCommand::Rect { min, color, .. } => Some((*min, *color)),
            _ => None,

        })
        .collect()

}

fn projected_min_x(player: &PlayerSnapshot, matrix: Mat4, bounds: WindowBounds) -> f32 {

    crate::games::esp::projected_avatar_bounds(player, matrix, bounds)
        .expect("declutter fixture must project")
        .0
        .x

}

fn facing_lines(frame: &RenderFrame) -> usize {

    frame
        .commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                DrawCommand::Line {
                    color: [225, 230, 233, 155],
                    thickness: 1.0,
                    ..
                }
            )
        })
        .count()

}

#[test]
fn player_markers_sort_by_role_then_distance_then_key() {

    let killer_tie_high = declutter_player("Killer", 13, 10.0, -0.6, PlayerLifeState::Alive);
    let killer_tie_low = declutter_player("Killer", 12, 10.0, -0.8, PlayerLifeState::Alive);
    let killer_far = declutter_player("Killer", 14, 20.0, -0.4, PlayerLifeState::Alive);
    let downed = declutter_player("Survivors", 15, 1.0, 0.0, PlayerLifeState::Downed);
    let survivor = declutter_player("Survivors", 16, 0.5, 0.2, PlayerLifeState::Alive);
    let unknown = declutter_player("Spectators", 17, 0.1, 0.4, PlayerLifeState::Alive);
    let expected = [&killer_tie_low, &killer_tie_high, &killer_far, &downed, &survivor, &unknown];
    let rendered = build_frame(
        &declutter_roster(vec![
            unknown.clone(),
            survivor.clone(),
            downed.clone(),
            killer_far.clone(),
            killer_tie_high.clone(),
            killer_tie_low.clone(),
        ]),
        declutter_matrix(),
        declutter_bounds(),
        &ViolenceDistrictVisualSettings { box_enabled: true, downed_indicator: true, ..settings() },
        1_000,
    );
    let markers = rect_markers(&rendered);
    assert_eq!(markers.len(), expected.len());
    assert_eq!(
        markers.iter().map(|(_, color)| *color).collect::<Vec<_>>(),
        vec![
            [230, 107, 97, 255],
            [230, 107, 97, 255],
            [230, 107, 97, 255],
            [229, 172, 85, 255],
            [85, 230, 234, 255],
            [53, 215, 179, 255],
        ]
    );
    for ((min, _), player) in markers.iter().zip(expected) {
        assert_eq!(
            min.x,
            projected_min_x(player, declutter_matrix(), declutter_bounds())
        );
    }

}

#[test]
fn player_marker_cap_keeps_the_nearest_sorted_eight() {

    let players = (0..12)
        .rev()
        .map(|index| {
            declutter_player("Survivors", 100 + index, index as f32 + 1.0, index as f32 * 0.1, PlayerLifeState::Alive)
        })
        .collect::<Vec<_>>();
    let rendered = build_frame(
        &declutter_roster(players),
        declutter_matrix(),
        declutter_bounds(),
        &ViolenceDistrictVisualSettings { box_enabled: true, ..settings() },
        1_000,
    );
    let markers = rect_markers(&rendered);
    assert_eq!(markers.len(), 8);
    for (index, (min, color)) in markers.iter().enumerate() {

        let expected =
            declutter_player("Survivors", 100 + index, index as f32 + 1.0, index as f32 * 0.1, PlayerLifeState::Alive);
        assert_eq!(*color, [85, 230, 234, 255]);
        assert_eq!(
            min.x,
            projected_min_x(&expected, declutter_matrix(), declutter_bounds())
        );

    }

}

#[test]
fn player_labels_stop_after_the_five_highest_priority_markers() {

    let players = (0..7)
        .rev()
        .map(|index| {

            let mut player = declutter_player(
                "Survivors",
                200 + index,
                index as f32 + 1.0,
                index as f32 * 0.1,
                PlayerLifeState::Alive,
            );
            player.display_name = format!("S{index}");
            player

        })
        .collect::<Vec<_>>();
    let rendered = build_frame(
        &declutter_roster(players),
        declutter_matrix(),
        declutter_bounds(),
        &ViolenceDistrictVisualSettings { name: true, survivor_display_name: true, ..settings() },
        1_000,
    );
    for index in 0..5 {
        assert_eq!(labels(&rendered, &format!("S{index}")), 1);
    }
    for index in 5..7 {
        assert_eq!(labels(&rendered, &format!("S{index}")), 0);
    }

}

#[test]
fn player_tracer_is_emitted_only_for_the_highest_priority_marker() {

    let players = (0..10)
        .rev()
        .map(|index| {
            declutter_player("Survivors", 300 + index, index as f32 + 1.0, index as f32 * 0.1, PlayerLifeState::Alive)
        })
        .collect::<Vec<_>>();
    let rendered = build_frame(
        &declutter_roster(players),
        declutter_matrix(),
        declutter_bounds(),
        &ViolenceDistrictVisualSettings { tracer: true, ..settings() },
        1_000,
    );
    let tracers = rendered
        .commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                DrawCommand::Line {
                    start: Vec2 { x: 400.0, y: 500.0 },
                    ..
                }
            )
        })
        .count();
    assert_eq!(tracers, 1);

}

#[test]
fn rejected_players_do_not_consume_marker_label_or_tracer_slots() {

    for rejected in 0..4 {

        let mut players = (0..10)
            .map(|index| {

                let mut player = declutter_player("Killer", 500 + index, 1.0, 0.0, PlayerLifeState::Alive);
                match rejected {

                    1 => player.parts.values_mut().for_each(|position| position.x = 100.0),
                    2 => player.sequence = 6,
                    3 => player.distance = 50_000.0,
                    _ => {}

                }
                player

            })
            .collect::<Vec<_>>();
        let mut survivor = declutter_player("Survivors", 600, 20.0, 0.0, PlayerLifeState::Alive);
        survivor.display_name = "Visible survivor".into();
        players.push(survivor);
        let rendered = build_frame(
            &declutter_roster(players),
            declutter_matrix(),
            declutter_bounds(),
            &ViolenceDistrictVisualSettings {
                killer_esp: rejected != 0,
                name: true,
                box_enabled: true,
                box_mode: ViolenceDistrictBoxMode::Full,
                survivor_display_name: true,
                tracer: true,
                ..settings()
            },
            1_000,
        );
        assert_eq!(rect_markers(&rendered).len(), 1, "case {rejected}");
        assert_eq!(labels(&rendered, "Visible survivor"), 1, "case {rejected}");
        let tracers = rendered
            .commands
            .iter()
            .filter(|command| {
                matches!(
                    command,
                    DrawCommand::Line {
                        start: Vec2 { x: 400.0, y: 500.0 },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(tracers, 1, "case {rejected}");

    }

}

#[test]
fn injured_health_is_yellow_and_downed_indicator_does_not_need_name_or_role() {

    let mut roster = roster("Survivors");
    assert_eq!(health_color(&roster.players[0], 1_000), [242, 196, 94, 255]);
    Arc::make_mut(&mut roster.players)[0].health = 100.0;
    assert_eq!(health_color(&roster.players[0], 1_000), [53, 215, 179, 255]);
    let player = &mut Arc::make_mut(&mut roster.players)[0];
    player.life_state = PlayerLifeState::Downed;
    player.state_updated_at_ms = 1_000;
    assert_eq!(health_color(&roster.players[0], 1_000), [230, 107, 97, 255]);
    let mut settings = settings();
    settings.downed_indicator = true;
    assert!(labels(&frame(&roster, &settings), "Downed") > 0);
    Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 499;
    assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);
    Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 1_001;
    assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);
    Arc::make_mut(&mut roster.players)[0].state_updated_at_ms = 1_000;
    settings.downed_indicator = false;
    assert_eq!(labels(&frame(&roster, &settings), "Downed"), 0);

}

#[test]
fn facing_indicator_is_emitted_for_only_one_sorted_killer() {

    let mut near = declutter_player("Killer", 400, 10.0, 0.0, PlayerLifeState::Alive);
    let mut far = declutter_player("Killer", 401, 20.0, 0.4, PlayerLifeState::Alive);
    let mut rotation = Mat3::default();
    rotation.data[2] = -1.0;
    near.part_rotations.insert("HumanoidRootPart".to_string(), rotation);
    far.part_rotations.insert("HumanoidRootPart".to_string(), rotation);
    let settings = ViolenceDistrictVisualSettings { facing_direction: true, ..settings() };
    let one =
        build_frame(&declutter_roster(vec![near.clone()]), declutter_matrix(), declutter_bounds(), &settings, 1_000);
    let two = build_frame(&declutter_roster(vec![far, near]), declutter_matrix(), declutter_bounds(), &settings, 1_000);
    let one_lines = facing_lines(&one);
    assert!(one_lines > 0);
    assert_eq!(facing_lines(&two), one_lines);

}
