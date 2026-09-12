#[path = "session/__freecam.rs"]
mod freecam;
mod home;
#[path = "session/__input_capture.rs"]
mod input_capture;
mod player_cache;
mod session_engine;
mod session_resolver;
#[cfg(test)]
#[path = "session/session_tests.rs"]
mod session_tests;
#[path = "session/__target_hud.rs"]
mod target_hud;
mod universal_adapter;
#[path = "session/__waypoints.rs"]
mod waypoints;

pub(crate) use crate::games::universal::engine as universal;
pub(crate) use crate::services::{fastflags, player_mods};

use crate::auth_services::AuthService;
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspaceSnapshot};
use crate::games::game_runtime::{
    GameFrameHost, GameFrameSource, GameFrameSourceHost, GameModifierHost,
};
use crate::offsets;
use crate::platform::platform_input::{InputDispatchReceipt, InputRequest, InputSink, bound_input};
use crate::platform::process_session::{ProcessSession, ResolvedAddresses};
use crate::process::{ProcessError, ProcessIo, TargetProcess, WindowBounds, read_value};
use crate::sdk::{Instance, read_string};
use crate::services::hub::ServiceHub;
use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::services::world::WorldSnapshot;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::shared::shared_math::{Mat3, Vec3};
use fastflags::{FastFlagEngine, FastFlagStateDto};
use player_mods::{MovementKeys, PlayerModsEngine, PlayerModsStateDto};
use universal::UniversalEngine;

pub(crate) type PlayerData = PlayerSnapshot;

pub(crate) use freecam::CameraTeleportDto;
pub(crate) use home::{HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot};
pub(crate) use session_engine::EngineSession;
pub(crate) use session_resolver::string_error;
use session_resolver::{normalize_ping_ms, read_metric, resolve_addresses};
pub(crate) use waypoints::{WaypointPositionDto, WaypointTeleportDto};

impl GameFrameSourceHost for EngineSession {
    fn frame_source(
        &self,
        profile: crate::state::GameProfile,
        bounds: WindowBounds,
    ) -> Result<Option<GameFrameSource>, String> {
        let roster = self.services.players.snapshot();
        if !matches!(
            roster.status,
            PlayerRosterStatus::Ready | PlayerRosterStatus::Empty
        ) {
            return Ok(None);
        }
        let roster_sequence = roster.sequence;
        let place_id = self.game_identity().1;
        let camera_forward = self
            .process
            .read::<usize>(
                self.process_session.addresses.workspace + offsets::workspace::__current_camera,
            )
            .ok()
            .filter(|address| *address != 0)
            .and_then(|camera| {
                self.process
                    .read::<Mat3>(camera + offsets::camera::__rotation)
                    .ok()
            })
            .and_then(|rotation| {
                let [x, z] = [-rotation.data[2], -rotation.data[8]];
                let length = x.hypot(z);
                (length.is_finite() && length > 0.001).then_some([x / length, z / length])
            });
        let view_projection = match self
            .universal
            .last_viewport
            .filter(|viewport| viewport.bounds == bounds)
        {
            Some(viewport) => viewport.matrix,
            None => self
                .process_session
                .process
                .read(
                    self.process_session.addresses.render_engine
                        + offsets::visual_engine::__view_matrix,
                )
                .map_err(|error| error.to_string())?,
        };
        let mut source = GameFrameSource {
            profile,
            roster_sequence,
            roster,
            local_player: self.services.players.local_snapshot(),
            place_id,
            camera_forward,
            view_projection,
            bounds,
        };
        if let Some((_, players)) = self
            .universal
            .render_players
            .as_ref()
            .filter(|(sequence, _)| *sequence == source.roster_sequence)
        {
            source.roster.players = players.clone();
        }
        Ok(Some(source))
    }
}

impl GameFrameHost for EngineSession {
    fn draw_district_aim(
        &self,
        frame: &mut RenderFrame,
        source: &GameFrameSource,
        settings: crate::settings::ViolenceDistrictAimSettings,
    ) -> Option<crate::games::violence_district::__aim::Highlight> {
        self.universal.district_aim.render(
            frame,
            source,
            settings,
            std::time::Instant::now(),
            crate::shared::time::unix_ms(),
        )
    }

    fn draw_silent_overlay(
        &self,
        frame: &mut RenderFrame,
        settings: &crate::settings::UniversalSilentSettings,
    ) -> Option<crate::services::players::PlayerKey> {
        crate::games::universal::engine::draw_silent_fov(&self.universal, frame, settings)
    }

    fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.build_universal_frame(settings, bounds)
    }

    fn build_universal_frame_scoped(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
        profile: crate::state::GameProfile,
        blade_ball_active: bool,
    ) -> Result<RenderFrame, String> {
        EngineSession::build_universal_frame_scoped(
            self,
            settings,
            bounds,
            profile,
            blade_ball_active,
        )
    }
}

impl GameModifierHost for EngineSession {
    fn process(&self) -> &dyn crate::process::ProcessMemory {
        &self.process_session.process
    }

    fn restore_memory(
        &self,
        restore: &mut dyn FnMut(&dyn crate::process::ProcessMemory) -> Result<(), String>,
    ) -> Result<(), String> {
        restore(&self.process_session.process.cleanup())
    }

    fn data_model(&self) -> usize {
        self.process_session.addresses.data_model
    }

    fn lighting(&self) -> usize {
        self.process_session.addresses.lighting
    }

    fn world_entities(&self) -> WorldSnapshot {
        self.services.world.snapshot()
    }

    fn workspace(&self) -> usize {
        self.process_session.addresses.workspace
    }

    fn clone_reader(&self) -> Result<crate::process::TargetProcess, String> {
        self.process_session
            .process
            .try_clone_reader()
            .map_err(|error| error.to_string())
    }

    fn prepare_process(&self, writable: bool) -> Result<crate::process::ProcessStart, String> {
        self.process_session
            .process
            .prepare_clone(writable)
            .map_err(|error| error.to_string())
    }

    fn local_player(&self) -> Option<PlayerSnapshot> {
        self.services.players.local()
    }

    fn player_roster(&self) -> crate::services::players::PlayerRosterSnapshot {
        self.services.players.snapshot()
    }

    fn local_snapshot(&self) -> Option<std::sync::Arc<PlayerSnapshot>> {
        self.services.players.local_snapshot()
    }

    fn ping_ms(&self) -> Option<f32> {
        self.ping_ms
    }

    fn key_pressed(&self, key: u16) -> bool {
        key != 0 && super::gates::key_down(key)
    }

    fn move_mouse(&mut self, x: i32, y: i32) -> Result<bool, String> {
        let target = &self.process_session.process;
        if x == 0 && y == 0 {
            return Ok(false);
        }
        if !target.should_show_overlay() || unsafe { super::GetForegroundWindow() } != target.hwnd {
            return Ok(false);
        }
        match self
            .universal
            .input
            .send_input(InputRequest::MoveMouse { x, y })?
        {
            InputDispatchReceipt::MouseMoved => Ok(true),
            _ => Err("game input dispatcher returned the wrong receipt".to_string()),
        }
    }

    fn press_key(&mut self, key: u16, release_ms: u16) -> Result<bool, String> {
        self.universal.input.release_game_movement()?;
        if !self.process_session.process.should_show_overlay() || super::gates::key_down(key) {
            return Ok(false);
        }
        let target_hwnd = self.process_session.process.hwnd.0 as usize;
        let request = bound_input(
            key,
            release_ms,
            target_hwnd,
            crate::platform::platform_input::PrimaryInputOwner::GameRuntime,
        )?;
        match (request, self.universal.input.send_input(request)?) {
            (InputRequest::TimedKey { key, .. }, InputDispatchReceipt::TimedKey(receipt))
                if receipt.key == key
                    && receipt.target_hwnd == target_hwnd
                    && receipt.release_ms == release_ms =>
            {
                Ok(receipt.down_sent)
            }
            (
                InputRequest::TimedMouse { button, .. },
                InputDispatchReceipt::TimedMouse(receipt),
            ) if receipt.button == button
                && receipt.target_hwnd == target_hwnd
                && receipt.release_ms == release_ms =>
            {
                Ok(receipt.down_sent)
            }
            _ => Err("game input dispatcher returned the wrong receipt".to_string()),
        }
    }

    fn click_primary(&mut self, release_ms: u16) -> Result<bool, String> {
        self.universal.input.release_game_movement()?;
        let target = &self.process_session.process;
        if release_ms == 0
            || !target.should_show_overlay()
            || unsafe { super::GetForegroundWindow() } != target.hwnd
            || super::gates::key_down(0x01)
        {
            return Ok(false);
        }
        match self.universal.input.send_input(InputRequest::TimedClick {
            owner: crate::platform::platform_input::PrimaryInputOwner::GameRuntime,
            release_ms,
        })? {
            InputDispatchReceipt::TimedClick(receipt) => Ok(receipt.down_sent),
            _ => Err("game input dispatcher returned the wrong receipt".to_string()),
        }
    }

    fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
        let target = &self.process_session.process;
        if !target.should_show_overlay() || super::gates::key_down(key) {
            return Ok(None);
        }
        self.universal
            .input
            .begin_game_hold(key, target.hwnd.0 as usize)
    }

    fn renew_hold(&mut self, token: u64) -> Result<bool, String> {
        let target = &self.process_session.process;
        if !target.should_show_overlay() {
            return Ok(false);
        }
        self.universal
            .input
            .renew_game_hold(token, target.hwnd.0 as usize)
    }

    fn movement_pressed(&self) -> bool {
        [0x57, 0x41, 0x53, 0x44]
            .into_iter()
            .any(super::gates::key_down)
    }

    fn begin_movement_hold(&mut self, key: u16) -> Result<Option<u64>, String> {
        let target = &self.process_session.process;
        if !target.should_show_overlay() || super::gates::key_down(key) {
            return Ok(None);
        }
        self.universal
            .input
            .begin_game_movement_hold(key, target.hwnd.0 as usize)
    }

    fn end_hold(&mut self, token: u64) -> Result<(), String> {
        self.universal.input.end_game_hold(token)
    }

    fn release_input(&mut self) -> Result<(), String> {
        self.universal.input.quiesce_owned()
    }

    fn character_world_depth(
        &self,
        now: std::time::Instant,
    ) -> std::sync::Arc<[crate::shared::frame::DepthMesh]> {
        universal::character_world_depth(&self.universal, now)
    }

    fn world_geometry(
        &self,
        now: std::time::Instant,
    ) -> Option<crate::shared::frame::WorldGeometry> {
        universal::world_geometry(&self.universal, now)
    }

    fn refresh_world_depth(
        &mut self,
        ignored_parts: std::sync::Arc<[usize]>,
        now: std::time::Instant,
    ) -> Result<std::sync::Arc<[crate::shared::frame::DepthMesh]>, String> {
        let roster = self.services.players.snapshot();

        universal::refresh_world_depth(
            &mut self.universal,
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.local_root_address,
            roster.players,
            ignored_parts,
            now,
        )
    }
}
