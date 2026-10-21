use std::sync::Arc;

use crate::games::game_runtime::{GameFrameHost, GameFrameSource, GameFrameSourceHost, GameRuntime};
use crate::process::WindowBounds;
use crate::services::players::{PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::settings::{
    AppSettings, ViolenceDistrictCombatPatch, ViolenceDistrictPatch, ViolenceDistrictSettings,
    ViolenceDistrictTargetMode,
};
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::shared_math::{Mat4, Vec2, Vec3};
use crate::state::GameProfile;

use super::Runtime;

struct Host {
    source: GameFrameSource,
    silent_overlay_calls: std::cell::Cell<usize>,
}

impl GameFrameSourceHost for Host {
    fn frame_source(&self, _profile: GameProfile, _bounds: WindowBounds) -> Result<Option<GameFrameSource>, String> {

        Ok(Some(self.source.clone()))

    }
}

impl GameFrameHost for Host {
    fn draw_silent_overlay(
        &self,
        _frame: &mut RenderFrame,
        _settings: &crate::settings::UniversalSilentSettings,
    ) -> Option<PlayerKey> {

        self.silent_overlay_calls.set(self.silent_overlay_calls.get() + 1);
        None

    }

    fn build_universal_frame(&mut self, _settings: &AppSettings, _bounds: WindowBounds) -> Result<RenderFrame, String> {

        panic!("VD targeting must reuse the shared frame source")

    }
}

fn player(id: usize, team: &str, position: Vec3, timestamp: u64) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: id, generation: 1 },
        character_address: id + 0x1000,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        position: Some(position),
        sequence: 1,
        updated_at_ms: timestamp,
        ..Default::default()
    }

}

fn host(local_team: &str, target_team: &str) -> Host {

    let timestamp = crate::shared::time::unix_ms();
    Host {
        silent_overlay_calls: std::cell::Cell::new(0),
        source: GameFrameSource {
            profile: GameProfile::ViolenceDistrict,
            roster_sequence: 1,
            local_player: Some(Arc::new(player(1, local_team, Vec3::default(), timestamp))),
            place_id: None,
            camera_forward: None,
            roster: PlayerRosterSnapshot {
                sequence: 1,
                updated_at_ms: timestamp,
                status: PlayerRosterStatus::Ready,
                players: Arc::from([
                    player(2, target_team, Vec3 { x: 3.0, y: 0.0, z: -10.0 }, timestamp),
                    player(3, target_team, Vec3 { x: 0.0, y: 0.0, z: -20.0 }, timestamp),
                ]),
                ..Default::default()
            },
            view_projection: Mat4 {
                data: [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -0.2, 0.0, 0.0, -1.0, 0.0,
                ],
            },
            bounds: WindowBounds { x: 400, y: 200, width: 1000, height: 1000 },
        },
    }

}

fn indicator(runtime: &mut Runtime, host: &mut Host, settings: &AppSettings) -> Option<Vec2> {

    let bounds = host.source.bounds;
    let frame = runtime.render(host, settings, bounds).unwrap();
    let centers: Vec<_> = frame
        .commands
        .iter()
        .filter_map(|command| match command {

            DrawCommand::Circle { center, color: [255, 255, 255, 255], .. } => Some(*center),
            _ => None,

        })
        .collect();
    assert!(
        centers.len() <= 1,
        "only the selected target gets an indicator"
    );
    centers.first().copied()

}

#[test]
fn every_preset_honors_native_box_and_tracer_switches() {

    use crate::settings::ViolenceDistrictEspPreset;

    let mut host = host("Survivors", "Killer");
    for player in Arc::make_mut(&mut host.source.roster.players) {

        let position = player.position.unwrap();
        player.distance = 20.0;
        player.parts.insert("Head".into(), Vec3 { y: 2.0, ..position });
        player.parts.insert("HumanoidRootPart".into(), position);
        player.part_sizes.insert("Head".into(), Vec3 { x: 1.0, y: 1.0, z: 1.0 });
        player.part_sizes.insert("HumanoidRootPart".into(), Vec3 { x: 2.0, y: 2.0, z: 1.0 });

    }
    let mut runtime = Runtime::default();
    let bounds = host.source.bounds;
    for preset in [
        ViolenceDistrictEspPreset::Minimal,
        ViolenceDistrictEspPreset::Contextual,
        ViolenceDistrictEspPreset::Focus,
        ViolenceDistrictEspPreset::Detailed,
    ] {

        let mut settings = AppSettings::default();
        settings.violence_district.visuals.esp = true;
        settings.violence_district.visuals.esp_preset = preset;
        settings.violence_district.visuals.facing_direction = false;
        settings.violence_district.visuals.box_enabled = true;
        settings.violence_district.visuals.tracer = true;
        let frame = runtime.render(&mut host, &settings, bounds).unwrap();
        assert_eq!(
            frame
                .commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Rect { .. }))
                .count(),
            2,
            "{preset:?}"
        );
        assert_eq!(frame.commands.iter().filter(|command| matches!(command, DrawCommand::Line { start, .. } if start.y == bounds.height as f32)).count(), 1, "{preset:?}");
        settings.violence_district.visuals.box_enabled = false;
        settings.violence_district.visuals.tracer = false;
        let frame = runtime.render(&mut host, &settings, bounds).unwrap();
        assert!(
            !frame
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Rect { .. }))
        );
        assert!(!frame.commands.iter().any(|command| matches!(command, DrawCommand::Line { start, .. } if start.y == bounds.height as f32)));

    }

}

#[test]
fn silent_visuals_follow_current_weapon_aiming_and_hide_on_cancel_or_stale_state() {

    let mut host = host("Killer", "Survivors");
    let mut runtime = Runtime::default();
    let bounds = host.source.bounds;
    let mut settings = AppSettings::default();
    settings.violence_district.silent_aim.binding.enabled = true;
    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
    local.state_updated_at_ms = local.updated_at_ms;
    local.control.weapon_aiming = Some(false);
    runtime.render(&mut host, &settings, bounds).unwrap();
    assert_eq!(host.silent_overlay_calls.get(), 0);
    Arc::make_mut(host.source.local_player.as_mut().unwrap()).control.weapon_aiming = Some(true);
    runtime.render(&mut host, &settings, bounds).unwrap();
    assert_eq!(host.silent_overlay_calls.get(), 1);
    Arc::make_mut(host.source.local_player.as_mut().unwrap()).control.weapon_aiming = Some(false);
    runtime.render(&mut host, &settings, bounds).unwrap();
    assert_eq!(host.silent_overlay_calls.get(), 1);
    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
    local.control.weapon_aiming = Some(true);
    local.state_updated_at_ms = 0;
    runtime.render(&mut host, &settings, bounds).unwrap();
    assert_eq!(host.silent_overlay_calls.get(), 1);

}

#[test]
fn target_controls_change_the_native_frame_and_survive_settings_roundtrip() {

    let mut runtime = Runtime::default();
    let mut host = host("Survivors", "Killer");
    let mut settings = AppSettings::default();
    let patch = serde_json::from_value(serde_json::json!({
    "combat": { "target_indicator": true, "target_mode": "nearest", "target_max_distance": 150.0, "target_fov": 120.0, "ignore_downed": true }
})).unwrap();
    settings.violence_district.apply(patch).unwrap();
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 650.0, y: 500.0 })
    );

    settings
        .violence_district
        .apply(ViolenceDistrictPatch {
            combat: Some(ViolenceDistrictCombatPatch {
                target_mode: Some(ViolenceDistrictTargetMode::ClosestToCrosshair),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    settings.violence_district =
        serde_json::from_str(&serde_json::to_string(&settings.violence_district).unwrap()).unwrap();
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 500.0, y: 500.0 })
    );

    settings.violence_district.combat.target_indicator = false;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);

}

#[test]
fn targeting_defaults_are_opt_in_and_invalid_patches_are_atomic() {

    let mut settings: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
    assert!(!settings.combat.target_indicator);
    let before = settings.clone();
    for invalid in [f32::NAN, f32::INFINITY, 9.0, 1001.0] {

        assert!(
            settings
                .apply(ViolenceDistrictPatch {
                    combat: Some(ViolenceDistrictCombatPatch {
                        target_indicator: Some(true),
                        target_max_distance: Some(invalid),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);

    }
    for invalid in [f32::NAN, f32::NEG_INFINITY, 9.0, 361.0] {

        assert!(
            settings
                .apply(ViolenceDistrictPatch {
                    combat: Some(ViolenceDistrictCombatPatch {
                        target_indicator: Some(true),
                        target_fov: Some(invalid),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);

    }

}

#[test]
fn native_target_fov_uses_degrees_independent_of_camera_zoom() {

    let mut runtime = Runtime::default();
    let mut host = host("Survivors", "Killer");
    let mut settings = AppSettings::default();
    settings.violence_district.combat.target_indicator = true;
    for (zoom, expected_x) in [(0.5, 575.0), (2.0, 800.0)] {

        host.source.view_projection.data[0] = zoom;
        host.source.view_projection.data[5] = zoom;
        settings.violence_district.combat.target_fov = 40.0;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 {
                x: expected_x,
                y: 500.0
            })
        );
        settings.violence_district.combat.target_fov = 30.0;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 500.0, y: 500.0 })
        );

    }
    settings.violence_district.combat.target_max_distance = 15.0;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);

}

#[test]
fn native_targeting_tracks_camera_rotation_translation_and_viewport() {

    let mut runtime = Runtime::default();
    let mut host = host("Survivors", "Killer");
    let mut settings = AppSettings::default();
    settings.violence_district.combat.target_indicator = true;
    host.source.bounds.width = 800;
    host.source.bounds.height = 600;
    host.source.view_projection = Mat4 {
        data: [
            0.0, 0.0, 0.75, -37.5, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -100.2, 1.0, 0.0, 0.0, -100.0,
        ],
    };
    Arc::make_mut(host.source.local_player.as_mut().unwrap()).position = Some(Vec3 { x: 100.0, y: 0.0, z: 50.0 });
    let players = Arc::make_mut(&mut host.source.roster.players);
    players[0].position = Some(Vec3 { x: 110.0, y: 0.0, z: 53.0 });
    players[1].position = Some(Vec3 { x: 120.0, y: 0.0, z: 50.0 });

    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 490.0, y: 300.0 })
    );
    settings.violence_district.combat.target_fov = 30.0;
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 400.0, y: 300.0 })
    );

}

#[test]
fn native_targeting_uses_existing_roles_and_downed_state() {

    let mut runtime = Runtime::default();
    let mut host = host("Killer", "Survivors");
    let mut settings = AppSettings::default();
    settings.violence_district.combat.target_indicator = true;
    Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Downed;
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 500.0, y: 500.0 })
    );
    settings.violence_district.combat.ignore_downed = false;
    Arc::make_mut(&mut host.source.roster.players)[0].health = 0.0;
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 650.0, y: 500.0 })
    );
    Arc::make_mut(&mut host.source.roster.players)[0].health = 100.0;
    Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Unknown;
    settings.violence_district.combat.ignore_downed = true;
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 650.0, y: 500.0 })
    );
    assert_eq!(
        host.source.roster.players[0].life_state,
        PlayerLifeState::Unknown
    );
    for state in [PlayerLifeState::Carried, PlayerLifeState::Hooked] {

        Arc::make_mut(&mut host.source.roster.players)[0].life_state = state;
        assert_eq!(
            indicator(&mut runtime, &mut host, &settings),
            Some(Vec2 { x: 500.0, y: 500.0 })
        );

    }
    Arc::make_mut(&mut host.source.roster.players)[1].team_name = Some("Killer".to_string());
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name = Some("Spectator".to_string());
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);

}

#[test]
fn native_targeting_drops_missing_stale_and_invalid_snapshots() {

    let mut runtime = Runtime::default();
    let mut host = host("Survivors", "Killer");
    let mut settings = AppSettings::default();
    settings.violence_district.combat.target_indicator = true;
    let original = host.source.clone();
    assert!(indicator(&mut runtime, &mut host, &settings).is_some());

    host.source.local_player = None;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original.clone();
    host.source.roster.updated_at_ms = 1;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original.clone();
    host.source.roster.status = PlayerRosterStatus::Stale;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original.clone();
    host.source.view_projection.data[0] = f32::NAN;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original.clone();
    host.source.view_projection = Mat4::default();
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original.clone();
    let players = Arc::make_mut(&mut host.source.roster.players);
    players[0].sequence = 2;
    players[1].key.generation = 0;
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);
    host.source = original;
    let players = Arc::make_mut(&mut host.source.roster.players);
    players[0].position = Some(Vec3 { x: 0.0, y: 0.0, z: 10.0 });
    players[1].position = Some(Vec3 { x: f32::NAN, y: 0.0, z: -20.0 });
    assert_eq!(indicator(&mut runtime, &mut host, &settings), None);

}

#[test]
fn target_ties_are_stable_when_the_roster_order_changes() {

    let mut runtime = Runtime::default();
    let mut host = host("Survivors", "Killer");
    let mut settings = AppSettings::default();
    settings.violence_district.combat.target_indicator = true;
    Arc::make_mut(&mut host.source.roster.players)[1].position = Some(Vec3 { x: -3.0, y: 0.0, z: -10.0 });
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 650.0, y: 500.0 })
    );
    Arc::make_mut(&mut host.source.roster.players).reverse();
    assert_eq!(
        indicator(&mut runtime, &mut host, &settings),
        Some(Vec2 { x: 650.0, y: 500.0 })
    );

}

#[test]
fn targeting_keeps_the_shared_motion_demand_when_player_esp_is_off() {

    let runtime = Runtime::default();
    let mut settings = AppSettings::default();
    assert!(!runtime.demand(&settings).full_skeleton);
    settings.violence_district.combat.target_indicator = true;
    assert!(runtime.demand(&settings).full_skeleton);
    settings.violence_district.combat.target_indicator = false;
    settings.violence_district.combat.auto_parry = true;
    assert!(runtime.demand(&settings).full_skeleton);
    settings.violence_district.combat.auto_parry = false;
    settings.violence_district.combat.attack_range_indicator = true;
    assert!(runtime.demand(&settings).full_skeleton);

}

#[test]
fn pallet_only_uses_shared_root_motion_without_requesting_every_body_part() {

    let runtime = Runtime::default();
    let mut settings = AppSettings::default();
    settings.violence_district.world.auto_pallet = true;
    let demand = runtime.demand(&settings);
    assert!(demand.dynamic_world);
    assert!(!demand.full_skeleton);
    settings.violence_district.visuals.esp = true;
    assert!(runtime.demand(&settings).full_skeleton);

}
