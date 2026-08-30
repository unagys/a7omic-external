use std::sync::Arc;

use crate::games::game_runtime::{GameNotificationKind, GameRuntime};
use crate::process::WindowBounds;
use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldEntitySnapshot, WorldSnapshot};
use crate::settings::{
    AppSettings, ViolenceDistrictAlertPatch, ViolenceDistrictAlertSettings, ViolenceDistrictPatch,
    ViolenceDistrictPlayerSettings, ViolenceDistrictSettings, ViolenceDistrictVisualPatch,
};
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec3};

use super::alerts::AlertState;
use super::player::{assist_plan, modifier_settings, stun_allowed};
use super::player_esp::build_frame;
use super::player_role::{ViolenceDistrictRole, detect_player_role};
use super::player_state::ViolenceDistrictPlayerState;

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
fn player_settings_reuse_the_shared_modifier_contract() {
    let mut settings = AppSettings::default();
    settings.violence_district.player.walk_speed = false;
    settings.violence_district.player.no_slow = true;
    settings.violence_district.player.no_stun = true;
    settings.violence_district.player.auto_sprint = true;
    settings.violence_district.player.speed = 48.0;
    settings.violence_district.player.jump_power = true;
    settings.violence_district.player.jump_height = 64.0;
    settings.violence_district.player.fov = 82.0;

    let modifiers = modifier_settings(&settings);

    assert!(modifiers.walkspeed_enabled);
    assert_eq!(modifiers.walkspeed, 48.0);
    assert!(modifiers.jump_power_enabled);
    assert_eq!(modifiers.jump_power, 64.0);
    assert!(modifiers.camera_fov_enabled);
    assert_eq!(modifiers.camera_fov_degrees, 82.0);
    assert!(!modifiers.noclip_enabled);
    assert!(!modifiers.fly_enabled);
    assert!(!modifiers.spinbot_enabled);
}

#[test]
fn no_stun_does_not_silently_enable_walk_speed() {
    let mut settings = AppSettings::default();
    settings.violence_district.player.no_stun = true;

    assert!(!modifier_settings(&settings).walkspeed_enabled);
}

#[test]
fn remaining_player_assists_are_typed_and_default_off() {
    let settings = AppSettings::default().violence_district.player;

    assert!(!settings.no_stun);
    assert!(!settings.no_fall_damage);
    assert!(!settings.auto_wiggle);
    assert!(!settings.no_camera_shake);
}

#[test]
fn player_assists_only_mutate_the_matching_live_state() {
    let settings = ViolenceDistrictPlayerSettings {
        no_stun: true,
        no_fall_damage: true,
        auto_wiggle: true,
        no_camera_shake: true,
        ..Default::default()
    };

    let alive = assist_plan(settings, ViolenceDistrictPlayerState::Alive);
    assert!(alive.clear_stun);
    assert_eq!(alive.camera_offset, Some(Vec3::default()));

    let carried = assist_plan(settings, ViolenceDistrictPlayerState::Carried);
    assert!(!carried.clear_stun);
    assert_eq!(carried.camera_offset, Some(Vec3::default()));

    assert!(stun_allowed(
        ViolenceDistrictPlayerState::Unknown,
        Some(100.0)
    ));
    assert!(!stun_allowed(
        ViolenceDistrictPlayerState::Unknown,
        Some(20.0)
    ));
}

#[test]
fn player_settings_clamp_external_write_values() {
    let mut settings = AppSettings::default();
    settings.violence_district.player.speed = f32::INFINITY;
    settings.violence_district.player.jump_height = -50.0;
    settings.violence_district.player.fov = 200.0;

    let modifiers = modifier_settings(&settings);

    assert_eq!(modifiers.walkspeed, 150.0);
    assert_eq!(modifiers.jump_power, 0.0);
    assert_eq!(modifiers.camera_fov_degrees, 120.0);
}

#[test]
fn player_esp_settings_apply_atomically() {
    let mut settings = AppSettings::default();

    settings
        .apply(crate::settings::SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    esp: Some(true),
                    survivor_esp: Some(true),
                    box_enabled: Some(true),
                    player_distance: Some(true),
                    player_max_distance: Some(1_250.0),
                    survivor_color: Some("#57c786".to_string()),
                    box_thickness: Some(2.0),
                    text_size: Some(16.0),
                    esp_opacity: Some(80.0),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    let visuals = &settings.violence_district.visuals;
    assert!(visuals.esp);
    assert!(visuals.survivor_esp);
    assert!(visuals.box_enabled);
    assert!(visuals.player_distance);
    assert_eq!(visuals.player_max_distance, 1_250.0);
    assert_eq!(visuals.survivor_color, "#57C786");
    assert_eq!(visuals.box_thickness, 2.0);
    assert_eq!(visuals.text_size, 16.0);
    assert_eq!(visuals.esp_opacity, 80.0);

    let before = visuals.clone();
    let error = settings
        .apply(crate::settings::SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    killer_esp: Some(true),
                    killer_color: Some("red".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap_err();

    assert_eq!(error, "color must use #RRGGBB");
    assert_eq!(settings.violence_district.visuals, before);
}

#[test]
fn player_esp_builds_role_filtered_commands_from_one_fresh_roster() {
    let mut survivor = player(Some("Survivors"));
    survivor.key.player_address = 1;
    survivor.character_address = 11;
    survivor.name = "Ada".to_string();
    survivor.distance = 24.0;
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
    survivor
        .parts
        .insert("HumanoidRootPart".to_string(), Vec3::default());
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
        name: true,
        player_distance: true,
        role: true,
        box_thickness: 2.0,
        text_size: 16.0,
        esp_opacity: 80.0,
        ..Default::default()
    };

    let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
    let colors = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Rect {
                color, thickness, ..
            } => {
                assert_eq!(*thickness, 2.0);
                Some(*color)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let texts = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::TextLine { segments, size, .. } => {
                assert_eq!(*size, 16.0);
                Some(segments[0].text.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(colors, vec![[87, 199, 134, 204], [230, 107, 97, 204]]);
    assert!(texts.contains(&"Ada"));
    assert!(texts.contains(&"Survivor"));
    assert!(texts.contains(&"24 studs"));
    assert!(texts.contains(&"Killer"));

    settings.killer_esp = false;
    let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
    assert_eq!(
        frame
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Rect { .. }))
            .count(),
        1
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
fn generator_completed_persists_and_latches_one_fresh_transition() {
    let mut settings = ViolenceDistrictSettings::default();
    assert!(!settings.alerts.generator_completed);
    settings
        .apply(ViolenceDistrictPatch {
            alerts: Some(ViolenceDistrictAlertPatch {
                generator_completed: Some(true),
            }),
            ..Default::default()
        })
        .unwrap();
    assert!(settings.alerts.generator_completed);
    let settings: ViolenceDistrictSettings =
        serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
    assert!(settings.alerts.generator_completed);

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
            &generator_world(3, 1_020, 7, Some(1.0)),
            1_020,
        )
        .unwrap();
    assert_eq!(runtime.take_notice(), None);
}

#[test]
fn generator_completed_fails_closed_without_a_fresh_baseline() {
    let enabled = ViolenceDistrictAlertSettings {
        generator_completed: true,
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
}
