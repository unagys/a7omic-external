mod bladeball_adapter;
mod engine;
mod home;
mod player_cache;
mod resolve;
#[cfg(test)]
mod tests;
mod universal_adapter;
mod violence_district_adapter;

use crate::games::bladeball::recorder::{RecorderPlayerDto, RecorderSource, RecorderWorldDto};
pub(crate) use crate::games::bladeball::{auto_parry, ball, combat, ranked_tracker};
pub(crate) use crate::games::universal::engine as universal;
pub(crate) use crate::services::{fastflags, player_mods};

use crate::auth_services::AuthService;
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspaceSnapshot};
use crate::games::runtime::GameFrameHost;
use crate::games::violence_district::RuntimeEngine as ViolenceDistrictEngine;
use crate::offsets;
use crate::platform::process_session::{ProcessSession, ResolvedAddresses};
use crate::process::{ProcessError, ProcessIo, TargetProcess, WindowBounds, read_value};
use crate::sdk::{Instance, read_string};
use crate::services::hub::ServiceHub;
use crate::services::players::PlayerSnapshot;
use crate::settings::{AppSettings, FastFlagSettings};
#[cfg(test)]
use crate::settings::{AutoParrySettings, BallStatsSettings};
use crate::shared::frame::RenderFrame;
use crate::shared::math::Vec3;
use auto_parry::BallTelemetryDto;
#[cfg(test)]
use auto_parry::FeatureActivity;
use ball::BallConnection;
use combat::{CombatActivity, CombatEngine, CombatGuards, CombatUpdate};
use fastflags::{FastFlagEngine, FastFlagStateDto};
use player_mods::{MovementKeys, PlayerModsEngine, PlayerModsStateDto};
use ranked_tracker::{RankedSnapshot, RankedTrackerEngine, RankedTrackerStateDto};
use universal::UniversalEngine;

pub(crate) type PlayerData = PlayerSnapshot;

pub(crate) use engine::EngineSession;
pub(crate) use home::{HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot};
pub(crate) use resolve::string_error;
use resolve::{normalize_ping_ms, read_metric, read_ranked_elo, resolve_addresses};

impl GameFrameHost for EngineSession {
    fn build_bladeball_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.build_frame(settings, bounds)
    }

    fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.build_universal_frame(
            &settings.universal,
            bounds,
            settings.application.security.streamer_mode
                || settings.application.security.hide_player_identity,
        )
    }

    fn build_violence_district_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.build_violence_district_frame(
            &settings.violence_district,
            bounds,
            settings.application.security.streamer_mode
                || settings.application.security.hide_player_identity,
        )
    }
}

impl RecorderSource for EngineSession {
    fn scan_workspace(&self) -> Result<WorkspaceSnapshot, String> {
        EngineSession::scan_workspace(self)
    }

    fn target_pid(&self) -> u32 {
        self.process.pid
    }

    fn target_path(&self) -> String {
        self.process.executable_path.clone()
    }

    fn target_version(&self) -> String {
        self.process.version.clone()
    }
}
