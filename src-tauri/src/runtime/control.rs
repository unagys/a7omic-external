use super::*;

use crate::games::universal::engine::{MacroAction, MacroStateDto};
use crate::runtime::session::{
    CameraTeleportDto, HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot,
    WaypointPositionDto, WaypointTeleportDto,
};

#[path = "control/__requests.rs"]
mod requests;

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
    SelectProfile(
        Option<GameProfile>,
        Instant,
        Sender<Result<AppStateDto, String>>,
    ),
    Rescan(Instant, Sender<Result<(), String>>),
    Eject(Instant, Sender<Result<(), String>>),
    PanicStop(Sender<Result<AppStateDto, String>>),
    CameraTeleport(
        Option<String>,
        String,
        Instant,
        Sender<Result<CameraTeleportDto, String>>,
    ),
    WaypointPosition(String, Instant, Sender<Result<WaypointPositionDto, String>>),
    WaypointTeleport(
        String,
        u64,
        crate::shared::shared_math::Vec3,
        Option<String>,
        String,
        Instant,
        Sender<Result<WaypointTeleportDto, String>>,
    ),
    Macro(
        MacroAction,
        String,
        Instant,
        Sender<Result<MacroStateDto, String>>,
    ),
    HomeSnapshot(Sender<Result<HomeSnapshot, String>>),
    HomePlayerAction(
        HomePlayerAction,
        HomePlayerSelector,
        bool,
        String,
        Instant,
        Sender<Result<HomePlayerActions, String>>,
    ),
    ExplorerState(ExplorerRequestDto, Sender<Result<ExplorerStateDto, String>>),
    ScanWorkspace(Sender<Result<WorkspaceScanDto, String>>),
    ExternalLuaVmTarget(String, Sender<Result<ExternalLuaVmTarget, String>>),
    StartObserver(
        GameObserverStartDto,
        Sender<Result<GameObserverStatusDto, String>>,
    ),
    StopObserver(Sender<Result<GameObserverStatusDto, String>>),
    ObserverStatus(Sender<Result<GameObserverStatusDto, String>>),
}

#[derive(Default)]
pub(crate) struct FeatureKeys {
    pub(crate) bladeball_triggers: [crate::games::bladeball::auto_parry::TriggerParryState; 2],
    pub(crate) settings_revision: Option<u64>,
    pub(crate) settings: Option<Arc<AppSettings>>,
    pub(crate) universal_aimbot: KeyState,
    pub(crate) universal_aimbot_prediction: KeyState,
    pub(crate) universal_aimbot_shake: KeyState,
    pub(crate) universal_silent_aim: KeyState,
    pub(crate) district_silent_aim: KeyState,
    pub(crate) district_mouse_free: KeyState,
    pub(crate) district_auto_parry: KeyState,
    pub(crate) district_combat: Option<(u64, crate::settings::UniversalSettings)>,
    pub(crate) universal_triggerbot: KeyState,
    pub(crate) universal_triggerbot_prediction: KeyState,
    pub(crate) universal_walkspeed: KeyState,
    pub(crate) universal_jump_power: KeyState,
    pub(crate) universal_infinite_jump: KeyState,
    pub(crate) universal_anti_fling: KeyState,
    pub(crate) universal_click_tp: KeyState,
    pub(crate) universal_backtrack: KeyState,
    pub(crate) universal_target_hovering: KeyState,
    pub(crate) universal_desync: KeyState,
    pub(crate) universal_timer: KeyState,
    pub(crate) universal_camera_fov: KeyState,
    pub(crate) universal_noclip: KeyState,
    pub(crate) universal_fly: KeyState,
    pub(crate) universal_float: KeyState,
    pub(crate) universal_spinbot: KeyState,
    pub(crate) universal_anti_afk: KeyState,
    pub(crate) universal_auto_clicker: KeyState,
    pub(crate) universal_freecam: KeyState,
}

#[derive(Default)]
pub(crate) struct KeyState {
    pub(crate) down: bool,
    pub(crate) keybind: u16,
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
            .name("a7omic-runtime".to_string())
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
}

impl Drop for RuntimeControl {
    fn drop(&mut self) {
        self.stop();
    }
}
