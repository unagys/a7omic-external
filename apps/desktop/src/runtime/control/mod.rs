use crate::runtime::session::{HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot};

mod requests;
mod types;
pub(crate) use types::*;

pub struct RuntimeControl {
    auth: AuthControl,
    state: SharedState,
    stop_lock: Mutex<()>,
    thread: Mutex<Option<JoinHandle<()>>>,
    cadence_thread: Mutex<Option<JoinHandle<()>>>,
    telemetry_thread: Mutex<Option<JoinHandle<()>>>,
    requests: Sender<RuntimeRequest>,
    workspace: Arc<RwLock<Option<WorkspaceSnapshot>>>,
    universal_state: Arc<RwLock<UniversalStateDto>>,
    runtime_perf: Arc<RwLock<RuntimePerfDto>>,
    runtime_metrics: RuntimeMetrics,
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

        let cadence_thread = start_cadence_updates(worker_state.clone());
        let system_telemetry = Arc::new(RwLock::new(super::system_telemetry::SystemTelemetryDto::default()));
        let telemetry_thread = super::system_telemetry::start(worker_state.clone(), system_telemetry.clone());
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
                    report_worker_panic(&panic_app, &panic_state, &panic_universal_state, payload.as_ref());
                }

            })
            .expect("failed to start runtime worker");

        Self {
            auth,
            state,

            stop_lock: Mutex::new(()),
            thread: Mutex::new(Some(thread)),
            cadence_thread: Mutex::new(Some(cadence_thread)),
            telemetry_thread: Mutex::new(Some(telemetry_thread)),
            requests,

            workspace,
            universal_state,
            runtime_perf,
            runtime_metrics,
        }

    }

    pub fn stop(&self) {

        let _stop = self.stop_lock.lock();
        self.state.cancel();

        let cadence_thread = self.cadence_thread.lock().take();
        if let Some(thread) = cadence_thread.as_ref() {
            thread.thread().unpark();
        }
        let telemetry_thread = self.telemetry_thread.lock().take();
        if let Some(thread) = telemetry_thread.as_ref() {
            thread.thread().unpark();
        }

        if let Some(thread) = self.thread.lock().take() {
            let _ = thread.join();
        }
        if let Some(thread) = telemetry_thread {
            let _ = thread.join();
        }
        if let Some(thread) = cadence_thread {
            let _ = thread.join();
        }

    }
}

impl Drop for RuntimeControl {
    fn drop(&mut self) {

        self.stop();

    }
}
use super::*;
