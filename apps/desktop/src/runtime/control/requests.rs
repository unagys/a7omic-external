use super::*;

impl RuntimeControl {
    pub(crate) async fn avatar_target(
        &self,
        generation: String,
    ) -> Result<crate::games::universal::avatar::AvatarTarget, String> {

        self.auth.require_active()?;
        let requests = self.requests.clone();
        tauri::async_runtime::spawn_blocking(move || {

            let (sender, receiver) = mpsc::channel();
            requests
                .send(RuntimeRequest::AvatarTarget(generation, sender))
                .map_err(|_| "Runtime worker is unavailable")?;
            receiver.recv_timeout(Duration::from_secs(3)).map_err(|_| "Avatar target acquisition timed out")?

        })
        .await
        .map_err(|error| format!("Avatar target worker failed: {error}"))?

    }

    pub(crate) async fn external_luavm_target(
        &self,
        generation: String,
    ) -> Result<crate::services::external_luavm::ExternalLuaVmTarget, String> {

        self.auth.require_active()?;
        let requests = self.requests.clone();
        tauri::async_runtime::spawn_blocking(move || {

            let (sender, receiver) = mpsc::channel();
            requests
                .send(RuntimeRequest::ExternalLuaVmTarget(generation, sender))
                .map_err(|_| "runtime worker is unavailable".to_string())?;
            receiver
                .recv_timeout(Duration::from_secs(3))
                .map_err(|_| "external LuaVM target acquisition timed out".to_string())?

        })
        .await
        .map_err(|error| format!("external LuaVM target worker failed: {error}"))?

    }

    #[cfg(debug_assertions)]
    pub(crate) fn sof_diagnostics(&self) -> Result<serde_json::Value, String> {

        self.auth.require_active()?;
        let (sender, receiver) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::SofDiagnostics(sender))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        receiver.recv_timeout(Duration::from_secs(2)).map_err(|_| "SOF diagnostics timed out".to_string())?

    }

    #[cfg(debug_assertions)]
    pub(crate) fn pause_combat_input(&self, pid: u32, generation: String, duration_ms: u64) -> Result<u64, String> {

        self.auth.require_active()?;
        if !(1..=2_000).contains(&duration_ms) {
            return Err("input pause must be between 1 and 2000 ms".to_string());
        }
        let (sender, receiver) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::PauseCombatInput(pid, generation, duration_ms, sender))
            .map_err(|_| "runtime worker is unavailable".to_string())?;
        receiver.recv_timeout(Duration::from_secs(2)).map_err(|_| "input pause timed out".to_string())?

    }

    pub fn scan_workspace(&self) -> Result<WorkspaceScanDto, String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::ScanWorkspace(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx.recv_timeout(Duration::from_secs(15)).map_err(|_| "workspace scan timed out".to_string())?

    }

    pub fn rescan_game(&self) -> Result<(), String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Rescan(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "game rescan timed out".to_string())?

    }

    pub fn select_game_profile(&self, profile: Option<GameProfile>) -> Result<AppStateDto, String> {

        self.auth.require_active()?;

        if let Some(profile) = profile {
            crate::games::require_available(profile)?;
        }

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::SelectProfile(profile, reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "game profile switch timed out".to_string())?

    }

    pub fn eject_game(&self) -> Result<(), String> {

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Eject(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "game eject timed out".to_string())?

    }

    pub fn get_universal_state(&self) -> Result<UniversalStateDto, String> {

        self.auth.require_active()?;

        Ok(self.universal_state.read().clone())

    }

    pub fn get_runtime_performance(&self) -> Result<RuntimePerfDto, String> {

        self.auth.require_active()?;

        Ok(self.runtime_perf.read().clone())

    }

    pub fn get_runtime_trace(&self) -> Result<Vec<RuntimeTraceEventDto>, String> {

        self.auth.require_active()?;

        Ok(self.runtime_metrics.trace_snapshot())

    }

    pub(crate) async fn set_auto_parry_trace(&self, enabled: bool) -> Result<AutoParryTraceStatus, String> {

        self.auth.require_active()?;

        let requests = self.requests.clone();
        tauri::async_runtime::spawn_blocking(move || {

            let next = enabled.then(AutoParryTrace::open_default).transpose()?;
            let (sender, receiver) = mpsc::channel();

            requests
                .send(RuntimeRequest::SetParryTrace(Box::new(next), sender))
                .map_err(|_| "runtime worker is unavailable".to_string())?;

            let (mut status, mut old) = receiver.recv().map_err(|_| "diagnostics control disconnected".to_string())?;
            old.close();

            if !enabled {

                let final_status = old.status();
                status.written = final_status.written;
                status.dropped = final_status.dropped;
                status.error = final_status.error;

            }
            Ok(status)

        })
        .await
        .map_err(|error| error.to_string())?

    }

    pub(crate) fn home_snapshot(&self) -> Result<HomeSnapshot, String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::HomeSnapshot(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "home state timed out".to_string())?

    }

    pub(crate) fn set_home_player_action(
        &self,
        action: HomePlayerAction,
        player: HomePlayerSelector,
        enabled: bool,
    ) -> Result<HomePlayerActions, String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::HomePlayerAction(action, player, enabled, reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "player action timed out".to_string())?

    }

    pub(crate) fn explorer_state(&self, request: ExplorerRequestDto) -> Result<ExplorerStateDto, String> {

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
        let snapshot = workspace.as_ref().ok_or_else(|| "workspace has not been scanned".to_string())?;

        if snapshot.summary.generation != generation {
            return Err("workspace scan is stale; refresh it".to_string());
        }

        snapshot.page(parent_id, query, offset, limit)

    }

    pub fn export_workspace_dump(&self, generation: u64) -> Result<String, String> {

        self.auth.require_active()?;

        let workspace = self.workspace.read();
        let snapshot = workspace.as_ref().ok_or_else(|| "workspace has not been scanned".to_string())?;

        if snapshot.summary.generation != generation {
            return Err("workspace scan is stale; refresh it".to_string());
        }

        snapshot.export()

    }

    pub fn start_gameplay_recording(&self) -> Result<RecorderStateDto, String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::StartRecording(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "gameplay recorder start timed out".to_string())?

    }

    pub fn stop_gameplay_recording(&self) -> Result<RecorderStateDto, String> {

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::StopRecording(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "gameplay recorder stop timed out".to_string())?

    }

    pub fn get_gameplay_recorder_state(&self) -> Result<RecorderStateDto, String> {

        self.auth.require_active()?;

        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::GetRecorderState(reply_tx))
            .map_err(|_| "runtime worker is unavailable".to_string())?;

        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "gameplay recorder state timed out".to_string())

    }
}
