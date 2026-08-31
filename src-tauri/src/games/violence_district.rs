#[path = "violence_district/alerts.rs"]
mod alerts;
#[path = "violence_district/player_camera.rs"]
mod player_camera;
#[path = "violence_district/player_esp.rs"]
mod player_esp;
#[allow(dead_code)]
#[path = "violence_district/player_role.rs"]
pub(crate) mod player_role;
#[allow(dead_code)]
#[path = "violence_district/player_state.rs"]
pub(crate) mod player_state;
#[allow(dead_code)]
#[path = "violence_district/status_reader.rs"]
pub(crate) mod status_reader;
#[allow(dead_code)]
#[path = "violence_district/visual_plan.rs"]
pub(crate) mod visual_plan;
#[allow(dead_code)]
#[path = "violence_district/visuals.rs"]
pub(crate) mod visuals;
#[allow(dead_code)]
#[path = "violence_district/world_observer.rs"]
mod world_observer;
#[path = "violence_district/world_overlay.rs"]
mod world_overlay;

use std::time::{Duration, Instant};

use crate::games::game_runtime::{
    GameCapabilities, GameDemand, GameFrameHost, GameModifierHost, GameNotificationKind,
    GameNotificationRequest, GameRuntime, PlayerEnrichment,
};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::{TargetProcess, WindowBounds};
use crate::sdk::Instance;
use crate::services::players::{PlayerLifeState, PlayerSnapshot, read_character_health};
use crate::services::world::{WorldEntityObservation, WorldSnapshot};
use crate::settings::{
    AppSettings, FastFlagSettings, PlayerJump, PlayerModsSettings, ViolenceDistrictJumpMode,
};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

use self::alerts::AlertState;
use self::player_camera::PlayerCamera;
use self::visual_plan::{ViolenceDistrictVisualSettings, settings_from_app};
use self::visuals::ViolenceDistrictVisuals;
use self::world_observer::WorldObserver;

const __VISUAL_REFRESH_INTERVAL: Duration = Duration::from_millis(500);

fn enrich_players(
    process: &TargetProcess,
    _addresses: &ResolvedAddresses,
    _settings: &AppSettings,
    players: &mut [PlayerSnapshot],
) -> Result<(), String> {
    for player in players {
        let health =
            read_character_health(process, Instance::new(process, player.character_address));
        match (health.current, health.maximum) {
            (Some(current), Some(maximum))
                if current.is_finite()
                    && maximum.is_finite()
                    && current >= 0.0
                    && maximum > 0.0
                    && current <= maximum =>
            {
                player.health = current;
                player.max_health = maximum;
            }
            _ => {
                player.health = f32::NAN;
                player.max_health = f32::NAN;
            }
        }
        player.life_state = if self::player_role::detect_player_role(player)
            == self::player_role::ViolenceDistrictRole::Survivor
        {
            match self::status_reader::read_survivor_state(
                process,
                player.character_address,
                health,
            ) {
                self::player_state::ViolenceDistrictPlayerState::Alive => PlayerLifeState::Alive,
                self::player_state::ViolenceDistrictPlayerState::Injured => {
                    PlayerLifeState::Injured
                }
                self::player_state::ViolenceDistrictPlayerState::Downed => PlayerLifeState::Downed,
                self::player_state::ViolenceDistrictPlayerState::Carried => {
                    PlayerLifeState::Carried
                }
                self::player_state::ViolenceDistrictPlayerState::Hooked => PlayerLifeState::Hooked,
                self::player_state::ViolenceDistrictPlayerState::Unknown => {
                    PlayerLifeState::Unknown
                }
            }
        } else {
            PlayerLifeState::Unknown
        };
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct Runtime {
    alerts: AlertState,
    player_camera: PlayerCamera,
    latest_world: Option<WorldSnapshot>,
    visuals: ViolenceDistrictVisuals,
    world_observer: Option<WorldObserver>,
    requested_visuals: Option<ViolenceDistrictVisualSettings>,
    last_visual_attempt: Option<Instant>,
}

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        GameProfile::ViolenceDistrict
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            dynamic_world: true,
            ..Default::default()
        }
    }

    fn demand(&self, settings: &AppSettings) -> GameDemand {
        let visuals = &settings.violence_district.visuals;
        GameDemand {
            dynamic_world: true,
            full_skeleton: visuals.esp
                && visuals.skeleton
                && (visuals.survivor_esp || visuals.killer_esp),
            ..Default::default()
        }
    }

    fn player_enrichment(&self, _settings: &AppSettings) -> Option<PlayerEnrichment> {
        Some(enrich_players)
    }

    fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {
        FastFlagSettings::default()
    }

    fn control(&mut self, settings: &AppSettings, _now: Instant) -> Result<(), String> {
        if !settings.violence_district.alerts.generator_completed {
            self.alerts.clear_generators();
        }
        if !settings.violence_district.alerts.survivor_downed {
            self.alerts.clear_survivors();
        }
        Ok(())
    }

    fn player_roster_committed(
        &mut self,
        settings: &AppSettings,
        snapshot: &crate::services::players::PlayerRosterSnapshot,
    ) -> Result<(), String> {
        self.alerts
            .update_players(settings.violence_district.alerts, snapshot);
        Ok(())
    }

    fn player_mods(&self, settings: &AppSettings) -> Option<PlayerModsSettings> {
        let player = settings.violence_district.player;
        let jump = match player.jump_mode {
            ViolenceDistrictJumpMode::Power
                if player.jump_power.is_finite()
                    && (0.0..=1_000.0).contains(&player.jump_power) =>
            {
                PlayerJump::Power(player.jump_power)
            }
            ViolenceDistrictJumpMode::Height
                if player.jump_height.is_finite()
                    && (0.0..=200.0).contains(&player.jump_height) =>
            {
                PlayerJump::Height(player.jump_height)
            }
            _ => PlayerJump::Disabled,
        };
        Some(PlayerModsSettings {
            walkspeed_enabled: player.walk_speed || player.no_slow || player.auto_sprint,
            walkspeed: if player.speed.is_finite() {
                player.speed.clamp(10.0, 150.0)
            } else {
                32.0
            },
            jump,
            clear_stun: player.no_stun && self.player_camera.stun_allowed(),
            fall_guard_enabled: player.no_fall_damage,
            camera_fov_enabled: true,
            camera_fov_degrees: if player.fov.is_finite() {
                player.fov.clamp(50.0, 120.0)
            } else {
                70.0
            },
            ..Default::default()
        })
    }

    fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        if let Some(token) = self.alerts.take_generator_completed() {
            return Some(GameNotificationRequest {
                title: "Generator completed",
                description: "A generator reached 100% repair progress",
                kind: GameNotificationKind::Success,
                source_key: token.key.into(),
                source_sequence: token.sequence,
                observed_at_ms: token.observed_at_ms,
            });
        }
        let token = self.alerts.take_survivor_downed()?;
        Some(GameNotificationRequest {
            title: "Survivor downed",
            description: "A survivor entered the downed state",
            kind: GameNotificationKind::Warning,
            source_key: token.key.into(),
            source_sequence: token.sequence,
            observed_at_ms: token.observed_at_ms,
        })
    }

    fn world_committed(
        &mut self,
        settings: &AppSettings,
        snapshot: &WorldSnapshot,
        now_ms: u64,
    ) -> Result<(), String> {
        self.alerts
            .update(settings.violence_district.alerts, snapshot, now_ms);
        self.latest_world = Some(snapshot.clone());
        Ok(())
    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        self.player_camera
            .update(host, settings.violence_district.player, now)?;

        let requested = settings_from_app(settings);
        let changed = self.requested_visuals != Some(requested);
        let refresh_due = self
            .last_visual_attempt
            .is_none_or(|last| now.saturating_duration_since(last) >= __VISUAL_REFRESH_INTERVAL);
        if !changed && !refresh_due {
            return Ok(());
        }

        self.requested_visuals = Some(requested);
        self.last_visual_attempt = Some(now);
        if requested == ViolenceDistrictVisualSettings::default() {
            self.visuals.restore(host.process())?;
            return Ok(());
        }

        self.visuals
            .update(host.process(), host.data_model(), requested)?;
        Ok(())
    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.alerts.clear();
        self.latest_world = None;
        let results = [
            self.player_camera.restore(host.process()),
            self.visuals.restore(host.process()),
        ];
        self.requested_visuals = None;
        self.last_visual_attempt = None;
        results
            .into_iter()
            .find_map(Result::err)
            .map_or(Ok(()), Err)
    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        let Some(source) = host.frame_source(GameProfile::ViolenceDistrict, bounds)? else {
            return Ok(RenderFrame {
                width: bounds.width,
                height: bounds.height,
                ..Default::default()
            });
        };
        if source.profile != GameProfile::ViolenceDistrict
            || source.roster_sequence == 0
            || source.roster.sequence != source.roster_sequence
            || source.bounds != bounds
        {
            return Ok(RenderFrame {
                width: bounds.width,
                height: bounds.height,
                ..Default::default()
            });
        }

        let now_ms = crate::shared::time::unix_ms();
        let mut frame = player_esp::build_frame(
            &source.roster,
            source.view_projection,
            source.bounds,
            &settings.violence_district.visuals,
            now_ms,
        );
        if let Some(world) = self.latest_world.as_ref() {
            frame.commands.extend(world_overlay::build_commands(
                world,
                source.view_projection,
                source.bounds,
                &settings.violence_district.visuals,
                now_ms,
            ));
        }
        Ok(frame)
    }

    fn observe_world(
        &mut self,
        host: &mut dyn GameModifierHost,
        now: Instant,
    ) -> Result<Option<Vec<WorldEntityObservation>>, String> {
        if self.world_observer.is_none() {
            self.world_observer = Some(WorldObserver::spawn(host.clone_reader()?)?);
        }
        match self
            .world_observer
            .as_mut()
            .and_then(|observer| observer.refresh(host, now))
        {
            Some(result) => result.map(Some),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
#[path = "violence_district/violence_district_tests.rs"]
mod violence_district_tests;
