use crate::runtime::session::{
    HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot,
};

pub struct RuntimeControl {
    auth: AuthControl,
    state: SharedState,
    thread: Mutex<Option<JoinHandle<()>>>,
    telemetry_thread: Mutex<Option<JoinHandle<()>>>,
    requests: Sender<RuntimeRequest>,
    workspace: Arc<RwLock<Option<WorkspaceSnapshot>>>,
    universal_state: Arc<RwLock<UniversalStateDto>>,
    runtime_perf: Arc<RwLock<RuntimePerfDto>>,
    runtime_metrics: RuntimeMetrics,
}

pub(crate) enum RuntimeRequest {
    SelectProfile(Option<GameProfile>, Sender<Result<AppStateDto, String>>),
    Rescan(Sender<Result<(), String>>),
    Eject(Sender<Result<(), String>>),
    HomeSnapshot(Sender<Result<HomeSnapshot, String>>),
    HomePlayerAction(
        HomePlayerAction,
        HomePlayerSelector,
        bool,
        Sender<Result<HomePlayerActions, String>>,
    ),
    ExplorerState(ExplorerRequestDto, Sender<Result<ExplorerStateDto, String>>),
    ScanWorkspace(Sender<Result<WorkspaceScanDto, String>>),
    StartRecording(Sender<Result<RecorderStateDto, String>>),
    StopRecording(Sender<Result<RecorderStateDto, String>>),
    GetRecorderState(Sender<RecorderStateDto>),
    SetParryTrace(
        Box<Option<AutoParryTrace>>,
        Sender<(AutoParryTraceStatus, AutoParryTrace)>,
    ),
}

#[derive(Default)]
pub(crate) struct FeatureKeys {
    pub(crate) settings_revision: Option<u64>,
    pub(crate) settings: Option<Arc<AppSettings>>,
    pub(crate) universal_aimbot: bool,
    pub(crate) universal_aimbot_prediction: bool,
    pub(crate) universal_aimbot_shake: bool,
    pub(crate) universal_silent_aim: bool,
    pub(crate) universal_triggerbot: bool,
    pub(crate) universal_triggerbot_prediction: bool,
    pub(crate) universal_walkspeed: bool,
    pub(crate) universal_jump_power: bool,
    pub(crate) universal_camera_fov: bool,
    pub(crate) universal_noclip: bool,
    pub(crate) universal_fly: bool,
    pub(crate) universal_spinbot: bool,
    pub(crate) auto_parry: bool,
    pub(crate) triggerbot: bool,
    pub(crate) ability_triggerbot: bool,
    pub(crate) auto_spam: bool,
    pub(crate) manual_spam: bool,
    pub(crate) humanizer: bool,
    pub(crate) auto_curve: bool,
    pub(crate) auto_parry_singularity: bool,
    pub(crate) cooldown_protection: bool,
    pub(crate) randomized_curve_multiplier: bool,
    pub(crate) aerodynamic_slash_detection: bool,
    pub(crate) anti_phantom: bool,
    pub(crate) triggerbot_singularity: bool,
    pub(crate) ability_triggerbot_singularity: bool,
    pub(crate) auto_spam_singularity: bool,
    pub(crate) auto_spam_pulse: bool,
    pub(crate) ability_esp: bool,
    pub(crate) blade_walkspeed: bool,
    pub(crate) blade_jump_power: bool,
    pub(crate) blade_camera_fov: bool,
    pub(crate) blade_noclip: bool,
    pub(crate) blade_fly: bool,
    pub(crate) blade_spinbot: bool,
}

#[derive(Default)]
pub(crate) struct RecorderKey {
    pub(crate) down: bool,
}

#[derive(Default)]
pub(crate) struct MenuKey {
    pub(crate) down: bool,
    pub(crate) keybind: u16,
    pub(crate) panic_down: bool,
    pub(crate) panic_keybind: u16,
}

#[derive(Clone, Serialize)]
pub(crate) struct FeatureNoticeDto {
    pub(crate) label: String,
    pub(crate) enabled: bool,
}

pub(crate) struct RuntimeOptions {
    pub(crate) workspace: Arc<RwLock<Option<WorkspaceSnapshot>>>,
    pub(crate) universal_state: Arc<RwLock<UniversalStateDto>>,
    pub(crate) runtime_perf: Arc<RwLock<RuntimePerfDto>>,
    pub(crate) runtime_metrics: RuntimeMetrics,
    pub(crate) system_telemetry: Arc<RwLock<super::system_telemetry::SystemTelemetryDto>>,
    pub(crate) alert_engine: Arc<Mutex<super::alerts::PerformanceAlertEngine>>,
    pub(crate) manage_menu: bool,
}

impl RuntimeControl {
    pub fn start(
        app: AppHandle,
        state: SharedState,
        auth: AuthControl,
        auth_service: AuthService,
        overlay: Window,
        manage_menu: bool,
    ) -> Self {
        let worker_state = state.clone();
        let worker_auth = auth.clone();
        let (requests, request_rx) = mpsc::channel();
        let workspace = Arc::new(RwLock::new(None));
        let universal_state = Arc::new(RwLock::new(UniversalStateDto::default()));
        let runtime_perf = Arc::new(RwLock::new(RuntimePerfDto::default()));
        let runtime_metrics = RuntimeMetrics::new();
        let system_telemetry = Arc::new(RwLock::new(
            super::system_telemetry::SystemTelemetryDto::default(),
        ));
        let telemetry_thread =
            super::system_telemetry::start(worker_state.clone(), system_telemetry.clone());
        let alert_engine = Arc::new(Mutex::new(super::alerts::PerformanceAlertEngine::default()));
        let worker_workspace = workspace.clone();
        let worker_universal_state = universal_state.clone();
        let worker_runtime_perf = runtime_perf.clone();
        let worker_runtime_metrics = runtime_metrics.clone();
        let panic_app = app.clone();
        let panic_state = worker_state.clone();
        let panic_universal_state = worker_universal_state.clone();
        let thread = thread::Builder::new()
            .name("fatomic-runtime".to_string())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(
                        app,
                        worker_state,
                        worker_auth,
                        auth_service,
                        overlay,
                        request_rx,
                        RuntimeOptions {
                            workspace: worker_workspace,
                            universal_state: worker_universal_state,
                            runtime_perf: worker_runtime_perf,
                            runtime_metrics: worker_runtime_metrics,
                            system_telemetry,
                            alert_engine,
                            manage_menu,
                        },
                    )
                }));
                if let Err(payload) = result {
                    report_worker_panic(
                        &panic_app,
                        &panic_state,
                        &panic_universal_state,
                        payload.as_ref(),
                    );
                }
            })
            .expect("failed to start runtime worker");
        Self {
            auth,
            state,
            thread: Mutex::new(Some(thread)),
            telemetry_thread: Mutex::new(Some(telemetry_thread)),
            requests,
            workspace,
            universal_state,
            runtime_perf,
            runtime_metrics,
        }
    }

    pub fn stop(&self) {
        self.state.cancel();
        if let Some(thread) = self.thread.lock().take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.telemetry_thread.lock().take() {
            let _ = thread.join();
        }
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

    pub fn rescan_game(&self) -> Result<(), String> {
        self.auth.require_active()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::Rescan(reply_tx))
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
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "game eject timed out".to_string())?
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

    pub(crate) async fn set_auto_parry_trace(
        &self,
        enabled: bool,
    ) -> Result<AutoParryTraceStatus, String> {
        self.auth.require_active()?;
        let requests = self.requests.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let next = enabled.then(AutoParryTrace::open_default).transpose()?;
            let (sender, receiver) = mpsc::channel();
            requests
                .send(RuntimeRequest::SetParryTrace(Box::new(next), sender))
                .map_err(|_| "runtime worker is unavailable".to_string())?;
            let (mut status, mut old) = receiver
                .recv()
                .map_err(|_| "diagnostics control disconnected".to_string())?;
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
        let (reply_tx, reply_rx) = mpsc::channel();
        self.requests
            .send(RuntimeRequest::HomePlayerAction(
                action, player, enabled, reply_tx,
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

impl Drop for RuntimeControl {
    fn drop(&mut self) {
        self.stop();
    }
}
use super::*;
