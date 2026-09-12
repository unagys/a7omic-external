use super::*;

impl RuntimeControl {
    pub fn start_game_observer(
        &self,
        request: GameObserverStartDto,
    ) -> Result<GameObserverStatusDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::StartObserver(request, reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "game observer start timed out".to_string())?
    }

    pub fn stop_game_observer(&self) -> Result<GameObserverStatusDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::StopObserver(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "game observer stop timed out".to_string())?
    }

    pub fn get_game_observer_status(&self) -> Result<GameObserverStatusDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::ObserverStatus(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "game observer status timed out".to_string())?
    }

    pub fn scan_workspace(&self) -> Result<WorkspaceScanDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::ScanWorkspace(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(15))
            .map_err(|_| "workspace scan timed out".to_string())?
    }

    pub(crate) fn external_luavm_target(
        &self,
        target_generation: String,
    ) -> Result<ExternalLuaVmTarget, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::ExternalLuaVmTarget(
                target_generation,
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "external LuaVM target acquisition timed out".to_string())?
    }

    pub fn rescan_game(&self) -> Result<(), String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Rescan(
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "game rescan timed out".to_string())?
    }

    pub fn select_game_profile(&self, profile: Option<GameProfile>) -> Result<AppStateDto, String> {
        self.auth.require_active()?;
        if let Some(profile) = profile {
            crate::games::require_available(profile)?;
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::SelectProfile(
                profile,
                Instant::now() + Duration::from_secs(5),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "game profile switch timed out".to_string())?
    }

    pub fn eject_game(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Eject(
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "game eject timed out".to_string())?
    }

    pub fn get_universal_state(&self) -> Result<UniversalStateDto, String> {
        self.auth.require_active()?;
        Ok(self.universal_state.read().clone())
    }

    pub fn panic_stop(&self) -> Result<AppStateDto, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::PanicStop(reply_tx))
            .map_err(|_| {
                "runtime worker is unavailable; inspect the cleanup receipt".to_string()
            })?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "panic stop is pending; inspect the cleanup receipt".to_string())?
    }

    pub fn get_runtime_performance(&self) -> Result<RuntimePerfDto, String> {
        self.auth.require_active()?;
        Ok(self.runtime_perf.read().clone())
    }

    pub(crate) fn refresh_hz(&self) -> Option<f32> {
        let hz = self.runtime_perf.read().refresh_hz;
        (hz.is_finite() && hz > 0.0).then_some(hz)
    }

    pub(crate) fn macro_action(
        &self,
        action: MacroAction,
        generation: String,
    ) -> Result<MacroStateDto, String> {
        if matches!(action, MacroAction::Record | MacroAction::Play) {
            self.auth.require_active()?;
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Macro(
                action,
                generation,
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "macro action timed out".to_string())?
    }

    pub fn get_runtime_trace(&self) -> Result<Vec<RuntimeTraceEventDto>, String> {
        self.auth.require_active()?;
        Ok(self.runtime_metrics.trace_snapshot())
    }

    pub(crate) fn camera_teleport(
        &self,
        ticket: Option<String>,
        generation: String,
    ) -> Result<CameraTeleportDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::CameraTeleport(
                ticket,
                generation,
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "teleport request timed out".to_string())?
    }

    pub(crate) fn waypoint_position(
        &self,
        generation: String,
    ) -> Result<WaypointPositionDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::WaypointPosition(
                generation,
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "waypoint position timed out".to_string())?
    }

    pub(crate) fn waypoint_teleport(
        &self,
        waypoint_id: String,
        place_id: u64,
        position: crate::shared::shared_math::Vec3,
        ticket: Option<String>,
        generation: String,
    ) -> Result<WaypointTeleportDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::WaypointTeleport(
                waypoint_id,
                place_id,
                position,
                ticket,
                generation,
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "waypoint teleport timed out".to_string())?
    }

    pub(crate) fn home_snapshot(&self) -> Result<HomeSnapshot, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::HomeSnapshot(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "home state timed out".to_string())?
    }

    pub(crate) fn set_home_player_action(
        &self,
        action: HomePlayerAction,
        player: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {
        self.auth.require_active()?;
        let generation = player.target_generation.clone();
        if !self
            .state
            .read(|current| current.target_generation.as_ref() == Some(&generation))
        {
            return Err("target session changed; refresh the player list".to_string());
        }
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::HomePlayerAction(
                action,
                player,
                enabled,
                generation,
                Instant::now() + Duration::from_secs(2),
                reply_tx,
            ))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "player action timed out".to_string())?
    }

    pub(crate) fn explorer_state(
        &self,
        request: ExplorerRequestDto,
    ) -> Result<ExplorerStateDto, String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::ExplorerState(request, reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "explorer refresh timed out".to_string())?
    }

    pub fn get_workspace_nodes(
        &self,
        generation: u64,
        parent_id: Option<&str>,
        query: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<WorkspacePageDto, String> {
        self.auth.require_active()?;
        let workspace = self.workspace.read();
        let snapshot = workspace
            .as_ref()
            .ok_or_else(|| "workspace has not been scanned".to_string())?;
        if snapshot.summary.generation != generation {
            return Err("workspace scan is stale; refresh it".to_string());
        }
        snapshot.page(parent_id, query, offset, limit)
    }

    pub fn export_workspace_dump(&self, generation: u64) -> Result<String, String> {
        self.auth.require_active()?;
        let workspace = self.workspace.read();
        let snapshot = workspace
            .as_ref()
            .ok_or_else(|| "workspace has not been scanned".to_string())?;
        if snapshot.summary.generation != generation {
            return Err("workspace scan is stale; refresh it".to_string());
        }
        snapshot.export()
    }
}
