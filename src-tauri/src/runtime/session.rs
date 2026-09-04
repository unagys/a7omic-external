#[path = "session/__freecam.rs"]
mod freecam;
mod home;
mod player_cache;
mod session_engine;
mod session_resolver;
#[cfg(test)]
#[path = "session/session_tests.rs"]
mod session_tests;
#[path = "session/__target_hud.rs"]
mod target_hud;
mod universal_adapter;

pub(crate) use crate::games::universal::engine as universal;
pub(crate) use crate::services::{fastflags, player_mods};

use crate::auth_services::AuthService;
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspaceSnapshot};
use crate::games::game_runtime::{
    GameFrameHost, GameFrameSource, GameFrameSourceHost, GameModifierHost,
};
use crate::offsets;
use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, bound_input,
};
use crate::platform::process_session::{ProcessSession, ResolvedAddresses};
use crate::process::{ProcessError, ProcessIo, TargetProcess, WindowBounds, read_value};
use crate::sdk::{Instance, read_string};
use crate::services::hub::ServiceHub;
use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::services::world::WorldSnapshot;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::shared::shared_math::Vec3;
use fastflags::{FastFlagEngine, FastFlagStateDto};
use player_mods::{MovementKeys, PlayerModsEngine, PlayerModsStateDto};
use universal::UniversalEngine;

pub(crate) type PlayerData = PlayerSnapshot;

pub(crate) use freecam::FreecamTeleportDto;
pub(crate) use home::{HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot};
pub(crate) use session_engine::EngineSession;
pub(crate) use session_resolver::string_error;
use session_resolver::{normalize_ping_ms, read_metric, resolve_addresses};

impl GameFrameSourceHost for EngineSession {
    fn frame_source(
        &self,
        profile: crate::state::GameProfile,
        bounds: WindowBounds,
    ) -> Result<Option<GameFrameSource>, String> {
        let roster = self.services.players.snapshot();
        if roster.status != PlayerRosterStatus::Ready {
            return Ok(None);
        }
        let roster_sequence = roster.sequence;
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
                        + offsets::visual_engine::VIEW_MATRIX,
                )
                .map_err(|error| error.to_string())?,
        };
        let mut source = GameFrameSource {
            profile,
            roster_sequence,
            roster,
            local_player: self.services.players.local_snapshot(),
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
        blade_ball_active: bool,
    ) -> Result<RenderFrame, String> {

        EngineSession::build_universal_frame_scoped(
            self,
            settings,
            bounds,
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

    fn press_key(&mut self, key: u16, release_ms: u16) -> Result<bool, String> {
        if !self.process_session.process.should_show_overlay()
            || super::gates::key_down(key)
        {
            return Ok(false);
        }
        let target_hwnd = self.process_session.process.hwnd.0 as usize;
        let request = bound_input(key, release_ms, target_hwnd)?;
        match (request, self.universal.input.send_input(request)?) {
            (InputRequest::TimedKey { key, .. }, InputDispatchReceipt::TimedKey(receipt))
                if receipt.key == key && receipt.target_hwnd == target_hwnd && receipt.release_ms == release_ms => Ok(receipt.down_sent),
            (InputRequest::TimedMouse { button, .. }, InputDispatchReceipt::TimedMouse(receipt))
                if receipt.button == button && receipt.target_hwnd == target_hwnd && receipt.release_ms == release_ms => Ok(receipt.down_sent),
            _ => Err("game input dispatcher returned the wrong receipt".to_string()),
        }
    }

    fn click_primary(&mut self, release_ms: u16) -> Result<bool, String> {

        let target = &self.process_session.process;
        if release_ms == 0
            || !target.should_show_overlay()
            || unsafe { super::GetForegroundWindow() } != target.hwnd
            || super::gates::key_down(0x01)
        {
            return Ok(false);
        }
        match self.universal.input.send_input(InputRequest::TimedClick { release_ms })? {
            InputDispatchReceipt::TimedClick(receipt) => Ok(receipt.down_sent),
            _ => Err("game input dispatcher returned the wrong receipt".to_string()),
        }

    }

    fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {

        let target = &self.process_session.process;
        if !target.should_show_overlay() || super::gates::key_down(key) { return Ok(None); }
        self.universal.input.begin_game_hold(key, target.hwnd.0 as usize)

    }

    fn renew_hold(&mut self, token: u64) -> Result<bool, String> {

        let target = &self.process_session.process;
        if !target.should_show_overlay() { return Ok(false); }
        self.universal.input.renew_game_hold(token, target.hwnd.0 as usize)

    }

    fn end_hold(&mut self, token: u64) -> Result<(), String> {

        self.universal.input.end_game_hold(token)

    }

    fn release_input(&mut self) -> Result<(), String> {

        self.universal.input.quiesce_owned()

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
