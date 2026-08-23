pub struct RuntimeControl {
    auth: AuthControl,
    state: SharedState,
    thread: Mutex<Option<JoinHandle<()>>>,
    requests: Sender<RuntimeRequest>,
    workspace: Arc<RwLock<Option<WorkspaceSnapshot>>>,
}

pub(crate) enum RuntimeRequest {
    SelectProfile(Option<GameProfile>, Sender<Result<AppStateDto, String>>),
    Rescan(Sender<Result<(), String>>),
    Eject(Sender<Result<(), String>>),
    ScanWorkspace(Sender<Result<WorkspaceScanDto, String>>),
    StartRecording(Sender<Result<RecorderStateDto, String>>),
    StopRecording(Sender<Result<RecorderStateDto, String>>),
    GetRecorderState(Sender<RecorderStateDto>),
}

#[derive(Default)]
pub(crate) struct FeatureKeys {
    pub(crate) universal_aimbot: bool,
    pub(crate) universal_aimbot_prediction: bool,
    pub(crate) universal_aimbot_shake: bool,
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
    pub(crate) auto_parry_dribble: bool,
    pub(crate) bounty_detection: bool,
    pub(crate) aerodynamic_slash_detection: bool,
    pub(crate) telekinesis_detection: bool,
    pub(crate) freeze_detection: bool,
    pub(crate) martyrdom_detection: bool,
    pub(crate) anti_phantom: bool,
    pub(crate) triggerbot_singularity: bool,
    pub(crate) triggerbot_dribble: bool,
    pub(crate) ability_triggerbot_singularity: bool,
    pub(crate) auto_spam_singularity: bool,
    pub(crate) auto_spam_dribble: bool,
    pub(crate) auto_spam_pulse: bool,
    pub(crate) ability_esp: bool,
}

#[derive(Default)]
pub(crate) struct RecorderKey {
    pub(crate) down: bool,
}

#[derive(Default)]
pub(crate) struct MenuKey {
    pub(crate) down: bool,
    pub(crate) keybind: u16,
}

#[derive(Default)]
pub(crate) struct AutoParryTrace {
    file: Option<File>,
    last_state: String,
    last_write: Option<Instant>,
}

impl AutoParryTrace {
    pub(crate) fn new() -> Self {
        if std::env::var_os("FATOMIC_TRACE_AUTO_PARRY").is_none() {
            return Self::default();
        }

        let Some(root) = std::env::var_os("LOCALAPPDATA") else {
            return Self::default();
        };
        let directory = std::path::PathBuf::from(root)
            .join("Fatomic")
            .join("diagnostics");
        if fs::create_dir_all(&directory).is_err() {
            return Self::default();
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(directory.join("auto_parry_runtime.log"))
            .ok();
        let mut trace = Self {
            file,
            last_state: String::new(),
            last_write: None,
        };
        trace.write("runtime_started", "runtime_started", Instant::now(), true);
        trace
    }

    pub(crate) fn enabled(&self) -> bool {
        self.file.is_some()
    }

    pub(crate) fn write(&mut self, state: &str, details: &str, now: Instant, force: bool) {
        let heartbeat_due = self
            .last_write
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
        if !force && state == self.last_state && !heartbeat_due {
            return;
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let _ = writeln!(file, "{} {details}", unix_ms());
        let _ = file.flush();
        self.last_state.clear();
        self.last_state.push_str(state);
        self.last_write = Some(now);
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct FeatureNoticeDto {
    pub(crate) label: String,
    pub(crate) enabled: bool,
}

pub(crate) struct RuntimeOptions {
    pub(crate) workspace: Arc<RwLock<Option<WorkspaceSnapshot>>>,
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
        let worker_workspace = workspace.clone();
        let thread = thread::Builder::new()
            .name("fatomic-runtime".to_string())
            .spawn(move || {
                run(
                    app,
                    worker_state,
                    worker_auth,
                    auth_service,
                    overlay,
                    request_rx,
                    RuntimeOptions {
                        workspace: worker_workspace,
                        manage_menu,
                    },
                )
            })
            .expect("failed to start runtime worker");
        Self {
            auth,
            state,
            thread: Mutex::new(Some(thread)),
            requests,
            workspace,
        }
    }

    pub fn stop(&self) {
        self.state.cancel();
        if let Some(thread) = self.thread.lock().take() {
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
