use super::*;
use crate::process::WindowBounds;
use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus};
use crate::services::world::WorldEntityKind;
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec3};
use std::sync::Arc;

fn player(address: usize, x: f32, distance: f32, team: &str) -> PlayerSnapshot {

    let position = Vec3 { x, y: 0.0, z: 0.0 };
    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 1 },
        character_address: address + 100,
        position: Some(position),
        team_name: Some(team.into()),
        display_name: "Fixture".into(),
        parts: [
            ("Head".into(), Vec3 { y: 0.5, ..position }),
            ("HumanoidRootPart".into(), position),
        ]
        .into(),
        part_sizes: [
            ("Head".into(), Vec3 { x: 1.0, y: 1.0, z: 1.0 }),
            ("HumanoidRootPart".into(), Vec3 { x: 2.0, y: 2.0, z: 1.0 }),
        ]
        .into(),
        health: 60.0,
        max_health: 100.0,
        distance,
        sequence: 7,
        updated_at_ms: 1_000,
        ..Default::default()
    }

}

fn source(players: Vec<PlayerSnapshot>) -> GameFrameSource {

    let mut matrix = Mat4::default();
    matrix.data[0] = 0.2;
    matrix.data[5] = 0.1;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    GameFrameSource {
        profile: crate::state::GameProfile::ViolenceDistrict,
        roster_sequence: 7,
        roster: PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from(players),
            ..Default::default()
        },
        local_player: None,
        place_id: None,
        camera_forward: None,
        view_projection: matrix,
        bounds: WindowBounds { width: 800, height: 500, ..Default::default() },
    }

}

fn settings(preset: ViolenceDistrictEspPreset) -> ViolenceDistrictVisualSettings {

    ViolenceDistrictVisualSettings {
        esp: true,
        survivor_esp: true,
        killer_esp: true,
        generators: true,
        exit_gates: true,
        esp_preset: preset,
        downed_indicator: true,
        health_bar: true,
        player_distance: true,
        ..Default::default()
    }

}

fn world() -> WorldSnapshot {

    WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey { address: 9, generation: 1 },
            kind: WorldEntityKind::ExitGate,
            name: "Gate".into(),
            position: Vec3::default(),
            distance: 20.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: None,
        }]),
    }

}

#[test]
fn one_focus_is_shared_by_players_and_world_and_tracks_the_camera() {

    let mut source = source(vec![player(1, 1.0, 40.0, "Survivors")]);
    let world = world();
    let settings = settings(ViolenceDistrictEspPreset::Focus);
    let (view, _) = collect(&source, Some(&world), &settings, 1_000);
    assert_eq!(view.focus, Some(Target::World(world.entities[0].key)));
    source.view_projection.data[3] = -0.2;
    let (view, _) = collect(&source, Some(&world), &settings, 1_000);
    assert_eq!(
        view.focus,
        Some(Target::Player(source.roster.players[0].key))
    );
    source.view_projection.data[3] = 4.0;
    assert_eq!(
        collect(&source, Some(&world), &settings, 1_000).0.focus,
        None
    );

}

#[test]
fn preset_labels_use_the_same_observed_readiness_and_state_expiry() {

    let mut killer = player(1, 0.0, 20.0, "Killer");
    killer.state_updated_at_ms = 1_000;
    killer.control.spear_count = Some(2);
    killer.control.spear_passive = Some(false);
    let source = source(vec![killer]);
    let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
    settings.item_readiness = true;
    let (view, markers) = collect(&source, None, &settings, 1_000);
    let text = |commands: Vec<DrawCommand>| {
        commands
            .into_iter()
            .filter_map(|command| match command {

                DrawCommand::TextLine { segments, .. } => Some(
                    segments
                        .into_iter()
                        .map(|segment| segment.text)
                        .collect::<String>(),
                ),
                _ => None,

            })
            .collect::<String>()
    };
    let fresh = text(super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_100));
    assert!(fresh.contains("Spears 2 · Passive inactive"));
    let stale = text(super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_501));
    assert!(!stale.contains("Spears 2"));
    assert!(stale.contains("Readiness unknown"));

}

#[test]
fn preset_item_label_expires_without_a_new_state_sample() {

    let mut survivor = player(1, 0.0, 20.0, "Survivors");
    survivor.equipped_tool = Some("Flashlight".into());
    survivor.state_updated_at_ms = 1_000;
    survivor.updated_at_ms = 1_500;
    let mut source = source(vec![survivor]);
    source.roster.updated_at_ms = 1_500;
    let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
    settings.equipped_item = true;
    let (view, markers) = collect(&source, None, &settings, 1_500);
    assert_eq!(markers.len(), 1);
    let text = |now_ms| {
        super::super::esp_labels::draw(&markers, view, &settings, 800, 500, now_ms)
            .into_iter()
            .filter_map(|command| match command {

                DrawCommand::TextLine { segments, .. } => Some(
                    segments
                        .into_iter()
                        .map(|segment| segment.text)
                        .collect::<String>(),
                ),
                _ => None,

            })
            .collect::<String>()
    };
    assert!(text(1_500).contains("Flashlight"));
    let expired = text(1_501);
    assert!(!expired.contains("Flashlight"));
    assert!(expired.contains("Item unknown"));

}

#[test]
fn contextual_keeps_far_threats_detailed_and_other_far_players_as_icons() {

    let source = source(vec![
        player(1, -2.0, 220.0, "Survivors"),
        player(2, 2.0, 220.0, "Killer"),
    ]);
    let settings = settings(ViolenceDistrictEspPreset::Contextual);
    let (view, markers) = collect(&source, None, &settings, 1_000);
    assert_eq!(markers.len(), 2);
    assert!(markers[0].urgent);
    assert!(view.detail(markers[0].target, markers[0].distance, markers[0].urgent));
    assert!(!view.detail(markers[1].target, markers[1].distance, markers[1].urgent));
    let commands = super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::TextLine { .. }))
            .count(),
        1
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::FilledMesh { .. }))
            .count(),
        2
    );

}

#[test]
fn stale_disabled_and_local_targets_cannot_win_focus() {

    let mut source = source(vec![player(1, 0.0, 20.0, "Survivors")]);
    source.local_player = Some(Arc::new(source.roster.players[0].clone()));
    let mut settings = settings(ViolenceDistrictEspPreset::Focus);
    assert!(collect(&source, None, &settings, 1_000).1.is_empty());
    source.local_player = None;
    assert!(
        collect(&source, Some(&world()), &settings, 2_001)
            .1
            .is_empty()
    );
    settings.survivor_esp = false;
    settings.exit_gates = false;
    assert!(
        collect(&source, Some(&world()), &settings, 1_000)
            .1
            .is_empty()
    );
    settings.survivor_esp = true;
    Arc::make_mut(&mut source.roster.players)[0].sequence = 6;
    assert!(collect(&source, None, &settings, 1_000).1.is_empty());

}

#[test]
fn compact_downed_indicator_is_readable_with_identity_switches_off() {

    let mut player = player(1, 0.0, 200.0, "Survivors");
    player.life_state = PlayerLifeState::Downed;
    player.state_updated_at_ms = 1_000;
    let source = source(vec![player]);
    let mut settings = settings(ViolenceDistrictEspPreset::Focus);
    settings.survivor_display_name = false;
    settings.player_distance = false;
    let (view, markers) = collect(&source, None, &settings, 1_000);
    let commands = super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == "Downed"))));

}

#[test]
fn preset_generator_detail_keeps_known_partial_and_zero_activity() {

    let source = source(Vec::new());
    let mut world = world();
    let entity = &mut Arc::make_mut(&mut world.entities)[0];
    entity.kind = WorldEntityKind::Generator;
    entity.generator_activity.number = Some(4);
    entity.generator_activity.repairing = Some(0);
    entity.generator_activity.kicks = None;
    entity.generator_activity.trend = Some(crate::services::world::GeneratorTrend::Rising);
    entity.generator_progress = Some(0.0);
    let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
    settings.generator_progress = true;
    let (view, markers) = collect(&source, Some(&world), &settings, 1_000);
    let commands = super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
    let text = commands
        .into_iter()
        .filter_map(|command| match command {

            DrawCommand::TextLine { segments, .. } => Some(
                segments
                    .into_iter()
                    .map(|segment| segment.text)
                    .collect::<String>(),
            ),
            _ => None,

        })
        .collect::<String>();
    assert!(text.contains("Generator 4"));
    assert!(text.contains("0%"));
    assert!(text.contains("0 repairing · ? kicks · rising"));

}

#[test]
fn preset_generator_activity_obeys_toggle_kind_and_progress_bounds() {

    let source = source(Vec::new());
    let mut world = world();
    let entity = &mut Arc::make_mut(&mut world.entities)[0];
    entity.kind = WorldEntityKind::Generator;
    entity.generator_activity.repairing = Some(2);
    entity.generator_activity.kicks = Some(1);
    entity.generator_progress = Some(1.5);
    let mut settings = settings(ViolenceDistrictEspPreset::Contextual);
    settings.generator_progress = true;
    let collect_text = |world: &WorldSnapshot, settings: &ViolenceDistrictVisualSettings| {

        let (view, markers) = collect(&source, Some(world), settings, 1_000);
        super::super::esp_labels::draw(&markers, view, settings, 800, 500, 1_000)
            .into_iter()
            .filter_map(|command| match command {

                DrawCommand::TextLine { segments, .. } => Some(
                    segments
                        .into_iter()
                        .map(|segment| segment.text)
                        .collect::<String>(),
                ),
                _ => None,

            })
            .collect::<String>()

    };
    let invalid = collect_text(&world, &settings);
    assert!(invalid.contains("2 repairing · 1 kicks"));
    assert!(!invalid.contains("150%"));
    settings.generator_progress = false;
    let disabled = collect_text(&world, &settings);
    assert!(!disabled.contains("repairing"));
    assert!(!disabled.contains("kicks"));
    Arc::make_mut(&mut world.entities)[0].kind = WorldEntityKind::ExitGate;
    settings.generator_progress = true;
    let gate = collect_text(&world, &settings);
    assert!(!gate.contains("repairing"));
    assert!(!gate.contains("kicks"));

}

#[test]
fn generator_pause_remains_optional_and_independent_from_activity() {

    let mut world = world();
    let entity = &mut Arc::make_mut(&mut world.entities)[0];
    entity.kind = WorldEntityKind::Generator;
    entity.generator_activity = Default::default();
    assert_eq!(
        super::super::world_overlay::generator_activity_text(entity),
        None
    );
    entity.generator_activity.paused = Some(false);
    assert_eq!(
        super::super::world_overlay::generator_activity_text(entity),
        None
    );
    entity.generator_activity.paused = Some(true);
    assert_eq!(
        super::super::world_overlay::generator_activity_text(entity).as_deref(),
        Some("? repairing · ? kicks · paused")
    );
    entity.generator_activity.trend = Some(crate::services::world::GeneratorTrend::Falling);
    assert_eq!(
        super::super::world_overlay::generator_activity_text(entity).as_deref(),
        Some("? repairing · ? kicks · falling · paused")
    );

}

#[test]
fn expired_downed_state_cannot_drive_preset_urgency_color_or_icon() {

    let mut player = player(1, 0.0, 200.0, "Survivors");
    player.life_state = PlayerLifeState::Downed;
    player.state_updated_at_ms = 499;
    let source = source(vec![player]);
    let settings = settings(ViolenceDistrictEspPreset::Contextual);
    let (view, markers) = collect(&source, None, &settings, 1_000);
    assert_eq!(markers.len(), 1);
    assert!(!markers[0].urgent);
    let commands = super::super::esp_labels::draw(&markers, view, &settings, 800, 500, 1_000);
    assert!(!commands.iter().any(|command| matches!(command,
        DrawCommand::TextLine { segments, .. }
            if segments.iter().any(|segment| segment.text.contains("Downed"))
    )));
    let heart = crate::shared::render::icons::heart(Vec2::default(), 11.0);
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::FilledMesh { indices, .. } if *indices == heart.indices
    )));
    let survivor = crate::shared::render::parse_color(&settings.survivor_color);
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::FilledMesh { color, .. } if color[..3] == survivor[..3]
    )));

}
