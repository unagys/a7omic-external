use crate::settings::ViolenceDistrictSettings;
use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::game_runtime::{
    GameFrameHost, GameFrameSource, GameFrameSourceHost, GameModifierHost, GameRuntime,
};
use crate::process::{
    ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess, WindowBounds,
};
use crate::services::players::{
    PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::settings::AppSettings;
use crate::shared::frame::{DepthMesh, RenderFrame};
use crate::shared::shared_math::{Mat3, Mat4, Vec3};
use crate::state::GameProfile;

use super::Runtime;

#[path = "__lunge_tests.rs"]
mod lunge;

#[path = "__parry_runtime_tests.rs"]
mod parry_runtime;

#[path = "__runtime_tests.rs"]
mod runtime;

struct NoMemory;

impl ProcessIo for NoMemory {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
        panic!("attack decisions must use the shared snapshot, not synchronous discovery")
    }
}

impl ProcessWrite for NoMemory {
    fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
        panic!("normal attacks must not modify process memory")
    }
}

struct Host {
    source: GameFrameSource,
    clicks: Vec<u16>,
    last_click_at: Option<Instant>,
    depth_requests: usize,
    holds: Vec<(u64, u16)>,
    released: Vec<u64>,
    accepts_input: bool,
    reader_calls: Cell<usize>,
    fail_click: bool,
    fail_release: bool,
    fail_depth: bool,
    release_attempts: Vec<u64>,
    recovery_calls: usize,
    fail_recovery: bool,
    lose_hold_receipt: bool,
    process: NoMemory,
}

impl GameFrameSourceHost for Host {
    fn frame_source(
        &self,
        _profile: GameProfile,
        _bounds: WindowBounds,
    ) -> Result<Option<GameFrameSource>, String> {
        Ok(Some(self.source.clone()))
    }
}

impl GameFrameHost for Host {
    fn build_universal_frame(
        &mut self,
        _settings: &AppSettings,
        _bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        panic!("attack targeting must reuse the shared frame source")
    }
}

impl GameModifierHost for Host {
    fn process(&self) -> &dyn ProcessMemory {
        &self.process
    }
    fn data_model(&self) -> usize {
        0
    }
    fn workspace(&self) -> usize {
        0
    }
    fn clone_reader(&self) -> Result<TargetProcess, String> {
        self.reader_calls.set(self.reader_calls.get() + 1);
        Err("no process reader in this fixture".to_string())
    }
    fn local_player(&self) -> Option<PlayerSnapshot> {
        self.source.local_player.as_deref().cloned()
    }
    fn player_roster(&self) -> PlayerRosterSnapshot {
        self.source.roster.clone()
    }

    fn click_primary(&mut self, release_ms: u16) -> Result<bool, String> {
        if self.fail_click {
            return Err("click receipt failed".into());
        }
        if self.accepts_input {
            self.clicks.push(release_ms);
            self.last_click_at = Some(Instant::now());
        }
        Ok(self.accepts_input)
    }

    fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
        if !self.accepts_input {
            return Ok(None);
        }
        let token = self.holds.len() as u64 + 1;
        self.holds.push((token, key));
        if self.lose_hold_receipt {
            return Err("hold receipt lost".into());
        }
        Ok(Some(token))
    }

    fn renew_hold(&mut self, token: u64) -> Result<bool, String> {
        Ok(self.accepts_input
            && self.holds.iter().any(|(id, _)| *id == token)
            && !self.released.contains(&token))
    }

    fn end_hold(&mut self, token: u64) -> Result<(), String> {
        self.release_attempts.push(token);
        if self.fail_release {
            return Err("release failed".into());
        }
        if !self.released.contains(&token) {
            self.released.push(token);
        }
        Ok(())
    }

    fn release_input(&mut self) -> Result<(), String> {
        self.recovery_calls += 1;
        if self.fail_recovery || self.fail_release {
            return Err("release failed".into());
        }
        for (token, _) in &self.holds {
            if !self.released.contains(token) {
                self.released.push(*token);
            }
        }
        Ok(())
    }

    fn refresh_world_depth(
        &mut self,
        _ignored_parts: Arc<[usize]>,
        _now: Instant,
    ) -> Result<Arc<[DepthMesh]>, String> {
        self.depth_requests += 1;
        if self.fail_depth {
            return Err("depth reader failed".into());
        }
        Ok(Arc::from([]))
    }
}

fn player(id: usize, team: &str, z: f32, timestamp: u64) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address: id,
            generation: 1,
        },
        character_address: id + 0x1000,
        team_name: Some(team.to_string()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        position: Some(Vec3 { x: 0.0, y: 0.0, z }),
        part_rotations: [(
            "HumanoidRootPart".to_string(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        )]
        .into(),
        sequence: 1,
        state_updated_at_ms: timestamp,
        updated_at_ms: timestamp,
        ..Default::default()
    }
}

fn host() -> Host {
    let timestamp = crate::shared::time::unix_ms();
    Host {
        source: GameFrameSource {
            profile: GameProfile::ViolenceDistrict,
            roster_sequence: 1,
            local_player: Some(Arc::new(player(1, "Killer", 0.0, timestamp))),
            roster: PlayerRosterSnapshot {
                sequence: 1,
                updated_at_ms: timestamp,
                status: PlayerRosterStatus::Ready,
                players: Arc::from([player(2, "Survivors", -6.0, timestamp)]),
                ..Default::default()
            },
            view_projection: Mat4 {
                data: [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -0.2, 0.0, 0.0, -1.0,
                    0.0,
                ],
            },
            bounds: WindowBounds {
                x: 0,
                y: 0,
                width: 1000,
                height: 1000,
            },
        },
        clicks: Vec::new(),
        last_click_at: None,
        depth_requests: 0,
        holds: Vec::new(),
        released: Vec::new(),
        accepts_input: true,
        reader_calls: Cell::new(0),
        fail_click: false,
        fail_release: false,
        fail_depth: false,
        release_attempts: Vec::new(),
        recovery_calls: 0,
        fail_recovery: false,
        lose_hold_receipt: false,
        process: NoMemory,
    }
}

fn settings() -> AppSettings {
    let mut settings = AppSettings::default();
    settings.violence_district.combat.auto_attack = true;
    settings.violence_district.visuals.esp = false;
    settings.violence_district.bindings.lunge = crate::settings::ViolenceDistrictBinding {
        key: 0x01,
        mode: crate::settings::ViolenceDistrictInputMode::Timed,
        hold_ms: 500,
    };
    settings
}

fn tick(runtime: &mut Runtime, host: &mut Host, settings: &AppSettings, input_allowed: bool) {
    let bounds = host.source.bounds;
    runtime.render(host, settings, bounds).unwrap();
    runtime
        .update_modifiers(host, settings, input_allowed, Instant::now())
        .unwrap();
}

#[test]
fn killer_clicks_at_an_eligible_survivor_with_esp_off_without_repeating_each_frame() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let settings = settings();
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.clicks, [15]);
    for _ in 0..8 {
        tick(&mut runtime, &mut host, &settings, true);
    }
    assert_eq!(host.clicks, [15]);
}

#[test]
fn an_old_control_tick_cannot_make_an_expired_target_view_fresh() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let settings = settings();
    let bounds = host.source.bounds;
    runtime.render(&mut host, &settings, bounds).unwrap();
    let expired = Instant::now() - Duration::from_millis(60);
    runtime.target_view.as_mut().unwrap().1 = expired;
    runtime
        .update_attack(&mut host, settings.violence_district.combat, true, expired)
        .unwrap();
    assert!(host.clicks.is_empty());
    assert!(runtime.last_attack.is_none());
}

#[test]
fn world_depth_requests_do_not_wait_for_a_four_millisecond_tick() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    let now = Instant::now();
    runtime
        .update_modifiers(&mut host, &settings, false, now)
        .unwrap();
    assert_eq!(
        host.depth_requests, 0,
        "disabled world visuals do not need depth scanning"
    );
    settings.violence_district.visuals.generators = true;
    for count in 1..=3 {
        runtime
            .update_modifiers(&mut host, &settings, false, now)
            .unwrap();
        assert_eq!(host.depth_requests, count);
    }
}

#[test]
fn attack_interval_starts_at_submission_not_the_control_tick() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let settings = settings();
    let bounds = host.source.bounds;
    runtime.render(&mut host, &settings, bounds).unwrap();
    let control_tick = Instant::now() - Duration::from_millis(10);
    runtime
        .update_attack(
            &mut host,
            settings.violence_district.combat,
            true,
            control_tick,
        )
        .unwrap();
    let submitted_at = host.last_click_at.expect("fixture input must be submitted");
    assert!(
        runtime
            .last_attack
            .is_some_and(|timestamp| timestamp >= submitted_at)
    );
}

#[test]
fn lunge_works_without_an_interaction_reader_and_releases_when_disabled() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.lunge_assist = true;
    settings.violence_district.combat.auto_parry = false;
    settings.violence_district.combat.target_indicator = false;
    Arc::make_mut(&mut host.source.roster.players)[0]
        .position
        .as_mut()
        .unwrap()
        .z = -14.0;
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.holds, [(1, 0x01)]);
    assert!(host.clicks.is_empty());
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.holds, [(1, 0x01)]);
    assert!(host.released.is_empty());
    settings.violence_district.combat.lunge_assist = false;
    tick(&mut runtime, &mut host, &settings, true);
    assert_eq!(host.released, [1]);
}

#[test]
fn attack_rejects_wrong_roles_blocked_targets_stale_frames_and_missing_facing() {
    for case in 0..20 {
        let mut runtime = Runtime::default();
        let mut host = host();
        let mut settings = settings();
        match case {
            0 => settings.violence_district.combat.auto_attack = false,
            1 => {
                Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
                    Some("Survivors".to_string())
            }
            2 => {
                Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
                    Some("Spectator".to_string())
            }
            3 => {
                Arc::make_mut(&mut host.source.roster.players)[0].team_name =
                    Some("Killer".to_string())
            }
            4 => {
                Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                    PlayerLifeState::Downed
            }
            5 => {
                Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                    PlayerLifeState::Hooked
            }
            6 => {
                Arc::make_mut(&mut host.source.roster.players)[0].life_state =
                    PlayerLifeState::Carried
            }
            7 => Arc::make_mut(&mut host.source.roster.players)[0].forcefield = true,
            8 => Arc::make_mut(&mut host.source.roster.players)[0].visible = Some(false),
            9 => settings.violence_district.combat.attack_range = 5.0,
            10 => Arc::make_mut(host.source.local_player.as_mut().unwrap())
                .part_rotations
                .clear(),
            11 => Arc::make_mut(host.source.local_player.as_mut().unwrap()).health = 0.0,
            12 => {
                host.source.roster.updated_at_ms =
                    host.source.roster.updated_at_ms.saturating_sub(101)
            }
            13 => Arc::make_mut(host.source.local_player.as_mut().unwrap()).updated_at_ms = 0,
            15 => {
                Arc::make_mut(&mut host.source.roster.players)[0].health = f32::NAN;
            }
            16 => {
                Arc::make_mut(host.source.local_player.as_mut().unwrap()).state_updated_at_ms = 0;
            }
            17 => {
                let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
                local.state_updated_at_ms = local.updated_at_ms.saturating_sub(501);
            }
            18 => {
                Arc::make_mut(&mut host.source.roster.players)[0].state_updated_at_ms = 0;
            }
            19 => {
                let player = &mut Arc::make_mut(&mut host.source.roster.players)[0];
                player.state_updated_at_ms = player.updated_at_ms.saturating_sub(501);
            }
            _ => (),
        }
        tick(&mut runtime, &mut host, &settings, case != 14);
        assert!(
            host.clicks.is_empty(),
            "case {case} submitted an unexpected click"
        );
    }
}

#[test]
fn attack_attempts_an_unknown_survivor_without_relabeling_the_snapshot() {
    let mut runtime = Runtime::default();
    let mut host = host();
    Arc::make_mut(&mut host.source.roster.players)[0].life_state = PlayerLifeState::Unknown;
    tick(&mut runtime, &mut host, &settings(), true);
    assert_eq!(host.clicks.len(), 1);
    assert_eq!(
        host.source.roster.players[0].life_state,
        PlayerLifeState::Unknown
    );
}

#[test]
fn attack_ignores_protected_nearest_player_without_losing_the_next_eligible_survivor() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut protected = player(3, "Survivors", -3.0, host.source.roster.updated_at_ms);
    protected.forcefield = true;
    host.source.roster.players = Arc::from([protected, host.source.roster.players[0].clone()]);
    tick(&mut runtime, &mut host, &settings(), true);
    assert_eq!(host.clicks, [15]);
}

#[test]
fn attack_indicator_matches_the_survivor_that_can_be_attacked() {
    let mut runtime = Runtime::default();
    let mut host = host();
    let mut protected = player(3, "Survivors", -3.0, host.source.roster.updated_at_ms);
    protected.forcefield = true;
    protected.position.as_mut().unwrap().x = -0.6;
    let mut eligible = host.source.roster.players[0].clone();
    eligible.position.as_mut().unwrap().x = 1.8;
    host.source.roster.players = Arc::from([protected, eligible]);
    let mut settings = settings();
    settings.violence_district.combat.target_indicator = true;
    let bounds = host.source.bounds;
    let frame = runtime.render(&mut host, &settings, bounds).unwrap();
    let center = frame.commands.iter().find_map(|command| match command {
        crate::shared::frame::DrawCommand::Circle {
            center,
            color: [255, 255, 255, 255],
            ..
        } => Some(*center),
        _ => None,
    });
    assert_eq!(
        center,
        Some(crate::shared::shared_math::Vec2 { x: 650.0, y: 500.0 })
    );
}

#[test]
fn rejected_click_does_not_consume_the_attack_interval_and_restore_clears_pending_state() {
    let mut runtime = Runtime::default();
    let mut host = host();
    host.accepts_input = false;
    tick(&mut runtime, &mut host, &settings(), true);
    assert!(host.clicks.is_empty());
    host.accepts_input = true;
    tick(&mut runtime, &mut host, &settings(), true);
    assert_eq!(host.clicks, [15]);
    runtime.restore_modifiers(&mut host).unwrap();
    runtime
        .update_modifiers(&mut host, &settings(), true, Instant::now())
        .unwrap();
    assert_eq!(
        host.clicks,
        [15],
        "restoring must discard the old projected target"
    );
    tick(&mut runtime, &mut host, &settings(), true);
    assert_eq!(host.clicks, [15, 15]);
}

#[test]
fn killer_attack_defaults_are_opt_in_and_invalid_patches_do_not_apply_partially() {
    let mut settings: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
    assert!(!settings.combat.auto_attack);
    assert!(!settings.combat.attack_range_indicator);
    let before = settings.clone();
    for value in [0.0, 51.0, f32::NAN, f32::INFINITY] {
        assert!(
            settings
                .apply(crate::settings::ViolenceDistrictPatch {
                    combat: Some(crate::settings::ViolenceDistrictCombatPatch {
                        auto_attack: Some(true),
                        attack_range: Some(value),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);
    }
    for value in [0, 499, 5001] {
        assert!(
            settings
                .apply(crate::settings::ViolenceDistrictPatch {
                    combat: Some(crate::settings::ViolenceDistrictCombatPatch {
                        auto_attack: Some(true),
                        attack_interval_ms: Some(value),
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
fn killer_attack_controls_survive_native_settings_roundtrip() {
    let mut settings = ViolenceDistrictSettings::default();
    settings
        .apply(
            serde_json::from_value(serde_json::json!({
        "combat": { "auto_attack": true, "attack_range": 9.0, "attack_range_indicator": true, "attack_interval_ms": 2000 }
            }))
            .unwrap(),
        )
        .unwrap();
    let saved = serde_json::to_value(&settings).unwrap();
    assert_eq!(saved["combat"]["auto_attack"], true);
    assert_eq!(saved["combat"]["attack_range"], 9.0);
    assert_eq!(saved["combat"]["attack_range_indicator"], true);
    assert_eq!(saved["combat"]["attack_interval_ms"], 2000);
    let restored: ViolenceDistrictSettings = serde_json::from_value(saved).unwrap();
    assert_eq!(restored, settings);
}

#[test]
fn attack_range_is_a_ground_projected_outline_independent_of_esp() {
    let mut runtime = Runtime::default();
    let mut host = host();
    host.source.view_projection.data[15] = 10.0;
    let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
    local.parts.insert(
        "LeftFoot".to_string(),
        Vec3 {
            x: 0.0,
            y: -2.5,
            z: 0.0,
        },
    );
    local.part_sizes.insert(
        "LeftFoot".to_string(),
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    );
    let mut settings = settings();
    settings.violence_district.combat.auto_attack = false;
    settings.violence_district.combat.attack_range_indicator = true;
    settings.violence_district.combat.attack_range = 3.0;
    let bounds = host.source.bounds;
    let frame = runtime.render(&mut host, &settings, bounds).unwrap();
    assert_eq!(frame.commands.len(), 64);
    assert!(
        frame
            .commands
            .iter()
            .all(|command| matches!(command, crate::shared::frame::DrawCommand::Line { .. }))
    );
    let crate::shared::frame::DrawCommand::Line { start, .. } = &frame.commands[0] else {
        unreachable!()
    };
    assert_eq!(
        *start,
        crate::shared::shared_math::Vec2 { x: 650.0, y: 647.5 }
    );

    settings.violence_district.combat.attack_range = 6.0;
    let larger = runtime.render(&mut host, &settings, bounds).unwrap();
    let crate::shared::frame::DrawCommand::Line { start, .. } = &larger.commands[0] else {
        unreachable!()
    };
    assert_eq!(
        *start,
        crate::shared::shared_math::Vec2 { x: 800.0, y: 647.5 }
    );

    Arc::make_mut(host.source.local_player.as_mut().unwrap()).team_name =
        Some("Survivors".to_string());
    assert!(
        runtime
            .render(&mut host, &settings, bounds)
            .unwrap()
            .commands
            .is_empty()
    );
}

#[test]
fn attack_range_discards_missing_ground_and_invalid_snapshots() {
    for case in 0..11 {
        let mut runtime = Runtime::default();
        let mut host = host();
        host.source.view_projection.data[15] = 10.0;
        let local = Arc::make_mut(host.source.local_player.as_mut().unwrap());
        local.parts.insert(
            "LeftFoot".to_string(),
            Vec3 {
                x: 0.0,
                y: -2.5,
                z: 0.0,
            },
        );
        local.part_sizes.insert(
            "LeftFoot".to_string(),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        let mut settings = settings();
        settings.violence_district.combat.auto_attack = false;
        settings.violence_district.combat.attack_range_indicator = true;
        match case {
            0 => settings.violence_district.combat.attack_range_indicator = false,
            1 => local.parts.clear(),
            2 => local.part_sizes.clear(),
            3 => local.updated_at_ms = 0,
            4 => local.health = 0.0,
            5 => local.key.generation = 0,
            6 => host.source.roster.status = PlayerRosterStatus::Stale,
            7 => host.source.view_projection.data[0] = f32::NAN,
            8 => settings.violence_district.combat.attack_range = f32::NAN,
            9 => local.position.as_mut().unwrap().x = f32::INFINITY,
            _ => local.part_sizes.get_mut("LeftFoot").unwrap().y = f32::INFINITY,
        }
        let bounds = host.source.bounds;
        assert!(
            runtime
                .render(&mut host, &settings, bounds)
                .unwrap()
                .commands
                .is_empty(),
            "case {case}"
        );
        assert!(host.clicks.is_empty());
    }
}
