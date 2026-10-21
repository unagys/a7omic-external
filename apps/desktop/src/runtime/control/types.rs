use super::*;

pub(crate) enum RuntimeRequest {
    SelectProfile(Option<GameProfile>, Sender<Result<AppStateDto, String>>),
    Rescan(Sender<Result<(), String>>),
    Eject(Sender<Result<(), String>>),

    HomeSnapshot(Sender<Result<HomeSnapshot, String>>),
    HomePlayerAction(HomePlayerAction, HomePlayerSelector, bool, Sender<Result<HomePlayerActions, String>>),
    ExplorerState(ExplorerRequestDto, Sender<Result<ExplorerStateDto, String>>),

    ScanWorkspace(Sender<Result<WorkspaceScanDto, String>>),
    ExternalLuaVmTarget(String, Sender<Result<crate::services::external_luavm::ExternalLuaVmTarget, String>>),
    AvatarTarget(String, Sender<Result<crate::games::universal::avatar::AvatarTarget, String>>),

    StartRecording(Sender<Result<RecorderStateDto, String>>),
    StopRecording(Sender<Result<RecorderStateDto, String>>),
    GetRecorderState(Sender<RecorderStateDto>),

    SetParryTrace(Box<Option<AutoParryTrace>>, Sender<(AutoParryTraceStatus, AutoParryTrace)>),
    #[cfg(debug_assertions)]
    SofDiagnostics(Sender<Result<serde_json::Value, String>>),
    #[cfg(debug_assertions)]
    PauseCombatInput(u32, String, u64, Sender<Result<u64, String>>),
}

#[derive(Default)]
pub(crate) struct FeatureKeys {
    pub(crate) assist: bool,
    pub(crate) settings_revision: Option<u64>,
    pub(crate) settings: Option<Arc<AppSettings>>,
    combat_input_guard: Option<CombatInputGuard>,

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
    pub(crate) freeze_detection: bool,
    pub(crate) telekinesis_detection: bool,
    pub(crate) bounty_detection: bool,
    pub(crate) martyrdom_detection: bool,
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

struct CombatInputGuard {
    revision: u64,
    pid: u32,
    hwnd: usize,
    profile: Option<GameProfile>,
    generation: String,
    guard: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl FeatureKeys {
    pub(in crate::runtime) fn combat_input_guard(
        &mut self,
        revision: u64,
        pid: u32,
        hwnd: usize,
        profile: Option<GameProfile>,
        generation: &str,
        make: impl FnOnce() -> Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Arc<dyn Fn() -> bool + Send + Sync> {

        // these keys and the captured state belong to one runtime worker.
        if let Some(cached) = self.combat_input_guard.as_ref() {
            if cached.revision == revision
                && cached.pid == pid
                && cached.hwnd == hwnd
                && cached.profile == profile
                && cached.generation == generation
            {
                return cached.guard.clone();
            }
        }
        let guard = make();
        self.combat_input_guard = Some(CombatInputGuard {
            revision,
            pid,
            hwnd,
            profile,
            generation: generation.to_string(),
            guard: guard.clone(),
        });
        guard

    }
}

#[derive(Default)]
pub(crate) struct RecorderKey {
    pub(crate) down: bool,
    pub(crate) delete_down: bool,
    pub(crate) delete_initialized: bool,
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
    pub(crate) system_telemetry: Arc<RwLock<super::super::system_telemetry::SystemTelemetryDto>>,
    pub(crate) alert_engine: Arc<Mutex<super::super::alerts::PerformanceAlertEngine>>,
    pub(crate) manage_menu: bool,
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/control/types/combat_guard.rs"]
mod combat_guard_tests;
