use std::sync::Arc;
use std::time::Instant;

use crate::games::game_runtime::{GameNotificationKind, GameRuntime};
use crate::process::WindowBounds;
use crate::services::players::{
    PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldEntitySnapshot, WorldSnapshot};
use crate::settings::{
    AppSettings, PlayerJump, ViolenceDistrictAlertPatch, ViolenceDistrictAlertSettings,
    ViolenceDistrictBoxMode, ViolenceDistrictJumpMode, ViolenceDistrictPatch,
    ViolenceDistrictSettings, ViolenceDistrictVisualPatch,
};
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec2, Vec3};

use super::alerts::AlertState;
use super::player_camera::{camera_plan, clear_stun_allowed};
use super::player_esp::build_frame;
use super::player_role::{ViolenceDistrictRole, detect_player_role};
use super::player_state::ViolenceDistrictPlayerState;
use super::world_overlay::build_commands as build_world_commands;

fn player(team_name: Option<&str>) -> PlayerSnapshot {
    PlayerSnapshot {
        team_name: team_name.map(str::to_string),
        ..Default::default()
    }
}

fn generator_world(
    sequence: u64,
    updated_at_ms: u64,
    generation: u64,
    progress: Option<f32>,
) -> WorldSnapshot {
    WorldSnapshot {
        sequence,
        updated_at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey {
                address: 0x1000,
                generation,
            },
            kind: WorldEntityKind::Generator,
            name: "Generator".to_string(),
            position: Vec3::default(),
            distance: 0.0,
            generator_progress: progress,
        }]),
    }
}

#[test]
fn detects_only_known_violence_district_teams() {
    assert_eq!(
        detect_player_role(&player(Some("Survivors"))),
        ViolenceDistrictRole::Survivor
    );
    assert_eq!(
        detect_player_role(&player(Some("Killer"))),
        ViolenceDistrictRole::Killer
    );
    assert_eq!(
        detect_player_role(&player(Some(" survivors "))),
        ViolenceDistrictRole::Survivor
    );
    assert_eq!(
        detect_player_role(&player(Some("KILLER"))),
        ViolenceDistrictRole::Killer
    );
    assert_eq!(
        detect_player_role(&player(Some("Lobby"))),
        ViolenceDistrictRole::Unknown
    );
    assert_eq!(
        detect_player_role(&player(Some("Survivor"))),
        ViolenceDistrictRole::Unknown
    );
    assert_eq!(
        detect_player_role(&player(None)),
        ViolenceDistrictRole::Unknown
    );
}

#[test]
fn supported_player_modifiers_have_exact_contracts() {
    let mut settings = AppSettings::default();
    settings.violence_district.player.walk_speed = true;
    settings.violence_district.player.speed = 48.0;
    settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Power;
    settings.violence_district.player.jump_power = 64.0;
    settings.violence_district.player.jump_height = 9.5;
    settings.violence_district.player.fov = 82.0;

    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();

    assert!(modifiers.walkspeed_enabled);
    assert_eq!(modifiers.walkspeed, 48.0);
    assert_eq!(modifiers.jump, PlayerJump::Power(64.0));
    assert!(modifiers.camera_fov_enabled);
    assert_eq!(modifiers.camera_fov_degrees, 82.0);

    settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Height;
    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
    assert_eq!(modifiers.jump, PlayerJump::Height(9.5));

    settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Disabled;
    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
    assert_eq!(modifiers.jump, PlayerJump::Disabled);

    settings.violence_district.player.third_person = true;
    settings.violence_district.player.no_camera_shake = true;
    let camera = camera_plan(settings.violence_district.player);
    assert_eq!(camera.min_zoom, Some(8.0));
    assert_eq!(camera.max_zoom, Some(30.0));
    assert_eq!(camera.camera_mode, Some(0));
    assert_eq!(camera.camera_offset, Some(Vec3::default()));

    settings.violence_district.player.walk_speed = false;
    settings.violence_district.player.no_slow = true;
    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
    assert!(modifiers.walkspeed_enabled);
    settings.violence_district.player.no_slow = false;
    settings.violence_district.player.auto_sprint = true;
    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
    assert!(modifiers.walkspeed_enabled);

    settings.violence_district.player.no_stun = true;
    settings.violence_district.player.no_fall_damage = true;
    let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
    assert!(!modifiers.clear_stun);
    assert!(modifiers.fall_guard_enabled);
    assert!(clear_stun_allowed(true, ViolenceDistrictPlayerState::Alive));
    assert!(clear_stun_allowed(
        true,
        ViolenceDistrictPlayerState::Injured
    ));
    assert!(!clear_stun_allowed(
        true,
        ViolenceDistrictPlayerState::Downed
    ));
    assert!(!clear_stun_allowed(
        true,
        ViolenceDistrictPlayerState::Unknown
    ));
}

#[test]
fn player_esp_settings_apply_atomically() {
    let mut settings = AppSettings::default();
    assert_eq!(
        settings.violence_district.visuals.box_mode,
        ViolenceDistrictBoxMode::Full
    );
    assert!(settings.violence_district.visuals.text_outline);
    assert_eq!(settings.violence_district.visuals.skeleton_thickness, 1.5);

    settings
        .apply(crate::settings::SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    esp: Some(true),
                    survivor_esp: Some(true),
                    box_enabled: Some(true),
                    box_mode: Some(ViolenceDistrictBoxMode::Corner),
                    player_distance: Some(true),
                    health_bar: Some(true),
                    skeleton: Some(true),
                    skeleton_thickness: Some(2.5),
                    tracer: Some(true),
                    downed_indicator: Some(true),
                    player_max_distance: Some(1_250.0),
                    survivor_color: Some("#57c786".to_string()),
                    downed_survivor_color: Some("#e5ac55".to_string()),
                    box_thickness: Some(2.0),
                    tracer_thickness: Some(2.5),
                    text_size: Some(16.0),
                    text_outline: Some(false),
                    esp_opacity: Some(80.0),
                    generators: Some(true),
                    pallets: Some(true),
                    windows: Some(true),
                    exit_gates: Some(true),
                    hooks: Some(true),
                    hatch: Some(true),
                    world_distance: Some(true),
                    generator_progress: Some(true),
                    generator_color: Some("#e5ac55".to_string()),
                    pallet_color: Some("#35d7b3".to_string()),
                    window_color: Some("#f2f2f2".to_string()),
                    exit_gate_color: Some("#478af7".to_string()),
                    hook_color: Some("#e66b61".to_string()),
                    hatch_color: Some("#a77bff".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    let visuals = &settings.violence_district.visuals;
    assert!(visuals.esp && visuals.survivor_esp);
    assert!(visuals.box_enabled && visuals.player_distance);
    assert_eq!(visuals.box_mode, ViolenceDistrictBoxMode::Corner);
    assert!(visuals.health_bar && visuals.skeleton && visuals.tracer);
    assert!(visuals.downed_indicator);
    assert!(super::Runtime::default().demand(&settings).full_skeleton);
    assert_eq!(visuals.skeleton_thickness, 2.5);
    assert_eq!(visuals.tracer_thickness, 2.5);
    assert_eq!(visuals.player_max_distance, 1_250.0);
    assert_eq!(visuals.survivor_color, "#57C786");
    assert_eq!(visuals.downed_survivor_color, "#E5AC55");
    assert_eq!(visuals.box_thickness, 2.0);
    assert_eq!(visuals.text_size, 16.0);
    assert!(!visuals.text_outline);
    assert_eq!(visuals.esp_opacity, 80.0);
    assert!(
        visuals.generators
            && visuals.pallets
            && visuals.windows
            && visuals.exit_gates
            && visuals.hooks
            && visuals.hatch
            && visuals.world_distance
            && visuals.generator_progress
    );
    assert_eq!(visuals.generator_color, "#E5AC55");
    assert_eq!(visuals.pallet_color, "#35D7B3");
    assert_eq!(visuals.window_color, "#F2F2F2");
    assert_eq!(visuals.exit_gate_color, "#478AF7");
    assert_eq!(visuals.hook_color, "#E66B61");
    assert_eq!(visuals.hatch_color, "#A77BFF");

    let before = visuals.clone();
    let error = settings
        .apply(crate::settings::SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    generators: Some(false),
                    generator_color: Some("not-a-color".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap_err();
    assert!(error.contains("#RRGGBB"));
    assert_eq!(settings.violence_district.visuals, before);

    let error = settings
        .apply(crate::settings::SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    tracer: Some(false),
                    skeleton_thickness: Some(f32::NAN),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap_err();
    assert!(error.contains("skeleton thickness"));
    assert_eq!(settings.violence_district.visuals, before);
}

#[test]
fn player_esp_builds_role_filtered_commands_from_one_fresh_roster() {
    let mut survivor = player(Some("Survivors"));
    survivor.key.player_address = 1;
    survivor.character_address = 11;
    survivor.name = "Ada".to_string();
    (survivor.distance, survivor.health, survivor.max_health) = (24.0, 60.0, 100.0);
    survivor.sequence = 7;
    survivor.updated_at_ms = 1_000;
    survivor.parts.insert(
        "Head".to_string(),
        Vec3 {
            x: -0.5,
            y: 0.5,
            z: 0.0,
        },
    );
    survivor.parts.extend([
        ("HumanoidRootPart".to_string(), Vec3::default()),
        ("Torso".to_string(), Vec3::default()),
        ("Left Arm".to_string(), Vec3::default()),
        ("Right Arm".to_string(), Vec3::default()),
        ("Left Leg".to_string(), Vec3::default()),
        ("Right Leg".to_string(), Vec3::default()),
    ]);
    survivor.part_sizes.insert(
        "Head".to_string(),
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    );
    survivor.part_sizes.insert(
        "HumanoidRootPart".to_string(),
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 1.0,
        },
    );
    let mut killer = survivor.clone();
    killer.key.player_address = 2;
    killer.character_address = 22;
    killer.name = "Kane".to_string();
    killer.team_name = Some("Killer".to_string());
    killer.distance = 30.0;
    killer.parts.get_mut("Head").unwrap().x = 0.5;
    let roster = PlayerRosterSnapshot {
        sequence: 7,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([survivor, killer]),
        ..Default::default()
    };
    let mut matrix = Mat4::default();
    matrix.data[0] = 0.2;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    let bounds = WindowBounds {
        width: 800,
        height: 500,
        ..Default::default()
    };
    let mut settings = crate::settings::ViolenceDistrictVisualSettings {
        esp: true,
        survivor_esp: true,
        killer_esp: true,
        box_enabled: true,
        box_mode: ViolenceDistrictBoxMode::Corner,
        name: true,
        player_distance: true,
        role: true,
        health_bar: true,
        skeleton: true,
        skeleton_thickness: 2.5,
        box_thickness: 2.0,
        text_size: 16.0,
        esp_opacity: 80.0,
        ..Default::default()
    };

    let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Rect { .. }))
    );
    let corner_lines = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Line {
                color, thickness, ..
            } if *thickness == 2.0 => Some(*color),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(corner_lines.len(), 16);
    assert_eq!(
        corner_lines
            .iter()
            .filter(|color| **color == [87, 199, 134, 204])
            .count(),
        8
    );
    assert_eq!(
        corner_lines
            .iter()
            .filter(|color| **color == [230, 107, 97, 204])
            .count(),
        8
    );

    let mut downed_roster = roster.clone();
    Arc::make_mut(&mut downed_roster.players)
        .first_mut()
        .expect("survivor snapshot")
        .life_state = PlayerLifeState::Downed;
    settings.downed_indicator = true;
    settings.downed_survivor_color = "#E5AC55".to_string();
    let downed_frame = build_frame(&downed_roster, matrix, bounds, &settings, 1_000);
    assert_eq!(
        downed_frame
            .commands
            .iter()
            .filter(|command| matches!(
                command,
                DrawCommand::Line { color, thickness, .. }
                    if (*color, *thickness) == ([229, 172, 85, 204], 2.0)
            ))
            .count(),
        8
    );
    settings.downed_indicator = false;

    for text in ["Ada", "Survivor", "24 studs", "Killer"] {
        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, size, outline, .. }
                if *size == 16.0 && *outline && segments[0].text == text
        )));
    }

    settings.killer_esp = false;
    settings.box_mode = ViolenceDistrictBoxMode::Full;
    settings.tracer = true;
    settings.text_outline = false;
    let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
    assert_eq!(frame.commands.len(), 13);
    let DrawCommand::FilledRoundedRect { color, .. } = &frame.commands[2] else {
        panic!("expected health bar fill");
    };
    assert_eq!(*color, [87, 199, 134, 204]);
    assert!(matches!(
        &frame.commands[3],
        DrawCommand::Line { color, thickness, .. }
            if (*color, *thickness) == ([87, 199, 134, 204], 2.5)
    ));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line { start, end, color, thickness }
            if *start == Vec2 { x: 400.0, y: 500.0 }
                && *end == Vec2 { x: 400.0, y: 275.0 }
                && (*color, *thickness) == ([87, 199, 134, 204], 1.5)
    )));
    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::TextLine { outline: false, .. }))
    );

    let mut incomplete = roster.clone();
    Arc::make_mut(&mut incomplete.players)
        .first_mut()
        .expect("survivor snapshot")
        .parts
        .remove("Left Arm");
    let frame = build_frame(&incomplete, matrix, bounds, &settings, 1_000);
    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Line { thickness, .. } if *thickness == settings.skeleton_thickness
    )));

    let mut unreadable = roster.clone();
    let survivor = Arc::make_mut(&mut unreadable.players)
        .first_mut()
        .expect("survivor snapshot");
    survivor.health = f32::NAN;
    survivor.max_health = f32::NAN;
    let frame = build_frame(&unreadable, matrix, bounds, &settings, 1_000);
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
    );
}

#[test]
fn player_esp_stale_roster_emits_no_commands() {
    let roster = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        ..Default::default()
    };
    let settings = crate::settings::ViolenceDistrictVisualSettings {
        esp: true,
        survivor_esp: true,
        ..Default::default()
    };
    let bounds = WindowBounds {
        width: 800,
        height: 500,
        ..Default::default()
    };

    let frame = build_frame(&roster, Mat4::default(), bounds, &settings, 2_001);

    assert_eq!((frame.width, frame.height), (800, 500));
    assert!(frame.commands.is_empty());
}

#[test]
fn world_overlay_emits_only_enabled_fresh_canonical_entities() {
    let world = WorldSnapshot {
        sequence: 4,
        updated_at_ms: 1_000,
        entities: Arc::from([
            WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x1000,
                    generation: 2,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 24.0,
                generator_progress: Some(0.25),
            },
            WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x2000,
                    generation: 2,
                },
                kind: WorldEntityKind::Pallet,
                name: "Pallet".to_string(),
                position: Vec3::default(),
                distance: 12.0,
                generator_progress: None,
            },
        ]),
    };
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[15] = 1.0;
    let bounds = WindowBounds {
        width: 800,
        height: 500,
        ..Default::default()
    };
    let settings = crate::settings::ViolenceDistrictVisualSettings {
        generators: true,
        world_distance: true,
        generator_progress: true,
        text_size: 16.0,
        text_outline: false,
        esp_opacity: 80.0,
        ..Default::default()
    };

    let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
    assert!(matches!(
        commands.as_slice(),
        [DrawCommand::TextLine { position, segments, size, outline, .. }]
            if *position == Vec2 { x: 400.0, y: 250.0 }
                && segments[0].text == "Generator · 24 studs · 25%"
                && segments[0].color == [229, 172, 85, 204]
                && *size == 16.0
                && !*outline
    ));
    assert!(build_world_commands(&world, matrix, bounds, &settings, 2_001).is_empty());
}

#[test]
fn alerts_persist_and_latch_fresh_transitions() {
    let mut settings = ViolenceDistrictSettings::default();
    assert!(!settings.alerts.generator_completed);
    settings
        .apply(ViolenceDistrictPatch {
            alerts: Some(ViolenceDistrictAlertPatch {
                generator_completed: Some(true),
                survivor_downed: Some(true),
            }),
            ..Default::default()
        })
        .unwrap();
    assert!(settings.alerts.generator_completed);
    assert!(settings.alerts.survivor_downed);
    let settings: ViolenceDistrictSettings =
        serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
    assert!(settings.alerts.generator_completed);
    assert!(settings.alerts.survivor_downed);

    let mut app_settings = AppSettings::default();
    app_settings.violence_district = settings;
    let mut runtime = super::Runtime::default();
    runtime
        .world_committed(
            &app_settings,
            &generator_world(1, 1_000, 7, Some(0.5)),
            1_000,
        )
        .unwrap();
    assert_eq!(runtime.take_notice(), None);

    runtime
        .world_committed(
            &app_settings,
            &generator_world(2, 1_010, 7, Some(1.0)),
            1_010,
        )
        .unwrap();
    let notice = runtime
        .take_notice()
        .expect("fresh incomplete-to-complete transition should latch");
    assert_eq!(notice.title, "Generator completed");
    assert_eq!(
        notice.description,
        "A generator reached 100% repair progress"
    );
    assert_eq!(notice.kind, GameNotificationKind::Success);
    assert_eq!(notice.source_key.address, 0x1000);
    assert_eq!(notice.source_key.generation, 7);
    assert_eq!(notice.source_sequence, 2);
    assert_eq!(notice.observed_at_ms, 1_010);
    assert_eq!(runtime.take_notice(), None);

    runtime
        .world_committed(
            &app_settings,
            &generator_world(3, 1_020, 8, Some(0.5)),
            1_020,
        )
        .unwrap();
    runtime
        .world_committed(
            &app_settings,
            &generator_world(4, 1_030, 8, Some(1.0)),
            1_030,
        )
        .unwrap();
    app_settings.violence_district.alerts.generator_completed = false;
    runtime.control(&app_settings, Instant::now()).unwrap();
    assert_eq!(runtime.take_notice(), None);

    let mut survivor = player(Some("Survivors"));
    survivor.key = PlayerKey {
        player_address: 0x2000,
        generation: 3,
    };
    survivor.life_state = PlayerLifeState::Alive;
    let mut roster = PlayerRosterSnapshot {
        sequence: 10,
        updated_at_ms: 2_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([survivor.clone()]),
        ..Default::default()
    };
    runtime
        .player_roster_committed(&app_settings, &roster)
        .unwrap();
    assert_eq!(runtime.take_notice(), None);

    survivor.life_state = PlayerLifeState::Downed;
    roster.sequence = 11;
    roster.updated_at_ms = 2_010;
    roster.players = Arc::from([survivor.clone()]);
    runtime
        .player_roster_committed(&app_settings, &roster)
        .unwrap();
    let notice = runtime
        .take_notice()
        .expect("fresh alive-to-downed transition should latch");
    assert_eq!(notice.title, "Survivor downed");
    assert_eq!(notice.description, "A survivor entered the downed state");
    assert_eq!(notice.kind, GameNotificationKind::Warning);
    assert_eq!(notice.source_key.address, 0x2000);
    assert_eq!(notice.source_key.generation, 3);
    assert_eq!(notice.source_sequence, 11);
    assert_eq!(notice.observed_at_ms, 2_010);

    roster.sequence = 12;
    roster.updated_at_ms = 2_020;
    runtime
        .player_roster_committed(&app_settings, &roster)
        .unwrap();
    assert_eq!(runtime.take_notice(), None);

    survivor.life_state = PlayerLifeState::Alive;
    roster.sequence = 13;
    roster.updated_at_ms = 2_030;
    roster.players = Arc::from([survivor.clone()]);
    runtime
        .player_roster_committed(&app_settings, &roster)
        .unwrap();
    survivor.life_state = PlayerLifeState::Downed;
    roster.sequence = 14;
    roster.updated_at_ms = 2_040;
    roster.players = Arc::from([survivor]);
    runtime
        .player_roster_committed(&app_settings, &roster)
        .unwrap();
    app_settings.violence_district.alerts.survivor_downed = false;
    runtime.control(&app_settings, Instant::now()).unwrap();
    assert_eq!(runtime.take_notice(), None);
}

#[test]
fn alerts_fail_closed_without_a_fresh_baseline() {
    let enabled = ViolenceDistrictAlertSettings {
        generator_completed: true,
        survivor_downed: true,
    };
    let mut alerts = AlertState::default();

    alerts.update(enabled, &generator_world(1, 1_000, 7, Some(1.0)), 1_000);
    assert_eq!(alerts.take_generator_completed(), None);
    alerts.update(enabled, &generator_world(1, 1_000, 7, Some(1.0)), 2_500);
    assert_eq!(alerts.take_generator_completed(), None);

    alerts.update(enabled, &generator_world(2, 1_001, 7, Some(0.5)), 2_500);
    alerts.update(enabled, &generator_world(3, 2_500, 7, Some(1.0)), 2_500);
    assert_eq!(alerts.take_generator_completed(), None);

    alerts.update(enabled, &generator_world(4, 2_510, 8, Some(0.5)), 2_510);
    alerts.update(enabled, &generator_world(5, 2_520, 8, Some(1.0)), 2_520);
    alerts.update(
        ViolenceDistrictAlertSettings::default(),
        &WorldSnapshot::default(),
        2_520,
    );
    assert_eq!(alerts.take_generator_completed(), None);

    let mut survivor = player(Some("Survivors"));
    survivor.key = PlayerKey {
        player_address: 0x2000,
        generation: 3,
    };
    survivor.life_state = PlayerLifeState::Downed;
    let mut roster = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([survivor.clone()]),
        ..Default::default()
    };
    alerts.update_players(enabled, &roster);
    assert_eq!(alerts.take_survivor_downed(), None);

    survivor.life_state = PlayerLifeState::Alive;
    roster.sequence = 2;
    roster.updated_at_ms = 1_010;
    roster.players = Arc::from([survivor.clone()]);
    alerts.update_players(enabled, &roster);
    survivor.life_state = PlayerLifeState::Downed;
    roster.sequence = 3;
    roster.updated_at_ms = 2_500;
    roster.players = Arc::from([survivor.clone()]);
    alerts.update_players(enabled, &roster);
    assert_eq!(alerts.take_survivor_downed(), None);

    survivor.life_state = PlayerLifeState::Unknown;
    roster.sequence = 4;
    roster.updated_at_ms = 2_510;
    roster.players = Arc::from([survivor.clone()]);
    alerts.update_players(enabled, &roster);
    survivor.life_state = PlayerLifeState::Downed;
    roster.sequence = 5;
    roster.updated_at_ms = 2_520;
    roster.players = Arc::from([survivor]);
    alerts.update_players(enabled, &roster);
    assert_eq!(alerts.take_survivor_downed(), None);
}
