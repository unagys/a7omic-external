mod home;
mod player_cache;
mod session_engine;
mod session_resolver;
#[cfg(test)]
#[path = "session/session_tests.rs"]
mod session_tests;
mod universal_adapter;

pub(crate) use crate::games::universal::engine as universal;
pub(crate) use crate::services::{fastflags, player_mods};

use crate::auth_services::AuthService;
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspaceSnapshot};
use crate::games::game_runtime::{
    GameFrameHost, GameFrameSource, GameFrameSourceHost, GameModifierHost,
};
use crate::offsets;
use crate::platform::process_session::{ProcessSession, ResolvedAddresses};
use crate::process::{ProcessError, ProcessIo, TargetProcess, WindowBounds, read_value};
use crate::sdk::{Instance, read_string};
use crate::services::hub::ServiceHub;
use crate::services::players::{PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};
use crate::services::world::WorldSnapshot;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::shared::shared_math::{Mat4, Vec3};
use fastflags::{FastFlagEngine, FastFlagStateDto};
use player_mods::{MovementKeys, PlayerModsEngine, PlayerModsStateDto};
use universal::UniversalEngine;

pub(crate) type PlayerData = PlayerSnapshot;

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
        let view_projection: Mat4 = self
            .process_session
            .process
            .read(
                self.process_session.addresses.render_engine + offsets::visual_engine::VIEW_MATRIX,
            )
            .map_err(|error| error.to_string())?;
        Ok(Some(GameFrameSource {
            profile,
            roster_sequence,
            roster,
            view_projection,
            bounds,
        }))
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
}

impl GameModifierHost for EngineSession {
    fn process(&self) -> &dyn crate::process::ProcessMemory {
        &self.process_session.process
    }

    fn data_model(&self) -> usize {
        self.process_session.addresses.data_model
    }

    fn player_roster(&self) -> PlayerRosterSnapshot {
        self.services.players.snapshot()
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
}
