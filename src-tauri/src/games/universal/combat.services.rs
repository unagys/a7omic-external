use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::*;
use crate::settings::{
    UniversalCombatOutputMode, UniversalCombatSettingsV2, UniversalFovAnchor, UniversalFovSettings,
    UniversalFovUnit, UniversalHitPartMode, UniversalLeadMode, UniversalMotionModel,
    UniversalMotionSettings, UniversalMotionSource, UniversalNetworkModel,
    UniversalPredictionSettings, UniversalSmoothingMethod, UniversalTargetPriority,
    UniversalTargetingSettings, UniversalTriggerDelayMode, UniversalTriggerHitTest,
    UniversalTriggerPrecision,
};

mod combat_input {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, SyncSender};
    use std::sync::{Arc, Once};

    use parking_lot::Mutex;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, LLMHF_INJECTED, MSG,
        MSLLHOOKSTRUCT, SetWindowsHookExW, TranslateMessage, WH_MOUSE_LL, WM_LBUTTONDOWN,
        WM_LBUTTONUP,
    };

    use crate::platform::platform_input::__synthetic_mouse_marker;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(super) enum PhysicalMouseEvent {
        Down,
        Up,
    }

    struct MouseHookState {
        sender: SyncSender<PhysicalMouseEvent>,
        receiver: Mutex<Receiver<PhysicalMouseEvent>>,
        armed: AtomicBool,
        intercepting: AtomicBool,
        target_hwnd: AtomicUsize,
        ready: AtomicBool,
        emergency_release: AtomicBool,
        error: Mutex<Option<String>>,
    }

    static __hook: OnceLock<Arc<MouseHookState>> = OnceLock::new();
    static __start: Once = Once::new();
    #[cfg(debug_assertions)]
    const __e2e_mouse_marker: usize = 0xA70C_E2E1;
    #[cfg(debug_assertions)]
    static __allow_e2e_mouse: OnceLock<bool> = OnceLock::new();

    fn state() -> &'static Arc<MouseHookState> {
        let state = __hook.get_or_init(|| {
            let (sender, receiver) = mpsc::sync_channel(32);
            Arc::new(MouseHookState {
                sender,
                receiver: Mutex::new(receiver),
                armed: AtomicBool::new(false),
                intercepting: AtomicBool::new(false),
                target_hwnd: AtomicUsize::new(0),
                ready: AtomicBool::new(false),
                emergency_release: AtomicBool::new(false),
                error: Mutex::new(None),
            })
        });
        __start.call_once(|| {
            let worker = state.clone();
            let _ = std::thread::Builder::new()
                .name("universal-mouse-hook".to_string())
                .spawn(move || unsafe {
                    match SetWindowsHookExW(WH_MOUSE_LL, Some(callback), None, 0) {
                        Ok(hook) => {
                            worker.ready.store(true, Ordering::Release);
                            let mut message = MSG::default();
                            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                                let _ = TranslateMessage(&message);
                                DispatchMessageW(&message);
                            }
                            let _ =
                                windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hook);
                        }
                        Err(error) => {
                            *worker.error.lock() = Some(format!("mouse hook unavailable: {error}"));
                        }
                    }
                });
        });
        state
    }

    pub(super) fn arm_mouse_hook(hwnd: windows::Win32::Foundation::HWND, armed: bool) -> bool {
        let state = state();
        state.target_hwnd.store(hwnd.0 as usize, Ordering::Release);
        state.armed.store(armed, Ordering::Release);
        state.ready.load(Ordering::Acquire)
    }

    pub(super) fn disarm_mouse_hook() {
        let state = state();
        state.armed.store(false, Ordering::Release);
        state.intercepting.store(false, Ordering::Release);
        state.target_hwnd.store(0, Ordering::Release);
    }

    pub(super) fn stop_mouse_hook() {
        let state = state();
        state.armed.store(false, Ordering::Release);
        state.target_hwnd.store(0, Ordering::Release);
    }

    pub(super) fn next_mouse_event() -> Option<PhysicalMouseEvent> {
        let state = state();
        state.receiver.lock().try_recv().ok()
    }

    pub(super) fn mouse_intercepting() -> bool {
        state().intercepting.load(Ordering::Acquire)
    }

    pub(super) fn take_hook_error() -> Option<String> {
        let state = state();
        if state.emergency_release.swap(false, Ordering::AcqRel) {
            return Some("physical mouse event queue overflowed".to_string());
        }
        state.error.lock().take()
    }

    unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code < 0 {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        let Some(state) = __hook.get() else {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        };
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if ignore_mouse_event(mouse.flags, mouse.dwExtraInfo) {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        let message = wparam.0 as u32;
        if message == WM_LBUTTONDOWN {
            let foreground = unsafe { GetForegroundWindow() };
            let eligible = state.armed.load(Ordering::Acquire)
                && foreground.0 as usize == state.target_hwnd.load(Ordering::Acquire);
            if eligible && state.sender.try_send(PhysicalMouseEvent::Down).is_ok() {
                state.intercepting.store(true, Ordering::Release);
                return LRESULT(1);
            }
        } else if message == WM_LBUTTONUP && state.intercepting.swap(false, Ordering::AcqRel) {
            if state.sender.try_send(PhysicalMouseEvent::Up).is_ok() {
                return LRESULT(1);
            }
            state.emergency_release.store(true, Ordering::Release);
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn ignore_mouse_event(flags: u32, extra: usize) -> bool {
        if extra == __synthetic_mouse_marker {
            return true;
        }
        if flags & LLMHF_INJECTED == 0 {
            return false;
        }
        #[cfg(debug_assertions)]
        if extra == __e2e_mouse_marker
            && *__allow_e2e_mouse
                .get_or_init(|| std::env::var("A7OMIC_E2E_MOUSE").is_ok_and(|value| value == "1"))
        {
            return false;
        }
        true
    }

    #[cfg(test)]
    pub(in crate::games::universal::engine) fn hook_ignores(flags: u32, extra: usize) -> bool {
        ignore_mouse_event(flags, extra)
    }
}
mod damage_reticles {
    use super::*;

    pub(crate) const __lifetime: Duration = Duration::from_millis(900);
    const __max_events: usize = 24;

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct DamageReticle {
        pub(crate) created_at: Instant,
        pub(crate) damage: f32,
        pub(crate) position: Vec3,
        pub(crate) sequence: u64,
    }

    #[derive(Clone, Copy, Debug)]
    struct HealthSample {
        current: f32,
        maximum: f32,
    }

    #[derive(Default)]
    pub(crate) struct DamageReticles {
        active: VecDeque<DamageReticle>,
        health: HashMap<PlayerKey, HealthSample>,
        seen: HashSet<PlayerKey>,
        sequence: u64,
    }

    impl DamageReticles {
        pub(crate) fn update(&mut self, players: &[PlayerData], enabled: bool, now: Instant) {
            if !enabled {
                self.clear();
                return;
            }
            self.active
                .retain(|reticle| now.saturating_duration_since(reticle.created_at) < __lifetime);
            self.seen.clear();
            for player in players {
                self.seen.insert(player.key);
                if !valid_health(player.health, player.max_health) {
                    self.health.remove(&player.key);
                    continue;
                }
                let sample = HealthSample {
                    current: player.health,
                    maximum: player.max_health,
                };
                let previous = self.health.insert(player.key, sample);
                let Some(previous) = previous else {
                    continue;
                };
                let maximum_slop = player.max_health.abs().mul_add(0.01, 0.1);
                let damage = previous.current - player.health;
                if (previous.maximum - player.max_health).abs() > maximum_slop || damage <= 0.01 {
                    continue;
                }
                let Some(position) = reticle_position(player) else {
                    continue;
                };
                self.sequence = self.sequence.wrapping_add(1).max(1);
                self.active.push_back(DamageReticle {
                    created_at: now,
                    damage,
                    position,
                    sequence: self.sequence,
                });
                while self.active.len() > __max_events {
                    self.active.pop_front();
                }
            }
            self.health.retain(|key, _| self.seen.contains(key));
        }

        pub(crate) fn active(&self) -> impl Iterator<Item = &DamageReticle> {
            self.active.iter()
        }

        fn clear(&mut self) {
            self.active.clear();
            self.health.clear();
            self.seen.clear();
        }
    }

    fn reticle_position(player: &PlayerData) -> Option<Vec3> {
        ["Head", "UpperTorso", "HumanoidRootPart"]
            .iter()
            .find_map(|name| player.parts.get(*name).copied())
            .or(player.position)
            .filter(|position| {
                position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
            })
    }

    fn valid_health(current: f32, maximum: f32) -> bool {
        current.is_finite() && maximum.is_finite() && current >= 0.0 && maximum > 0.0
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn player(health: f32, generation: u64) -> PlayerData {
            PlayerData {
                key: PlayerKey {
                    player_address: 10,
                    generation,
                },
                health,
                max_health: 100.0,
                position: Some(Vec3 {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                }),
                ..Default::default()
            }
        }

        #[test]
        fn emits_only_same_generation_health_loss_and_expires_it() {
            let now = Instant::now();
            let mut reticles = DamageReticles::default();
            reticles.update(&[player(100.0, 1)], true, now);
            reticles.update(&[player(72.5, 1)], true, now + Duration::from_millis(10));

            let active = reticles.active().copied().collect::<Vec<_>>();
            assert_eq!(active.len(), 1);
            assert!((active[0].damage - 27.5).abs() < 0.001);

            reticles.update(&[player(50.0, 2)], true, now + Duration::from_millis(20));
            assert_eq!(reticles.active().count(), 1);

            reticles.update(&[], true, now + Duration::from_millis(10) + __lifetime);
            assert_eq!(reticles.active().count(), 0);
        }

        #[test]
        fn disable_clears_events_and_resets_the_health_baseline() {
            let now = Instant::now();
            let mut reticles = DamageReticles::default();
            reticles.update(&[player(100.0, 1)], true, now);
            reticles.update(&[player(80.0, 1)], true, now + Duration::from_millis(10));
            reticles.update(&[player(60.0, 1)], false, now + Duration::from_millis(20));
            reticles.update(&[player(40.0, 1)], true, now + Duration::from_millis(30));

            assert_eq!(reticles.active().count(), 0);
        }
    }
}
pub(crate) use damage_reticles::{
    __lifetime as __damage_reticle_lifetime, DamageReticle, DamageReticles,
};
mod combat_types {
    use super::*;

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CombatDropReason {
        #[default]
        Inactive,
        FocusLost,
        AuthenticationLost,
        InputBlocked,
        MenuOpen,
        InvalidProcess,
        InvalidViewport,
        ViewportStale,
        WorldStale,
        FrameSkew,
        VisibilityStale,
        MissingCapability,
        NoTarget,
        InvalidPrediction,
        ProjectileUnavailable,
        ProjectileNoSolution,
        TrajectoryUnverified,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum ResetReason {
        FocusChanged,
        ProcessChanged,
        SettingsChanged,
        ActivationReleased,
        CameraChanged,
        InputLost,
        Explicit,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) struct CombatProcessIdentity {
        pub(crate) pid: u32,
        pub(crate) generation: u64,
        pub(crate) image_identity: u64,
    }

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    pub struct CombatCapabilitiesDto {
        pub relative_mouse: bool,
        pub camera_read: bool,
        pub camera_write: bool,
        pub primitive_read: bool,
        pub primitive_write: bool,
        pub precise_parts: bool,
        pub visibility: bool,
        pub trajectory: bool,
    }

    pub(crate) type CombatCapabilities = CombatCapabilitiesDto;

    impl CombatCapabilitiesDto {
        #[cfg(test)]
        pub(crate) fn all() -> Self {
            Self {
                relative_mouse: true,
                camera_read: true,
                camera_write: true,
                primitive_read: true,
                primitive_write: true,
                precise_parts: true,
                visibility: true,
                trajectory: true,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) struct ActivationState {
        pub(crate) focused: bool,
        pub(crate) authenticated: bool,
        pub(crate) input_allowed: bool,
        pub(crate) menu_open: bool,
        pub(crate) aimbot_active: bool,
        pub(crate) trigger_active: bool,
        pub(crate) silent_active: bool,
        pub(crate) activation_epoch: u64,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum PhysicalButtonEvent {
        Down,
        Up,
    }

    #[derive(Clone, Debug)]
    pub struct CombatFrame {
        pub(crate) frame_id: u64,
        pub(crate) timestamp_qpc: Duration,
        pub(crate) process: CombatProcessIdentity,
        pub(crate) settings_revision: u64,
        pub(crate) world_sequence: u64,
        pub(crate) world_timestamp_qpc: Duration,
        pub(crate) viewport_generation: u64,
        pub(crate) viewport_anchor_mode: ViewportAnchorMode,
        pub(crate) viewport_timestamp_qpc: Duration,
        pub(crate) visibility_generation: u64,
        pub(crate) visibility_timestamp_qpc: Duration,
        pub(crate) render_interval: Duration,
        pub(crate) control_interval: Duration,
        pub(crate) matrix: Mat4,
        pub(crate) bounds: WindowBounds,
        pub(crate) anchor: Vec2,
        pub(crate) crosshair_anchor: Vec2,
        pub(crate) cursor_anchor: Option<Vec2>,
        pub(crate) camera_position: Vec3,
        pub(crate) camera_forward: Vec3,
        pub(crate) camera_address: usize,
        pub(crate) camera_rotation: Mat3,
        pub(crate) local_position: Vec3,
        pub(crate) ping_ms: Option<f32>,
        pub(crate) ping_timestamp_qpc: Option<Duration>,
        pub(crate) physical_mouse_down: bool,
        pub(crate) physical_events: Arc<[PhysicalButtonEvent]>,
        pub(crate) capabilities: CombatCapabilities,
        pub(crate) players: Arc<[PlayerData]>,
        pub(crate) target_allowed: Option<fn(&PlayerData) -> bool>,
        pub(crate) screen_targets_only: bool,
        pub(crate) aim_mouse: Option<AimMouse>,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct AimMouse {
        pub(crate) sequence: u64,
        pub(crate) moved: bool,
        pub(crate) count_limit: Option<f32>,
    }

    #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct TargetScoreDto {
        pub total: f32,
        pub fov: f32,
        pub distance: f32,
        pub health: f32,
    }

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct TargetingTelemetryDto {
        pub frame_id: u64,
        pub target_player_address: Option<usize>,
        pub target_generation: Option<u64>,
        pub target_part: Option<UniversalAimPart>,
        pub current_world_point: Option<Vec3>,
        pub predicted_world_point: Option<Vec3>,
        pub current_screen_point: Option<Vec2>,
        pub predicted_screen_point: Option<Vec2>,
        pub trajectory_screen_points: Vec<Vec2>,
        pub selected_shape_min: Option<Vec2>,
        pub selected_shape_max: Option<Vec2>,
        pub selected_shape_points: Vec<Vec2>,
        pub score: Option<TargetScoreDto>,
        pub fov_metric: Option<f32>,
        pub fov_unit: Option<UniversalFovUnit>,
        pub fov_anchor: Option<UniversalFovAnchor>,
        pub anchor_point: Option<Vec2>,
        pub channel: Option<CombatTargetChannel>,
        pub capture_age_ms: Option<f32>,
        pub dispatch_ms: Option<f32>,
        pub network_ms: Option<f32>,
        pub effective_lead_ms: Option<f32>,
        pub raw_velocity: Option<Vec3>,
        pub history_velocity: Option<Vec3>,
        pub acceleration: Option<Vec3>,
        pub motion_confidence: Option<f32>,
        pub raw_velocity_rejected: bool,
        pub lock_age_ms: Option<f32>,
        pub challenger_margin: Option<f32>,
        pub challenger_dwell_ms: Option<f32>,
        pub lock_event: Option<CombatLockEvent>,
        pub visibility: Option<bool>,
        pub requested_output: Option<UniversalCombatOutputMode>,
        pub dispatched_output: Option<UniversalCombatOutputMode>,
        pub dispatch_owner: Option<CombatInputOwner>,
        pub dispatch_applied: bool,
        pub dispatch_error: Option<String>,
        pub approximate_shape: bool,
        pub trigger_phase: Option<UniversalTriggerPhase>,
        pub drop_reason: Option<CombatDropReason>,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct AimDecision {
        pub(crate) key: PlayerKey,
        pub(crate) part: UniversalAimPart,
        pub(crate) current_world_point: Vec3,
        pub(crate) world_point: Vec3,
        pub(crate) screen_point: Vec2,
        pub(crate) output: UniversalCombatOutputMode,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CombatInputOwner {
        EmergencyRestore,
        PhysicalReplay,
        Silent,
        Trigger,
        Camera,
        RelativeMouse,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CombatLockEvent {
        Acquired,
        Switched,
        BreakInvalid,
        BreakFov,
        BreakOcclusion,
        ReacquireBlocked,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CombatTargetChannel {
        Aimbot,
        Trigger,
        Silent,
    }

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum TriggerAction {
        Press,
        Release,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct TriggerDecision {
        pub(crate) action: TriggerAction,
        pub(crate) key: PlayerKey,
        pub(crate) part: UniversalAimPart,
        pub(crate) character_generation: u64,
        pub(crate) settings_revision: u64,
        pub(crate) world_point: Vec3,
        pub(crate) roll: u8,
        pub(crate) approximate_shape: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct SilentDecision {
        pub(crate) key: PlayerKey,
        pub(crate) part: UniversalAimPart,
        pub(crate) character_address: usize,
        pub(crate) part_address: usize,
        pub(crate) settings_revision: u64,
        pub(crate) world_point: Vec3,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct CombatDecision {
        pub(crate) aim: Option<AimDecision>,
        pub(crate) trigger: Option<TriggerDecision>,
        pub(crate) silent: Option<SilentDecision>,
        pub(crate) owner: Option<CombatInputOwner>,
        pub(crate) drop_reason: Option<CombatDropReason>,
        pub(crate) telemetry: TargetingTelemetryDto,
    }

    impl CombatDecision {
        #[cfg(test)]
        pub(crate) fn target_key(&self) -> Option<PlayerKey> {
            self.aim.map(|aim| aim.key)
        }

        pub(super) fn dropped(frame_id: u64, reason: CombatDropReason) -> Self {
            Self {
                aim: None,
                trigger: None,
                silent: None,
                owner: None,
                drop_reason: Some(reason),
                telemetry: TargetingTelemetryDto {
                    frame_id,
                    drop_reason: Some(reason),
                    ..Default::default()
                },
            }
        }
    }
}
mod control {
    use super::*;

    mod aim {
        use super::*;

        impl UniversalEngine {
            #[allow(clippy::too_many_arguments)]
            pub(crate) fn update_aimbot(
                &mut self,
                players: &[PlayerData],
                local_position: Vec3,
                matrix: Mat4,
                bounds: WindowBounds,
                crosshair: Vec2,
                process: Option<&TargetProcess>,
                camera: Option<CameraAccess<'_>>,
                settings: &UniversalAimbotSettings,
                active: bool,
                prediction_active: bool,
                shake_active: bool,
                input_allowed: bool,
                intent_max_age: Duration,
                now: Instant,
                part_seed: u64,
            ) {
                if !active {
                    self.clear_aim_lock();
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                    self.reacquire_blocked = false;
                    self.state.aimbot_status = "disabled".to_string();
                    return;
                }
                if settings.wallcheck && !self.state.wallcheck_supported {
                    self.clear_aim_lock();
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                    self.state.aimbot_status = "wallcheck_unavailable".to_string();
                    return;
                }

                let mut effective = settings.clone();
                effective.prediction_enabled = prediction_active;
                effective.shake_enabled = shake_active;
                let previous_lock = self.aim_lock;
                let selected = self.select_aimbot_target(
                    players,
                    local_position,
                    matrix,
                    bounds,
                    crosshair,
                    &effective,
                    now,
                    part_seed,
                );

                let Some(selected) = selected else {
                    self.state.aimbot_status = if self.reacquire_blocked {
                        "reacquire_blocked"
                    } else {
                        "no_target"
                    }
                    .to_string();
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                    return;
                };

                if previous_lock != self.aim_lock {
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                }
                self.state.aimbot_target = Some(selected.player.name.clone());
                self.state.aimbot_target_bone = Some(selected.bone);
                self.state.aimbot_screen_distance = Some(selected.screen_distance);
                self.state.aimbot_prediction_point = Some(selected.predicted_screen);
                if !input_allowed {
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                    self.state.aimbot_status = "input_blocked".to_string();
                    return;
                }
                if !pointer_intent_ready(process, now, intent_max_age) {
                    self.last_aim_update = None;
                    self.mouse_remainder = Vec2::default();
                    self.state.aimbot_status = "stale_or_unfocused".to_string();
                    self.state.aimbot_input_result =
                        Some("pointer intent dropped before dispatch".to_string());
                    return;
                }
                if self.aimbot_backoff_until.is_some_and(|until| now < until) {
                    self.state.aimbot_status = "input_backoff".to_string();
                    return;
                }

                let elapsed = self
                    .last_aim_update
                    .map(|last| now.saturating_duration_since(last))
                    .unwrap_or(Duration::from_millis(4));
                self.last_aim_update = Some(now);

                match effective.output_mode {
                    UniversalOutputMode::CameraSnap | UniversalOutputMode::CameraSmooth => {
                        let Some(camera) = camera else {
                            self.state.aimbot_status = "camera_unavailable".to_string();
                            self.state.aimbot_input_result =
                                Some("current camera could not be resolved".to_string());
                            return;
                        };
                        match aim_camera(
                            camera,
                            selected.predicted_world,
                            if effective.output_mode == UniversalOutputMode::CameraSnap {
                                0.0
                            } else {
                                effective.smoothness
                            },
                            elapsed,
                        ) {
                            Ok(()) => {
                                self.aimbot_backoff_until = None;
                                self.state.aimbot_status = match effective.output_mode {
                                    UniversalOutputMode::CameraSnap => "camera_snapped",
                                    _ => "camera_smoothed",
                                }
                                .to_string();
                                self.state.aimbot_input_result =
                                    Some("camera rotation written".to_string());
                            }
                            Err(error) => {
                                self.aimbot_backoff_until = Some(now + __input_backoff);
                                self.state.aimbot_status = "camera_error".to_string();
                                self.state.aimbot_input_result = Some(error);
                            }
                        }
                    }
                    UniversalOutputMode::Mouse => {
                        self.move_mouse_aim(
                            selected.predicted_screen,
                            crosshair,
                            &effective,
                            now,
                            elapsed,
                        );
                    }
                }
            }

            fn move_mouse_aim(
                &mut self,
                target: Vec2,
                crosshair: Vec2,
                settings: &UniversalAimbotSettings,
                now: Instant,
                elapsed: Duration,
            ) {
                let mut target = target;
                if settings.shake_enabled {
                    let phase =
                        now.duration_since(self.started).as_secs_f32() * settings.shake_speed;
                    let target_x = phase.sin() * settings.shake_x
                        + (phase * 1.3).cos() * settings.shake_x * 0.5;
                    let target_y = (phase * 0.8).cos() * settings.shake_y
                        + (phase * 1.7).sin() * settings.shake_y * 0.3;
                    let blend = time_normalized_factor(
                        (settings.shake_smoothness / 100.0).clamp(0.0, 1.0),
                        elapsed,
                    );
                    self.shake_offset.x += (target_x - self.shake_offset.x) * blend;
                    self.shake_offset.y += (target_y - self.shake_offset.y) * blend;
                    target.x += self.shake_offset.x;
                    target.y += self.shake_offset.y;
                }

                let factor_x = smooth_axis_factor_dt(
                    settings.smoothing_enabled,
                    settings.smoothness,
                    settings.sensitivity,
                    elapsed,
                );
                let factor_y = smooth_axis_factor_dt(
                    settings.smoothing_enabled,
                    settings.smoothness_y,
                    settings.sensitivity,
                    elapsed,
                );
                let movement_x = (target.x - crosshair.x) * factor_x + self.mouse_remainder.x;
                let movement_y = (target.y - crosshair.y) * factor_y + self.mouse_remainder.y;
                if (target.x - crosshair.x).abs() < 1.0 && (target.y - crosshair.y).abs() < 1.0 {
                    self.mouse_remainder = Vec2::default();
                    self.state.aimbot_status = "aligned".to_string();
                    self.state.aimbot_input_result =
                        Some("no relative movement needed".to_string());
                    return;
                }
                let delta_x = movement_x.trunc() as i32;
                let delta_y = movement_y.trunc() as i32;
                self.mouse_remainder.x = movement_x - delta_x as f32;
                self.mouse_remainder.y = movement_y - delta_y as f32;
                if delta_x == 0 && delta_y == 0 {
                    self.state.aimbot_status = "subpixel".to_string();
                    self.state.aimbot_input_result =
                        Some("movement accumulated below one pixel".to_string());
                    return;
                }
                match self.input.send_input(InputRequest::MoveMouse {
                    x: delta_x,
                    y: delta_y,
                }) {
                    Ok(InputDispatchReceipt::MouseMoved) => {
                        self.aimbot_backoff_until = None;
                        self.state.aimbot_status = "moved".to_string();
                        self.state.aimbot_input_result =
                            Some(format!("relative move {delta_x},{delta_y}"));
                    }
                    Ok(_) => {
                        self.aimbot_backoff_until = Some(now + __input_backoff);
                        self.state.aimbot_status = "input_error".to_string();
                        self.state.aimbot_input_result =
                            Some("input dispatcher returned the wrong receipt".to_string());
                    }
                    Err(error) => {
                        self.aimbot_backoff_until = Some(now + __input_backoff);
                        self.state.aimbot_status = "input_error".to_string();
                        self.state.aimbot_input_result = Some(error);
                    }
                }
            }
        }

        pub(crate) fn smooth_axis_factor(enabled: bool, smoothness: f32, sensitivity: f32) -> f32 {
            if !enabled {
                return sensitivity.clamp(0.1, 5.0);
            }
            (1.0 - smoothness.clamp(0.0, 0.99)) * sensitivity.clamp(0.1, 5.0) * 0.1
        }

        pub(crate) fn smooth_axis_factor_dt(
            enabled: bool,
            smoothness: f32,
            sensitivity: f32,
            elapsed: Duration,
        ) -> f32 {
            let factor = smooth_axis_factor(enabled, smoothness, sensitivity);
            if enabled {
                time_normalized_factor(factor, elapsed)
            } else {
                factor
            }
        }
    }
    mod combat_control_types {
        use super::*;

        #[derive(Clone, Copy)]
        pub(crate) struct CameraAccess<'a> {
            pub(crate) process: &'a TargetProcess,
            pub(crate) address: usize,
        }

        #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct UniversalActivity {
            #[serde(default)]
            pub mouse_free: bool,
            #[serde(default)]
            pub district_silent: bool,
            #[serde(default)]
            pub district_aim: Option<crate::settings::ViolenceDistrictAimSettings>,
            #[serde(default)]
            pub district_aim_key: bool,
            pub freecam: bool,
            pub click_tp: bool,
            pub backtrack: bool,
            pub target_hovering: bool,
            #[serde(default)]
            pub desync: bool,
            #[serde(default)]
            pub timer: bool,
            pub anti_afk: bool,
            pub auto_clicker: bool,
            pub session_input_blocked: bool,
            #[serde(default)]
            pub camera_input_blocked: bool,
            pub aimbot: bool,
            pub aimbot_prediction: bool,
            pub aimbot_shake: bool,
            pub silent_aim: bool,
            pub silent_aim_prediction: bool,
            pub triggerbot: bool,
            pub triggerbot_prediction: bool,
        }

        impl UniversalActivity {
            pub(crate) fn busy(self) -> bool {
                self.combat_busy()
                    || self.auto_clicker
                    || self.freecam
                    || self.click_tp
                    || self.target_hovering
                    || self.desync
                    || self.timer
            }

            pub(crate) fn combat_busy(self) -> bool {
                self.aimbot || self.silent_aim || self.triggerbot
            }
        }

        #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct ViewportSampleDto {
            pub generation: u64,
            pub age_ms: u64,
            pub x: i32,
            pub y: i32,
            pub width: u32,
            pub height: u32,
            pub anchor: Vec2,
            pub cursor: Option<Vec2>,
            pub anchor_mode: ViewportAnchorMode,
        }

        #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct WorldSnapshotDto {
            pub generation: u64,
            pub sampled_at_ms: u64,
            pub age_ms: u64,
            pub player_count: usize,
        }

        #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct ControlIntentDto {
            pub generation: u64,
            pub channel: String,
            pub viewport_generation: u64,
            pub world_generation: u64,
            pub age_ms: u64,
            pub dropped: bool,
        }

        #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum CombatShadowReason {
            #[default]
            BothIdle,
            Match,
            LegacyOnly,
            V2Only,
            TargetMismatch,
            PartMismatch,
            V2Dropped,
        }

        #[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct CombatShadowDiffDto {
            pub frame_id: u64,
            pub aimbot: CombatShadowReason,
            pub trigger: CombatShadowReason,
            pub silent: CombatShadowReason,
            pub v2_drop_reason: Option<CombatDropReason>,
        }

        #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
        pub struct UniversalStateDto {
            #[serde(default)]
            pub mouse_free: crate::games::violence_district::__mouse_free::CursorState,
            pub active: bool,
            pub session_tools: SessionToolsStateDto,
            pub freecam: FreecamStateDto,
            #[serde(default)]
            pub click_tp: crate::games::universal::engine::ClickTpStateDto,
            #[serde(default)]
            pub hitbox_extender: crate::games::universal::engine::HitboxExtenderStateDto,
            #[serde(default)]
            pub backtrack: crate::games::universal::engine::BacktrackStateDto,
            #[serde(default)]
            pub target_hovering: crate::games::universal::engine::TargetHoveringStateDto,
            #[serde(default)]
            pub desync: crate::games::universal::engine::DesyncStateDto,
            #[serde(default)]
            pub timer: crate::games::universal::engine::TimerStateDto,
            pub input_allowed: bool,
            pub input_block_reason: Option<String>,
            pub wallcheck_supported: bool,
            pub visibility_capability: VisibilityCapability,
            pub visibility_generation: u64,
            pub visibility_age_ms: Option<u64>,
            pub viewport_generation: u64,
            pub viewport_age_ms: Option<u64>,
            pub viewport_anchor_mode: ViewportAnchorMode,
            pub viewport_sample: Option<ViewportSampleDto>,
            pub world_snapshot: WorldSnapshotDto,
            pub control_intent: Option<ControlIntentDto>,
            pub combat_v2_mode: UniversalCombatRuntimeMode,
            #[serde(default)]
            pub requested_combat_mode: UniversalCombatRuntimeMode,
            #[serde(default)]
            pub applied_combat_mode: Option<UniversalCombatRuntimeMode>,
            #[serde(default)]
            pub combat_mode_transition_pending: bool,
            #[serde(default)]
            pub combat_mode_transition_error: Option<String>,
            pub combat_v2_capabilities: CombatCapabilitiesDto,
            pub combat_v2_drop_reason: Option<CombatDropReason>,
            pub combat_v2_telemetry: Option<TargetingTelemetryDto>,
            pub combat_v2_dispatch: Option<DispatchReceipt>,
            pub combat_v2_shadow: Option<CombatShadowDiffDto>,
            pub aimbot_active: bool,
            pub aimbot_status: String,
            pub aimbot_target: Option<String>,
            pub aimbot_target_bone: Option<UniversalAimPart>,
            pub aimbot_screen_distance: Option<f32>,
            pub aimbot_prediction_point: Option<Vec2>,
            pub aimbot_input_result: Option<String>,
            pub silent_aim_active: bool,
            pub silent_aim_status: String,
            #[serde(default)]
            pub spear_passive: Option<bool>,
            #[serde(default)]
            pub district_aim: Option<crate::games::violence_district::__aim::State>,
            pub silent_aim_target: Option<String>,
            pub silent_aim_redirect_point: Option<Vec3>,
            pub silent_aim_transaction_phase: String,
            pub silent_aim_input_replayed: bool,
            pub silent_aim_part_redirected: bool,
            pub silent_aim_restored: bool,
            pub silent_aim_restore_error: Option<String>,
            pub triggerbot_active: bool,
            pub triggerbot_status: String,
            pub triggerbot_target: Option<String>,
            pub triggerbot_prediction_point: Option<Vec2>,
            pub triggerbot_pending_ms: Option<u64>,
            pub triggerbot_roll: Option<u8>,
            pub triggerbot_input_result: Option<String>,
            pub esp_status: String,
            pub esp_players: usize,
            pub exact_scene_ready: bool,
            pub exact_players: usize,
            pub exact_parts: usize,
            pub exact_mesh_parts: usize,
            pub exact_block_parts: usize,
            pub exact_assets_pending: usize,
            pub exact_assets_loaded: usize,
            pub exact_assets_failed: usize,
            pub exact_parts_mapped: usize,
            pub exact_scan_status: String,
            pub exact_asset_error: String,
            pub updated_at_ms: u64,
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(super) enum CombatModeStep {
            Ready,
            SameFamilyChanged,
            Cleanup(UniversalCombatRuntimeMode),
        }

        #[derive(Clone, Debug, Eq, PartialEq)]
        pub(super) enum CombatModeCapture {
            Ready,
            WaitingForPhysicalUp,
            Fatal(String),
        }

        #[derive(Debug, Default)]
        pub(super) struct CombatModeTransition {
            applied: Option<UniversalCombatRuntimeMode>,
            cleanup_from: Option<UniversalCombatRuntimeMode>,
            error: Option<String>,
        }

        impl CombatModeTransition {
            pub(super) fn begin(
                &mut self,
                requested: UniversalCombatRuntimeMode,
            ) -> CombatModeStep {
                let Some(applied) = self.applied else {
                    self.applied = Some(requested);
                    self.error = None;
                    return CombatModeStep::Ready;
                };
                if let Some(outgoing) = self.cleanup_from {
                    return CombatModeStep::Cleanup(outgoing);
                }
                if combat_mode_family(applied) == combat_mode_family(requested) {
                    self.applied = Some(requested);
                    self.error = None;
                    return if applied == requested {
                        CombatModeStep::Ready
                    } else {
                        CombatModeStep::SameFamilyChanged
                    };
                }
                self.cleanup_from = Some(applied);
                CombatModeStep::Cleanup(applied)
            }

            pub(super) fn fail(&mut self, error: String) {
                self.error = Some(error);
            }

            pub(super) fn complete(&mut self, requested: UniversalCombatRuntimeMode) {
                self.applied = Some(requested);
                self.cleanup_from = None;
                self.error = None;
            }

            pub(super) fn apply(
                &self,
                requested: UniversalCombatRuntimeMode,
                state: &mut UniversalStateDto,
            ) {
                state.combat_v2_mode = requested;
                state.requested_combat_mode = requested;
                state.applied_combat_mode = self.applied;
                state.combat_mode_transition_pending = self.cleanup_from.is_some();
                state.combat_mode_transition_error.clone_from(&self.error);
            }

            pub(super) fn pending(&self) -> bool {
                self.cleanup_from.is_some()
            }
        }

        fn combat_mode_family(mode: UniversalCombatRuntimeMode) -> bool {
            mode == UniversalCombatRuntimeMode::V2
        }

        #[cfg(test)]
        mod transition_tests {
            use super::*;

            #[test]
            fn initial_mode_matrix_applies_without_cleanup() {
                for mode in [
                    UniversalCombatRuntimeMode::Legacy,
                    UniversalCombatRuntimeMode::Shadow,
                    UniversalCombatRuntimeMode::V2,
                ] {
                    let mut transition = CombatModeTransition::default();
                    let mut state = UniversalStateDto::default();

                    assert_eq!(transition.begin(mode), CombatModeStep::Ready);
                    transition.apply(mode, &mut state);

                    assert_eq!(state.requested_combat_mode, mode);
                    assert_eq!(state.applied_combat_mode, Some(mode));
                    assert!(!state.combat_mode_transition_pending);
                    assert_eq!(state.combat_mode_transition_error, None);
                }
            }

            #[test]
            fn same_family_changes_are_visible_without_starting_cleanup() {
                let mut transition = CombatModeTransition::default();
                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::Legacy),
                    CombatModeStep::Ready
                );
                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::Shadow),
                    CombatModeStep::SameFamilyChanged
                );
                assert!(!transition.pending());
                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::Legacy),
                    CombatModeStep::SameFamilyChanged
                );
                assert!(!transition.pending());
            }

            #[test]
            fn pending_cleanup_finishes_the_original_family_then_commits_current_request() {
                let mut transition = CombatModeTransition::default();
                let mut state = UniversalStateDto::default();
                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::Legacy),
                    CombatModeStep::Ready
                );
                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::V2),
                    CombatModeStep::Cleanup(UniversalCombatRuntimeMode::Legacy)
                );
                transition.fail("restore failed".to_string());
                transition.apply(UniversalCombatRuntimeMode::V2, &mut state);
                assert_eq!(
                    state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Legacy)
                );
                assert!(state.combat_mode_transition_pending);
                assert_eq!(
                    state.combat_mode_transition_error.as_deref(),
                    Some("restore failed")
                );

                assert_eq!(
                    transition.begin(UniversalCombatRuntimeMode::Shadow),
                    CombatModeStep::Cleanup(UniversalCombatRuntimeMode::Legacy)
                );
                transition.complete(UniversalCombatRuntimeMode::Shadow);
                transition.apply(UniversalCombatRuntimeMode::Shadow, &mut state);

                assert_eq!(
                    state.requested_combat_mode,
                    UniversalCombatRuntimeMode::Shadow
                );
                assert_eq!(
                    state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Shadow)
                );
                assert!(!state.combat_mode_transition_pending);
                assert_eq!(state.combat_mode_transition_error, None);
            }
        }

        pub struct UniversalEngine {
            pub(crate) input: WindowsInput,
            pub(crate) damage_reticles: DamageReticles,
            pub(crate) click_tp_state: crate::games::universal::engine::ClickTpStateDto,
            pub(crate) hitbox_extender: crate::games::universal::engine::hitbox::HitboxExtender,
            pub(crate) backtrack: crate::games::universal::engine::backtrack::Backtrack,
            pub(crate) target_hovering:
                crate::games::universal::engine::target_hovering::TargetHovering,
            pub(crate) desync: crate::games::universal::engine::desync::Desync,
            pub(crate) timer: crate::games::universal::engine::timer::TimerManipulation,
            pub(crate) session_tools: SessionTools,
            pub(crate) visibility: VisibilityCache,
            pub(crate) viewport: ViewportTracker,
            pub(crate) last_viewport: Option<ViewportSample>,
            pub(crate) resolver: VelocityResolver,
            pub(crate) targeting_v2: TargetingEngine,
            pub(crate) dispatcher_v2: CombatDispatcher,
            pub(crate) district_silent: crate::games::violence_district::__silent::SpearAim,
            pub(crate) district_aim: crate::games::violence_district::__aim::Aim,
            pub(crate) physical_aim: Option<crate::platform::raw_input::AimMotion>,
            pub(crate) combat_frame_v2: Option<CombatFrame>,
            pub(crate) render_players: Option<(u64, std::sync::Arc<[PlayerData]>)>,
            pub(in crate::games::universal::engine) exact_scene: ExactSceneCache,
            pub(in crate::games::universal::engine) world_depth:
                Option<crate::games::universal::engine::__world_depth::WorldDepth>,
            pub(in crate::games::universal::engine) aim_lock: Option<AimTargetLock>,
            pub(in crate::games::universal::engine) target_challenge: Option<TargetChallenge>,
            pub(in crate::games::universal::engine) air_state: AirState,
            pub(crate) silent_target: Option<PlayerKey>,
            pub(crate) silent_transaction: Option<SilentTransaction>,
            pub(crate) silent_restore_blocked: bool,
            pub(crate) reacquire_blocked: bool,
            pub(crate) trigger_target: Option<usize>,
            pub(crate) trigger_started: Option<Instant>,
            pub(crate) trigger_fired: Option<usize>,
            pub(crate) last_click: Option<Instant>,
            pub(crate) aimbot_backoff_until: Option<Instant>,
            pub(crate) trigger_backoff_until: Option<Instant>,
            pub(crate) click_sequence: u64,
            pub(crate) part_sequence: u64,
            pub(crate) v2_activation_epoch: u64,
            pub(crate) v2_was_active: bool,
            pub(crate) legacy_physical_down: bool,
            pub(crate) mouse_remainder: Vec2,
            pub(crate) last_aim_update: Option<Instant>,
            pub(crate) shake_offset: Vec2,
            pub(crate) observed_at_ms: u64,
            pub(crate) started: Instant,
            pub(crate) state: UniversalStateDto,
            pub(super) combat_mode_transition: CombatModeTransition,
            pub(super) combat_mode_events: VecDeque<PhysicalMouseEvent>,
            pub(super) combat_mode_waiting_for_physical_up: bool,
        }

        impl Default for UniversalEngine {
            fn default() -> Self {
                Self {
                    input: WindowsInput::default(),
                    damage_reticles: DamageReticles::default(),
                    click_tp_state: Default::default(),
                    hitbox_extender: Default::default(),
                    backtrack: Default::default(),
                    target_hovering: Default::default(),
                    desync: Default::default(),
                    timer: Default::default(),
                    session_tools: SessionTools::default(),
                    visibility: VisibilityCache::default(),
                    viewport: ViewportTracker::default(),
                    last_viewport: None,
                    resolver: VelocityResolver::default(),
                    targeting_v2: TargetingEngine::default(),
                    dispatcher_v2: CombatDispatcher::default(),
                    district_silent: Default::default(),
                    district_aim: Default::default(),
                    physical_aim: None,
                    combat_frame_v2: None,
                    render_players: None,
                    exact_scene: ExactSceneCache::default(),
                    world_depth: None,
                    aim_lock: None,
                    target_challenge: None,
                    air_state: AirState::default(),
                    silent_target: None,
                    silent_transaction: None,
                    silent_restore_blocked: false,
                    reacquire_blocked: false,
                    trigger_target: None,
                    trigger_started: None,
                    trigger_fired: None,
                    last_click: None,
                    aimbot_backoff_until: None,
                    trigger_backoff_until: None,
                    click_sequence: 0,
                    part_sequence: 0,
                    v2_activation_epoch: 0,
                    v2_was_active: false,
                    legacy_physical_down: false,
                    mouse_remainder: Vec2::default(),
                    last_aim_update: None,
                    shake_offset: Vec2::default(),
                    observed_at_ms: 0,
                    started: Instant::now(),
                    state: UniversalStateDto::default(),
                    combat_mode_transition: CombatModeTransition::default(),
                    combat_mode_events: VecDeque::new(),
                    combat_mode_waiting_for_physical_up: false,
                }
            }
        }
    }
    mod combat_control_update {
        use super::combat_control_types::{
            CombatModeCapture, CombatModeStep, CombatModeTransition, CombatShadowDiffDto,
            CombatShadowReason,
        };
        use super::*;

        mod shadow {
            use super::*;

            impl UniversalEngine {
                pub(super) fn shadow_diff(
                    &self,
                    frame_id: u64,
                    decision: &CombatDecision,
                ) -> CombatShadowDiffDto {
                    let v2_aim = decision.aim.map(|aim| (aim.key, aim.part));
                    let legacy_aim = self.aim_lock.map(|aim| (aim.key, aim.bone));
                    CombatShadowDiffDto {
                        frame_id,
                        aimbot: compare_shadow_target(v2_aim, legacy_aim, decision.drop_reason),
                        trigger: compare_shadow_key(
                            decision.trigger.map(|trigger| trigger.key.player_address),
                            self.trigger_target,
                            decision.drop_reason,
                        ),
                        silent: compare_shadow_key(
                            decision.silent.map(|silent| silent.key),
                            self.silent_target,
                            decision.drop_reason,
                        ),
                        v2_drop_reason: decision.drop_reason,
                    }
                }
            }

            fn compare_shadow_target(
                v2: Option<(PlayerKey, UniversalAimPart)>,
                legacy: Option<(PlayerKey, UniversalAimPart)>,
                drop_reason: Option<CombatDropReason>,
            ) -> CombatShadowReason {
                match (v2, legacy) {
                    (None, None) => CombatShadowReason::BothIdle,
                    (Some(_), None) => CombatShadowReason::V2Only,
                    (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
                    (None, Some(_)) => CombatShadowReason::LegacyOnly,
                    (Some((v2_key, _)), Some((legacy_key, _))) if v2_key != legacy_key => {
                        CombatShadowReason::TargetMismatch
                    }
                    (Some((_, v2_part)), Some((_, legacy_part))) if v2_part != legacy_part => {
                        CombatShadowReason::PartMismatch
                    }
                    (Some(_), Some(_)) => CombatShadowReason::Match,
                }
            }

            fn compare_shadow_key<T: PartialEq>(
                v2: Option<T>,
                legacy: Option<T>,
                drop_reason: Option<CombatDropReason>,
            ) -> CombatShadowReason {
                match (v2, legacy) {
                    (None, None) => CombatShadowReason::BothIdle,
                    (Some(_), None) => CombatShadowReason::V2Only,
                    (None, Some(_)) if drop_reason.is_some() => CombatShadowReason::V2Dropped,
                    (None, Some(_)) => CombatShadowReason::LegacyOnly,
                    (Some(v2), Some(legacy)) if v2 == legacy => CombatShadowReason::Match,
                    (Some(_), Some(_)) => CombatShadowReason::TargetMismatch,
                }
            }

            fn process_access(
                can_write: impl FnOnce() -> bool,
                is_alive: impl FnOnce() -> bool,
            ) -> (bool, bool) {
                let writable = can_write();
                // a successful write-capability check already validates the live target.
                let readable = writable || is_alive();
                (readable, writable)
            }

            #[allow(clippy::too_many_arguments)]
            pub(super) fn build_combat_frame(
                started: Instant,
                frame_id: u64,
                settings_revision: u64,
                players: &std::sync::Arc<[PlayerData]>,
                world_sequence: u64,
                world_updated_at_ms: u64,
                local_position: Vec3,
                matrix: Mat4,
                bounds: WindowBounds,
                anchor: Vec2,
                cursor_anchor: Option<Vec2>,
                process: &TargetProcess,
                camera: Option<CameraAccess<'_>>,
                camera_position: Option<Vec3>,
                viewport_generation: Option<u64>,
                viewport_anchor_mode: Option<ViewportAnchorMode>,
                viewport_captured_at: Option<Instant>,
                ping_ms: Option<f32>,
                ping_sampled_at: Option<Instant>,
                visibility: VisibilityStatus,
                render_interval: Duration,
                control_interval: Duration,
                aim_mouse: Option<AimMouse>,
                physical_mouse_down: bool,
                physical_events: std::sync::Arc<[PhysicalButtonEvent]>,
                now: Instant,
            ) -> CombatFrame {
                let timestamp_qpc = now.saturating_duration_since(started);
                let world_age_ms = unix_ms().saturating_sub(world_updated_at_ms);
                let world_timestamp_qpc =
                    timestamp_qpc.saturating_sub(Duration::from_millis(world_age_ms));
                let viewport_timestamp_qpc = viewport_captured_at
                    .map(|captured| captured.saturating_duration_since(started))
                    .unwrap_or_default();
                let visibility_timestamp_qpc = visibility
                    .sampled_at
                    .map(|sampled| sampled.saturating_duration_since(started))
                    .unwrap_or_default();
                let camera_position = camera_position.filter(|position| finite_vec3(*position));
                let camera_rotation = camera.and_then(|camera| {
                    process
                        .read::<Mat3>(camera.address + offsets::camera::__rotation)
                        .ok()
                });
                let camera_forward = camera_rotation
                    .map(|rotation| Vec3 {
                        x: -rotation.data[2],
                        y: -rotation.data[5],
                        z: -rotation.data[8],
                    })
                    .unwrap_or_default();
                let identity = process.identity_token();
                let (readable, writable) =
                    process_access(|| process.can_write(), || process.is_alive());
                CombatFrame {
                    frame_id,
                    timestamp_qpc,
                    process: CombatProcessIdentity {
                        pid: process.pid,
                        generation: identity,
                        image_identity: identity
                            ^ (process.module_base as u64).rotate_left(17)
                            ^ process.module_size as u64,
                    },
                    settings_revision,
                    world_sequence,
                    world_timestamp_qpc,
                    viewport_generation: viewport_generation.unwrap_or_default(),
                    viewport_anchor_mode: viewport_anchor_mode.unwrap_or_default(),
                    viewport_timestamp_qpc,
                    visibility_generation: visibility.sample_generation,
                    visibility_timestamp_qpc,
                    render_interval,
                    control_interval,
                    matrix,
                    bounds,
                    anchor,
                    crosshair_anchor: screen_center(bounds),
                    cursor_anchor,
                    camera_position: camera_position.unwrap_or_default(),
                    camera_forward,
                    camera_address: camera.map(|camera| camera.address).unwrap_or_default(),
                    camera_rotation: camera_rotation.unwrap_or_default(),
                    local_position,
                    ping_ms,
                    ping_timestamp_qpc: ping_sampled_at
                        .map(|sampled| sampled.saturating_duration_since(started)),
                    physical_mouse_down,
                    physical_events,
                    capabilities: CombatCapabilities {
                        relative_mouse: true,
                        camera_read: camera_position.is_some() && camera_rotation.is_some(),
                        camera_write: camera.is_some() && writable,
                        primitive_read: readable,
                        primitive_write: writable,
                        precise_parts: has_precise_parts(players),
                        visibility: visibility.capability == VisibilityCapability::Ready,
                        trajectory: false,
                    },
                    players: players.clone(),
                    target_allowed: None,
                    screen_targets_only: false,
                    aim_mouse,
                }
            }

            pub(super) fn aim_mouse(
                previous: &mut Option<crate::platform::raw_input::AimMotion>,
                current: Option<crate::platform::raw_input::AimMotion>,
            ) -> Option<AimMouse> {
                let current = current?;
                let moved =
                    previous
                        .as_ref()
                        .map_or(current.x != 0 || current.y != 0, |previous| {
                            (current.epoch != previous.epoch && (current.x != 0 || current.y != 0))
                                || (current.epoch == previous.epoch
                                    && current.sequence > previous.sequence
                                    && (current.x != previous.x || current.y != previous.y))
                        });
                *previous = Some(current);
                Some(AimMouse {
                    sequence: current.sequence,
                    moved,
                    count_limit: None,
                })
            }

            pub(super) fn silent_status(
                active: bool,
                hook_ready: bool,
                decision: &CombatDecision,
                receipt: &DispatchReceipt,
            ) -> &'static str {
                use crate::games::universal::engine::combat::dispatch::SilentDispatchPhase;

                if receipt.blocked {
                    return "blocked";
                }
                if !active {
                    return "disabled";
                }
                if receipt.error.is_some() {
                    return "dispatch_error";
                }
                if receipt.silent_restored {
                    return "restored";
                }
                if receipt.silent_redirected {
                    return "redirected";
                }
                match decision.drop_reason {
                    Some(CombatDropReason::Inactive) => "disabled",
                    Some(CombatDropReason::VisibilityStale) => "wallcheck_unavailable",
                    Some(CombatDropReason::MissingCapability) => "write_unavailable",
                    Some(CombatDropReason::NoTarget) => "no_target",
                    Some(
                        CombatDropReason::AuthenticationLost
                        | CombatDropReason::InputBlocked
                        | CombatDropReason::MenuOpen,
                    ) => "input_blocked",
                    Some(
                        CombatDropReason::InvalidPrediction
                        | CombatDropReason::ProjectileUnavailable
                        | CombatDropReason::ProjectileNoSolution
                        | CombatDropReason::TrajectoryUnverified,
                    ) => "prediction_unavailable",
                    Some(_) => "stale_or_unfocused",
                    None if receipt.silent_phase == SilentDispatchPhase::Restoring => "restoring",
                    None if matches!(
                        receipt.silent_phase,
                        SilentDispatchPhase::Redirected | SilentDispatchPhase::ClickReplayed,
                    ) =>
                    {
                        "redirecting"
                    }
                    None if decision.silent.is_none() => "no_target",
                    None if !hook_ready => "hook_starting",
                    None => "armed",
                }
            }

            #[cfg(test)]
            mod tests {
                use super::*;

                fn key(address: usize) -> PlayerKey {
                    PlayerKey {
                        player_address: address,
                        generation: 7,
                    }
                }

                #[test]
                fn process_capabilities_share_one_live_write_check() {
                    use std::cell::Cell;

                    for (writable, alive, expected, alive_checks) in [
                        (true, true, (true, true), 0),
                        (false, true, (true, false), 1),
                        (false, false, (false, false), 1),
                    ] {
                        let writes = Cell::new(0);
                        let reads = Cell::new(0);
                        let access = process_access(
                            || {
                                writes.set(writes.get() + 1);
                                writable
                            },
                            || {
                                reads.set(reads.get() + 1);
                                alive
                            },
                        );

                        assert_eq!(access, expected);
                        assert_eq!(writes.get(), 1);
                        assert_eq!(reads.get(), alive_checks);
                    }
                }

                #[test]
                fn process_capabilities_recheck_each_frame() {
                    use std::cell::Cell;

                    let checks = Cell::new(0);
                    let live = Cell::new(true);
                    let sample = || {
                        process_access(
                            || {
                                checks.set(checks.get() + 1);
                                live.get()
                            },
                            || live.get(),
                        )
                    };

                    assert_eq!(sample(), (true, true));
                    live.set(false);
                    assert_eq!(sample(), (false, false));
                    assert_eq!(checks.get(), 2);
                }

                #[test]
                fn shadow_target_comparison_explains_every_difference() {
                    assert_eq!(
                        compare_shadow_target(None, None, None),
                        CombatShadowReason::BothIdle
                    );
                    assert_eq!(
                        compare_shadow_target(Some((key(1), UniversalAimPart::Head)), None, None),
                        CombatShadowReason::V2Only
                    );
                    assert_eq!(
                        compare_shadow_target(
                            None,
                            Some((key(1), UniversalAimPart::Head)),
                            Some(CombatDropReason::WorldStale),
                        ),
                        CombatShadowReason::V2Dropped
                    );
                    assert_eq!(
                        compare_shadow_target(
                            Some((key(1), UniversalAimPart::Head)),
                            Some((key(2), UniversalAimPart::Head)),
                            None,
                        ),
                        CombatShadowReason::TargetMismatch
                    );
                    assert_eq!(
                        compare_shadow_target(
                            Some((key(1), UniversalAimPart::Head)),
                            Some((key(1), UniversalAimPart::UpperTorso)),
                            None,
                        ),
                        CombatShadowReason::PartMismatch
                    );
                    assert_eq!(
                        compare_shadow_target(
                            Some((key(1), UniversalAimPart::Head)),
                            Some((key(1), UniversalAimPart::Head)),
                            None,
                        ),
                        CombatShadowReason::Match
                    );
                }

                #[test]
                fn shadow_key_comparison_never_uses_untyped_error_text() {
                    assert_eq!(
                        compare_shadow_key(Some(key(1)), Some(key(2)), None),
                        CombatShadowReason::TargetMismatch
                    );
                    assert_eq!(
                        compare_shadow_key(None, Some(key(1)), None),
                        CombatShadowReason::LegacyOnly
                    );
                    assert_eq!(
                        compare_shadow_key(Some(key(1)), Some(key(1)), None),
                        CombatShadowReason::Match
                    );
                }
            }
        }
        use shadow::{aim_mouse, build_combat_frame, silent_status};

        impl UniversalEngine {
            #[allow(clippy::too_many_arguments)]
            pub(crate) fn update(
                &mut self,
                players: &std::sync::Arc<[PlayerData]>,
                world_generation: u64,
                world_updated_at_ms: u64,
                local_position: Vec3,
                local_root_address: usize,
                matrix: Mat4,
                bounds: WindowBounds,
                crosshair: Vec2,
                process: &TargetProcess,
                camera: Option<CameraAccess<'_>>,
                camera_position: Option<Vec3>,
                settings: &UniversalSettings,
                settings_revision: u64,
                activity: UniversalActivity,
                input_allowed: bool,
                authenticated: bool,
                focused: bool,
                menu_open: bool,
                ping_ms: Option<f32>,
                ping_sampled_at: Option<Instant>,
                visibility: VisibilityStatus,
                intent_max_age: Duration,
                render_interval: Duration,
                control_interval: Duration,
                now: Instant,
            ) {
                let memory_allowed =
                    input_allowed && authenticated && focused && !menu_open && process.can_write();
                let session_allowed = input_allowed
                    && authenticated
                    && focused
                    && !menu_open
                    && process.can_write()
                    && !activity.combat_busy()
                    && !activity.session_input_blocked;
                let session_released =
                    session_allowed || self.session_tools.stop(&mut self.input).is_ok();
                let input_allowed = input_allowed && session_released && world_generation != 0;
                let district_input_allowed = activity.district_aim.is_some()
                    && input_allowed
                    && authenticated
                    && focused
                    && !menu_open;
                let district_control_allowed = district_input_allowed
                    && !activity.camera_input_blocked
                    && !self.input.camera_busy()
                    && !self.session_tools.macro_busy();
                let mouse_control_allowed = activity.district_aim.is_none()
                    && activity.aimbot
                    && settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2
                    && settings.combat_v2.aimbot.output.mode
                        == UniversalCombatOutputMode::MouseRelative
                    && input_allowed
                    && authenticated
                    && focused
                    && !menu_open
                    && !activity.camera_input_blocked
                    && !self.input.camera_busy()
                    && !self.session_tools.macro_busy();
                crate::platform::raw_input::request_aim(
                    (mouse_control_allowed
                        || district_control_allowed && self.district_aim.needed())
                    .then_some(process.hwnd.0 as usize),
                );
                if !activity.district_silent
                    || !activity.silent_aim
                    || !input_allowed
                    || !authenticated
                    || !focused
                    || menu_open
                {
                    self.district_silent.clear();
                }
                let __input_lost = self.state.input_allowed && !input_allowed;
                let __restore_error = (self.silent_restore_blocked || self.dispatcher_v2.blocked())
                    .then(|| self.state.silent_aim_restore_error.clone())
                    .flatten();
                self.observed_at_ms = unix_ms();
                self.part_sequence = self.part_sequence.wrapping_add(1).max(1);
                self.hitbox_extender.update(
                    process,
                    players,
                    &settings.player_mods.hitbox_extender,
                    now,
                );
                self.timer.update(
                    process,
                    &settings.player_mods.timer,
                    activity.timer,
                    memory_allowed,
                    now,
                );
                self.desync.update(
                    process,
                    local_root_address,
                    local_position,
                    &settings.player_mods.desync,
                    activity.desync,
                    memory_allowed,
                    now,
                );
                self.target_hovering.update(
                    process,
                    local_root_address,
                    local_position,
                    players,
                    matrix,
                    bounds,
                    crosshair,
                    &settings.player_mods.target_hovering,
                    activity.target_hovering,
                    input_allowed,
                    now,
                );
                let backtracked_players = self.backtrack.update(
                    players,
                    local_position,
                    &settings.player_mods.backtrack,
                    activity.backtrack,
                    now,
                );
                let combat_players_arc = backtracked_players.as_ref().unwrap_or(players);
                let combat_players = combat_players_arc.as_ref();

                self.resolver.sample(combat_players);
                let resolved_players = (settings.aimbot.resolver || settings.silent_aim.resolver)
                    .then(|| self.resolver.resolved_players(combat_players));
                let aimbot_players = if settings.aimbot.resolver {
                    resolved_players.as_deref().unwrap_or(combat_players)
                } else {
                    combat_players
                };
                let silent_players = if settings.silent_aim.resolver {
                    resolved_players.as_deref().unwrap_or(combat_players)
                } else {
                    combat_players
                };
                self.state = UniversalStateDto {
                    active: activity.aimbot
                        || activity.anti_afk
                        || activity.auto_clicker
                        || activity.silent_aim
                        || activity.triggerbot
                        || settings.utilities.damage_reticles_enabled
                        || settings.player_mods.hitbox_extender.enabled
                        || settings.player_mods.backtrack.binding.enabled
                        || settings.player_mods.target_hovering.binding.enabled
                        || settings.player_mods.desync.binding.enabled
                        || settings.player_mods.timer.binding.enabled
                        || settings.esp.enabled,
                    input_allowed,
                    click_tp: self.click_tp_state.clone(),
                    hitbox_extender: self.hitbox_extender.state.clone(),
                    backtrack: self.backtrack.state.clone(),
                    target_hovering: self.target_hovering.state.clone(),
                    desync: self.desync.state.clone(),
                    timer: self.timer.state.clone(),
                    wallcheck_supported: visibility.capability == VisibilityCapability::Ready,
                    visibility_capability: visibility.capability,
                    visibility_generation: visibility.generation,
                    visibility_age_ms: visibility.age_ms,
                    viewport_generation: self
                        .last_viewport
                        .map(|viewport| viewport.generation)
                        .unwrap_or_default(),
                    viewport_age_ms: self.last_viewport.map(|viewport| {
                        now.saturating_duration_since(viewport.captured_at)
                            .as_millis()
                            .min(u64::MAX as u128) as u64
                    }),
                    viewport_anchor_mode: self
                        .last_viewport
                        .map(|viewport| viewport.anchor_mode)
                        .unwrap_or_default(),
                    viewport_sample: self.last_viewport.map(|viewport| ViewportSampleDto {
                        generation: viewport.generation,
                        age_ms: now
                            .saturating_duration_since(viewport.captured_at)
                            .as_millis()
                            .min(u64::MAX as u128) as u64,
                        x: viewport.bounds.x,
                        y: viewport.bounds.y,
                        width: viewport.bounds.width,
                        height: viewport.bounds.height,
                        anchor: viewport.anchor,
                        cursor: viewport.cursor,
                        anchor_mode: viewport.anchor_mode,
                    }),
                    world_snapshot: WorldSnapshotDto {
                        generation: world_generation,
                        sampled_at_ms: world_updated_at_ms,
                        age_ms: self.observed_at_ms.saturating_sub(world_updated_at_ms),
                        player_count: players.len(),
                    },
                    combat_v2_mode: settings.combat_v2.runtime_mode,
                    aimbot_active: activity.aimbot,
                    silent_aim_active: activity.silent_aim,
                    silent_aim_restore_error: __restore_error,
                    triggerbot_active: activity.triggerbot,
                    esp_status: if settings.esp.enabled {
                        "ready".to_string()
                    } else {
                        "disabled".to_string()
                    },
                    updated_at_ms: self.observed_at_ms,
                    ..Default::default()
                };
                self.damage_reticles.update(
                    players,
                    settings.utilities.damage_reticles_enabled,
                    now,
                );
                self.combat_mode_transition
                    .apply(settings.combat_v2.runtime_mode, &mut self.state);
                let v2_active = activity.aimbot || activity.triggerbot || activity.silent_aim;
                if v2_active && !self.v2_was_active {
                    self.v2_activation_epoch = self.v2_activation_epoch.wrapping_add(1).max(1);
                } else if !v2_active && self.v2_was_active {
                    self.targeting_v2.reset(ResetReason::ActivationReleased);
                }
                self.v2_was_active = v2_active;
                let mut hook_ready = false;
                let mut hook_error = None;
                let physical_events =
                    if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2 {
                        let hook_armed = activity.silent_aim
                            && !activity.district_silent
                            && input_allowed
                            && authenticated
                            && focused
                            && !menu_open
                            && camera.is_some()
                            && process.can_write()
                            && self.dispatcher_v2.input_idle();
                        hook_ready = arm_mouse_hook(process.hwnd, hook_armed);
                        let events = std::iter::from_fn(next_mouse_event)
                            .map(|event| match event {
                                PhysicalMouseEvent::Down => PhysicalButtonEvent::Down,
                                PhysicalMouseEvent::Up => PhysicalButtonEvent::Up,
                            })
                            .collect::<Vec<_>>();
                        hook_error = take_hook_error();
                        if hook_error.is_some() {
                            arm_mouse_hook(process.hwnd, false);
                            self.input.release_mouse();
                        }
                        std::sync::Arc::<[PhysicalButtonEvent]>::from(events)
                    } else {
                        std::sync::Arc::from([])
                    };
                let v2_evaluation = (settings.combat_v2.runtime_mode
                    != UniversalCombatRuntimeMode::Legacy)
                    .then(|| {
                        let aim_mouse = aim_mouse(
                            &mut self.physical_aim,
                            crate::platform::raw_input::aim_motion(),
                        );
                        let mut frame = build_combat_frame(
                            self.started,
                            self.part_sequence,
                            settings_revision,
                            combat_players_arc,
                            world_generation,
                            world_updated_at_ms,
                            local_position,
                            matrix,
                            bounds,
                            crosshair,
                            self.last_viewport.and_then(|viewport| viewport.cursor),
                            process,
                            camera,
                            camera_position,
                            self.last_viewport.map(|viewport| viewport.generation),
                            self.last_viewport.map(|viewport| viewport.anchor_mode),
                            self.last_viewport.map(|viewport| viewport.captured_at),
                            ping_ms,
                            ping_sampled_at,
                            visibility,
                            render_interval,
                            control_interval,
                            aim_mouse,
                            self.dispatcher_v2.physical_mouse_down(),
                            physical_events,
                            now,
                        );
                        frame.target_allowed = if activity.district_silent {
                            Some(crate::games::violence_district::player_role::can_act)
                        } else {
                            None
                        };
                        frame.screen_targets_only =
                            activity.district_aim.is_some() && !activity.silent_aim;
                        let mut decision = self.targeting_v2.evaluate(
                            &frame,
                            &settings.combat_v2,
                            ActivationState {
                                focused,
                                authenticated,
                                input_allowed: input_allowed
                                    && hook_error.is_none()
                                    && (activity.district_aim.is_none()
                                        || activity.silent_aim
                                        || district_control_allowed),
                                menu_open,
                                aimbot_active: activity.aimbot,
                                trigger_active: activity.triggerbot,
                                silent_active: activity.silent_aim,
                                activation_epoch: self.v2_activation_epoch,
                            },
                        );
                        if activity.district_aim.is_some() {
                            let physical = crate::platform::raw_input::aim_motion();
                            let weapon = if district_control_allowed && self.district_aim.needed() {
                                self.district_aim.weapon(
                                    process,
                                    &frame,
                                    &decision,
                                    physical,
                                    now,
                                    self.observed_at_ms,
                                )
                            } else {
                                Err("Aim input is paused".to_string())
                            };
                            if self.district_aim.prepare(
                                &mut frame,
                                &mut decision,
                                weapon.as_ref().copied().map_err(String::as_str),
                                physical,
                                activity.district_aim_key,
                                district_input_allowed,
                                now,
                                self.observed_at_ms,
                            ) {
                                self.dispatcher_v2.clear_pointer();
                            }
                        }
                        (frame, decision)
                    });
                if let Some((_, decision)) = &v2_evaluation {
                    self.state.combat_v2_drop_reason = decision.drop_reason;
                    self.state.combat_v2_telemetry = Some(decision.telemetry.clone());
                }
                if let Some((frame, _)) = &v2_evaluation {
                    self.state.combat_v2_capabilities = frame.capabilities;
                }
                self.combat_frame_v2 = v2_evaluation.as_ref().map(|(frame, _)| frame.clone());
                let use_legacy = settings.combat_v2.runtime_mode != UniversalCombatRuntimeMode::V2;
                if use_legacy || v2_evaluation.is_none() {
                    self.district_silent.clear();
                    self.district_aim.clear();
                    self.physical_aim = None;
                    crate::platform::raw_input::request_aim(None);
                }
                if use_legacy {
                    self.update_aimbot(
                        aimbot_players,
                        local_position,
                        matrix,
                        bounds,
                        crosshair,
                        Some(process),
                        camera,
                        &settings.aimbot,
                        activity.aimbot,
                        activity.aimbot_prediction,
                        activity.aimbot_shake,
                        input_allowed,
                        intent_max_age,
                        now,
                        self.part_sequence,
                    );
                    self.update_silent_aim(
                        silent_players,
                        local_position,
                        matrix,
                        bounds,
                        crosshair,
                        Some(process),
                        camera,
                        &settings.silent_aim,
                        activity.silent_aim,
                        activity.silent_aim_prediction,
                        input_allowed,
                        __input_lost,
                        intent_max_age,
                        now,
                        self.part_sequence ^ 0x5A5A_5A5A_5A5A_5A5A,
                    );
                    self.update_triggerbot(
                        combat_players,
                        local_position,
                        matrix,
                        bounds,
                        crosshair,
                        Some(process),
                        &settings.triggerbot,
                        activity.triggerbot,
                        activity.triggerbot_prediction,
                        input_allowed,
                        __input_lost,
                        intent_max_age,
                        now,
                        self.part_sequence ^ 0xA5A5_A5A5_A5A5_A5A5,
                    );
                } else if let Some((frame, decision)) = &v2_evaluation {
                    let mut backend = RuntimeDispatchBackend {
                        process,
                        input: &mut self.input,
                        settings_revision,
                        started: self.started,
                    };
                    let mut receipt = if activity.district_silent && activity.silent_aim {
                        self.district_silent.update(
                            process,
                            frame,
                            decision,
                            Instant::now().saturating_duration_since(self.started),
                        )
                    } else {
                        self.dispatcher_v2.dispatch(
                            decision,
                            frame,
                            &settings.combat_v2,
                            &mut backend,
                        )
                    };
                    if activity.district_aim.is_some() {
                        self.district_aim.dispatched(&receipt);
                    }
                    if let Some(error) = hook_error {
                        receipt.error = Some(match receipt.error.take() {
                            Some(previous) => format!("{previous}; {error}"),
                            None => error,
                        });
                    }
                    self.targeting_v2.record_dispatch(
                        decision,
                        receipt.owner,
                        receipt.applied,
                        receipt.dispatch_ms,
                    );
                    if let Some(telemetry) = self.state.combat_v2_telemetry.as_mut() {
                        telemetry.dispatch_owner = receipt.owner;
                        telemetry.dispatch_applied = receipt.applied;
                        telemetry.dispatch_error.clone_from(&receipt.error);
                        telemetry.dispatched_output = (receipt.applied
                            && matches!(
                                receipt.owner,
                                Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
                            ))
                        .then(|| decision.aim.map(|aim| aim.output))
                        .flatten();
                        telemetry.trigger_phase = activity
                            .triggerbot
                            .then_some(self.targeting_v2.trigger_phase());
                    }
                    self.state.aimbot_target = decision
                        .aim
                        .and_then(|aim| v2_target_name(&frame.players, aim.key));
                    self.state.aimbot_target_bone = decision.aim.map(|aim| aim.part);
                    self.state.aimbot_screen_distance = decision
                        .aim
                        .map(|aim| screen_distance(frame.anchor, aim.screen_point));
                    self.state.aimbot_prediction_point = decision.aim.map(|aim| aim.screen_point);
                    self.state.silent_aim_target = decision
                        .silent
                        .and_then(|silent| v2_target_name(&frame.players, silent.key));
                    self.silent_target = decision.silent.map(|silent| silent.key);
                    self.state.triggerbot_target = decision
                        .trigger
                        .and_then(|trigger| v2_target_name(&frame.players, trigger.key));
                    self.state.triggerbot_prediction_point = decision
                        .trigger
                        .and_then(|_| decision.telemetry.predicted_screen_point);
                    let pointer_owner = matches!(
                        receipt.owner,
                        Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
                    );
                    self.state.aimbot_input_result = pointer_owner.then(|| {
                        receipt.error.clone().unwrap_or_else(|| {
                            if receipt.applied {
                                "dispatched".to_string()
                            } else {
                                "aligned".to_string()
                            }
                        })
                    });
                    self.state.aimbot_status = if receipt.error.is_some() && pointer_owner {
                        "dispatch_error"
                    } else if receipt.applied && pointer_owner {
                        "dispatched"
                    } else if decision.aim.is_some() && pointer_owner {
                        "aligned"
                    } else if decision.aim.is_some() {
                        "suppressed_by_arbiter"
                    } else {
                        "no_target"
                    }
                    .to_string();
                    self.state.silent_aim_status = if activity.district_silent
                        && decision.drop_reason.is_none()
                        && decision.silent.is_some()
                    {
                        self.district_silent.status().to_string()
                    } else {
                        silent_status(
                            activity.silent_aim,
                            hook_ready || activity.district_silent,
                            decision,
                            &receipt,
                        )
                        .to_string()
                    };
                    self.state.silent_aim_transaction_phase =
                        format!("{:?}", receipt.silent_phase).to_lowercase();
                    self.state.silent_aim_input_replayed = receipt.physical_replayed;
                    self.state.silent_aim_part_redirected =
                        receipt.silent_redirected && !activity.district_silent;
                    self.state.silent_aim_restored = receipt.silent_restored;
                    if receipt.error.is_some() || !receipt.blocked {
                        self.state.silent_aim_restore_error = receipt.error.clone();
                    }
                    self.state.silent_aim_redirect_point =
                        decision.silent.map(|silent| silent.world_point);
                    self.state.triggerbot_status = if receipt.error.is_some()
                        && receipt.owner == Some(CombatInputOwner::Trigger)
                    {
                        "dispatch_error"
                    } else if receipt.applied && receipt.owner == Some(CombatInputOwner::Trigger) {
                        "dispatched"
                    } else if activity.triggerbot {
                        "armed"
                    } else {
                        "disabled"
                    }
                    .to_string();
                    self.state.triggerbot_roll = decision.trigger.map(|trigger| trigger.roll);
                    self.state.triggerbot_input_result = receipt
                        .error
                        .clone()
                        .or_else(|| receipt.applied.then(|| "dispatched".to_string()));
                    self.state.combat_v2_dispatch = Some(receipt);
                }
                self.session_tools.update(
                    &mut self.input,
                    &settings.utilities,
                    activity.anti_afk,
                    activity.auto_clicker,
                    session_allowed
                        && self.dispatcher_v2.input_idle()
                        && self.silent_transaction.is_none()
                        && !self.silent_restore_blocked,
                    process.hwnd.0 as usize,
                    now,
                );
                self.state.session_tools = self.session_tools.state.clone();
                self.state.combat_v2_shadow =
                    if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::Shadow {
                        v2_evaluation
                            .as_ref()
                            .map(|(frame, decision)| self.shadow_diff(frame.frame_id, decision))
                    } else {
                        None
                    };
                self.state.esp_players = count_esp_players(players, &settings.esp);
                if settings.esp.enabled && settings.esp.wallcheck && !self.state.wallcheck_supported
                {
                    self.state.esp_status = "wallcheck_unavailable".to_string();
                }
                let channel = if activity.aimbot {
                    Some("continuous_pointer")
                } else if activity.silent_aim || activity.triggerbot {
                    Some("discrete_action")
                } else {
                    None
                };
                self.state.control_intent = channel.map(|channel| ControlIntentDto {
                    generation: self.part_sequence,
                    channel: channel.to_string(),
                    viewport_generation: self.state.viewport_generation,
                    world_generation,
                    age_ms: Instant::now()
                        .saturating_duration_since(now)
                        .as_millis()
                        .min(u64::MAX as u128) as u64,
                    dropped: self.state.aimbot_status == "stale_or_unfocused"
                        || self.state.silent_aim_status == "stale_or_unfocused"
                        || self.state.triggerbot_status == "stale_or_unfocused",
                });
                self.state.district_aim = activity.district_aim.map(|_| self.district_aim.state());
                if let Some(aim) = self.state.district_aim.as_ref() {
                    self.state.aimbot_active = activity.district_aim.is_some_and(|settings| {
                        settings.mode != crate::settings::ViolenceDistrictAimMode::Off
                    });
                    self.state.aimbot_status.clone_from(&aim.status);
                }
            }
        }

        fn v2_target_name(players: &[PlayerData], key: PlayerKey) -> Option<String> {
            players
                .iter()
                .find(|player| player.key == key)
                .map(|player| player.name.clone())
        }

        fn physical_mouse_held_after(initial: bool, events: &VecDeque<PhysicalMouseEvent>) -> bool {
            events
                .iter()
                .fold(initial, |_, event| *event == PhysicalMouseEvent::Down)
        }

        impl UniversalEngine {
            pub(crate) fn with_auth(auth: AuthService) -> Self {
                Self {
                    input: WindowsInput::with_auth(auth),
                    ..Self::default()
                }
            }

            pub(crate) fn prepare_combat_mode(
                &mut self,
                requested: UniversalCombatRuntimeMode,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> Result<Option<UniversalStateDto>, String> {
                self.prepare_combat_mode_with_memory(
                    requested,
                    |engine, outgoing| engine.capture_combat_mode_events(outgoing),
                    |engine, outgoing| engine.restore_combat_memory(outgoing, players, process),
                    |engine, outgoing| engine.restore_combat_family(outgoing, players, process),
                )
            }

            #[cfg(test)]
            fn prepare_combat_mode_with(
                &mut self,
                requested: UniversalCombatRuntimeMode,
                capture: impl FnMut(&mut Self, UniversalCombatRuntimeMode) -> CombatModeCapture,
                restore: impl FnMut(&mut Self, UniversalCombatRuntimeMode) -> Result<(), String>,
            ) -> Result<Option<UniversalStateDto>, String> {
                self.prepare_combat_mode_with_memory(requested, capture, |_, _| Ok(()), restore)
            }

            fn prepare_combat_mode_with_memory(
                &mut self,
                requested: UniversalCombatRuntimeMode,
                mut capture: impl FnMut(&mut Self, UniversalCombatRuntimeMode) -> CombatModeCapture,
                mut restore_memory: impl FnMut(
                    &mut Self,
                    UniversalCombatRuntimeMode,
                ) -> Result<(), String>,
                mut restore: impl FnMut(&mut Self, UniversalCombatRuntimeMode) -> Result<(), String>,
            ) -> Result<Option<UniversalStateDto>, String> {
                let was_pending = self.combat_mode_transition.pending();
                let outgoing = match self.begin_combat_mode(requested) {
                    CombatModeStep::Ready => {
                        self.combat_mode_transition
                            .apply(requested, &mut self.state);
                        return Ok(None);
                    }
                    CombatModeStep::SameFamilyChanged => {
                        self.combat_mode_transition
                            .apply(requested, &mut self.state);
                        return Ok(None);
                    }
                    CombatModeStep::Cleanup(outgoing) => outgoing,
                };
                if !was_pending || self.combat_mode_waiting_for_physical_up {
                    match capture(self, outgoing) {
                        CombatModeCapture::Ready => {
                            self.combat_mode_waiting_for_physical_up = false;
                        }
                        CombatModeCapture::WaitingForPhysicalUp => {
                            self.combat_mode_waiting_for_physical_up = true;
                            let mut error = "waiting for the captured physical mouse release before switching combat mode"
                                .to_string();
                            if let Err(restore_error) = restore_memory(self, outgoing) {
                                error.push_str("; memory restore is still retrying: ");
                                error.push_str(&restore_error);
                            }
                            self.combat_mode_transition.fail(error);
                            self.combat_mode_transition
                                .apply(requested, &mut self.state);
                            self.state.updated_at_ms = unix_ms();
                            return Ok(Some(self.state.clone()));
                        }
                        CombatModeCapture::Fatal(error) => {
                            self.combat_mode_waiting_for_physical_up = false;
                            self.combat_mode_transition.fail(error.clone());
                            self.combat_mode_transition
                                .apply(requested, &mut self.state);
                            return Err(error);
                        }
                    }
                }
                match restore(self, outgoing) {
                    Ok(()) => {
                        self.reset_combat_family(outgoing);
                        self.combat_mode_transition.complete(requested);
                        self.combat_mode_transition
                            .apply(requested, &mut self.state);
                        Ok(None)
                    }
                    Err(error) => {
                        self.combat_mode_transition.fail(error);
                        self.combat_mode_transition
                            .apply(requested, &mut self.state);
                        self.state.updated_at_ms = unix_ms();
                        Ok(Some(self.state.clone()))
                    }
                }
            }

            fn begin_combat_mode(
                &mut self,
                requested: UniversalCombatRuntimeMode,
            ) -> CombatModeStep {
                let step = self.combat_mode_transition.begin(requested);
                if step == CombatModeStep::SameFamilyChanged {
                    self.reset_shadow_evaluation();
                }
                step
            }

            fn capture_combat_mode_events(
                &mut self,
                outgoing: UniversalCombatRuntimeMode,
            ) -> CombatModeCapture {
                crate::platform::raw_input::request_aim(None);
                let events = std::iter::from_fn(next_mouse_event).collect::<Vec<_>>();
                self.capture_combat_mode_events_with(
                    outgoing,
                    events,
                    take_hook_error(),
                    mouse_intercepting(),
                    disarm_mouse_hook,
                )
            }

            fn capture_combat_mode_events_with(
                &mut self,
                outgoing: UniversalCombatRuntimeMode,
                events: impl IntoIterator<Item = PhysicalMouseEvent>,
                hook_error: Option<String>,
                intercepting: bool,
                mut disarm: impl FnMut(),
            ) -> CombatModeCapture {
                if outgoing == UniversalCombatRuntimeMode::V2 {
                    self.combat_mode_events.extend(
                        self.dispatcher_v2
                            .take_transition_events()
                            .into_iter()
                            .map(|event| match event {
                                PhysicalButtonEvent::Down => PhysicalMouseEvent::Down,
                                PhysicalButtonEvent::Up => PhysicalMouseEvent::Up,
                            }),
                    );
                }
                self.combat_mode_events.extend(events);
                if let Some(error) = hook_error {
                    disarm();
                    self.combat_mode_events.clear();
                    return CombatModeCapture::Fatal(format!(
                        "mouse hook failed during combat mode transition: {error}"
                    ));
                }
                let physical_down =
                    physical_mouse_held_after(intercepting, &self.combat_mode_events);
                if outgoing != UniversalCombatRuntimeMode::V2 {
                    self.legacy_physical_down = physical_down;
                }
                if physical_down {
                    return CombatModeCapture::WaitingForPhysicalUp;
                }
                disarm();
                CombatModeCapture::Ready
            }

            fn replay_combat_mode_events(
                &mut self,
                owner: crate::platform::platform_input::PrimaryInputOwner,
            ) -> Result<(), String> {
                while let Some(event) = self.combat_mode_events.front().copied() {
                    let pressed = event == PhysicalMouseEvent::Down;
                    let receipt = match self
                        .input
                        .send_input(InputRequest::MouseButton { owner, pressed })?
                    {
                        InputDispatchReceipt::MouseButton(receipt) => receipt,
                        _ => return Err("input dispatcher returned the wrong receipt".to_string()),
                    };
                    let reconciled = if pressed {
                        match receipt.acquisition {
                            Some(crate::platform::platform_input::PrimaryAcquireOutcome::Busy(
                                claim,
                            )) if claim.owner == owner && self.input.owns_primary_claim(claim) => {
                                true
                            }
                            _ => false,
                        }
                    } else {
                        receipt.release
                            == Some(crate::platform::platform_input::PrimaryReleaseOutcome::Vacant)
                    };
                    if !receipt.applied && !reconciled {
                        return Err(format!(
                            "captured mouse event could not be reconciled: {receipt:?}"
                        ));
                    }
                    self.combat_mode_events.pop_front();
                    if owner == crate::platform::platform_input::PrimaryInputOwner::V2 {
                        self.dispatcher_v2.transition_event_applied(if pressed {
                            PhysicalButtonEvent::Down
                        } else {
                            PhysicalButtonEvent::Up
                        });
                    }
                }
                Ok(())
            }

            fn restore_combat_memory(
                &mut self,
                outgoing: UniversalCombatRuntimeMode,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> Result<(), String> {
                if outgoing != UniversalCombatRuntimeMode::V2 {
                    return self.restore_legacy_memory(players, process);
                }
                let mut backend = RuntimeDispatchBackend {
                    process,
                    input: &mut self.input,
                    settings_revision: 0,
                    started: self.started,
                };
                let receipt = self.dispatcher_v2.restore_memory(players, &mut backend);
                if let Some(error) = receipt.error {
                    return Err(error);
                }
                if receipt.blocked {
                    return Err("v2 silent memory restore is blocked".to_string());
                }
                Ok(())
            }

            fn restore_combat_family(
                &mut self,
                outgoing: UniversalCombatRuntimeMode,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> Result<(), String> {
                let owner = if outgoing == UniversalCombatRuntimeMode::V2 {
                    crate::platform::platform_input::PrimaryInputOwner::V2
                } else {
                    crate::platform::platform_input::PrimaryInputOwner::Legacy
                };
                if outgoing == UniversalCombatRuntimeMode::V2 {
                    let mut backend = RuntimeDispatchBackend {
                        process,
                        input: &mut self.input,
                        settings_revision: 0,
                        started: self.started,
                    };
                    let receipt = self.dispatcher_v2.emergency_restore(players, &mut backend);
                    if receipt.blocked {
                        return Err(receipt
                            .error
                            .unwrap_or_else(|| "v2 combat restore is blocked".to_string()));
                    }
                    if let Some(error) = receipt.error {
                        return Err(error);
                    }
                } else {
                    self.restore_legacy_memory(players, process)?;
                }
                self.replay_combat_mode_events(owner)?;
                match self.input.release_primary(owner) {
                    Ok(
                        crate::platform::platform_input::PrimaryReleaseOutcome::Released
                        | crate::platform::platform_input::PrimaryReleaseOutcome::Vacant
                        | crate::platform::platform_input::PrimaryReleaseOutcome::Foreign(_),
                    ) => Ok(()),
                    Ok(crate::platform::platform_input::PrimaryReleaseOutcome::Pending) => {
                        Err(self.input.primary_release_error(owner).unwrap_or_else(|| {
                            "primary mouse release is still pending".to_string()
                        }))
                    }
                    Ok(crate::platform::platform_input::PrimaryReleaseOutcome::Unowned) => {
                        Err("primary mouse ownership is inconsistent".to_string())
                    }
                    Err(error) => Err(error),
                }
            }

            fn reset_combat_family(&mut self, outgoing: UniversalCombatRuntimeMode) {
                if outgoing == UniversalCombatRuntimeMode::V2 {
                    self.district_silent.clear();
                    self.district_aim.clear();
                    self.targeting_v2.reset(ResetReason::InputLost);
                    self.dispatcher_v2.reset();
                    self.combat_frame_v2 = None;
                    self.v2_activation_epoch = 0;
                    self.v2_was_active = false;
                } else {
                    self.clear_aim_lock();
                    self.silent_target = None;
                    self.silent_transaction = None;
                    self.silent_restore_blocked = false;
                    self.reacquire_blocked = false;
                    self.trigger_target = None;
                    self.trigger_started = None;
                    self.trigger_fired = None;
                    self.last_click = None;
                    self.aimbot_backoff_until = None;
                    self.trigger_backoff_until = None;
                    self.mouse_remainder = Vec2::default();
                    self.last_aim_update = None;
                    self.shake_offset = Vec2::default();
                    self.legacy_physical_down = false;
                }
                self.combat_mode_events.clear();
                self.combat_mode_waiting_for_physical_up = false;
            }

            pub(super) fn reset_shadow_evaluation(&mut self) {
                self.targeting_v2.reset(ResetReason::Explicit);
                self.combat_frame_v2 = None;
                self.v2_activation_epoch = 0;
                self.v2_was_active = false;
                self.state.combat_v2_capabilities = CombatCapabilitiesDto::default();
                self.state.combat_v2_drop_reason = None;
                self.state.combat_v2_telemetry = None;
                self.state.combat_v2_dispatch = None;
                self.state.combat_v2_shadow = None;
            }

            pub fn clear_input(&mut self) {
                self.district_silent.clear();
                self.district_aim.clear();
                self.physical_aim = None;
                crate::platform::raw_input::request_aim(None);
                disarm_mouse_hook();
                while next_mouse_event().is_some() {}
                self.input.release_mouse();
                self.clear_aim_lock();
                self.silent_target = None;
                self.silent_transaction = None;
                self.silent_restore_blocked = false;
                self.reacquire_blocked = false;
                self.trigger_target = None;
                self.trigger_started = None;
                self.trigger_fired = None;
                self.last_click = None;
                self.aimbot_backoff_until = None;
                self.trigger_backoff_until = None;
                self.v2_activation_epoch = 0;
                self.v2_was_active = false;
                self.legacy_physical_down = false;
                self.mouse_remainder = Vec2::default();
                self.last_aim_update = None;
                self.shake_offset = Vec2::default();
                self.targeting_v2.reset(ResetReason::InputLost);
                self.dispatcher_v2.reset();
                self.combat_frame_v2 = None;
                self.backtrack.clear();
                self.target_hovering.clear();
                self.combat_mode_events.clear();
                self.combat_mode_waiting_for_physical_up = false;
                self.combat_mode_transition = CombatModeTransition::default();
                self.state = UniversalStateDto::default();
            }

            pub(crate) fn quiesce_input(&mut self, cancel_macro: bool) -> Result<(), String> {
                self.district_silent.clear();
                self.district_aim.clear();
                self.dispatcher_v2.clear_pointer();
                crate::platform::raw_input::request_aim(None);
                disarm_mouse_hook();
                if cancel_macro {
                    self.session_tools.stop_all(&mut self.input)?;
                } else {
                    self.session_tools.stop(&mut self.input)?;
                }
                self.input.quiesce()
            }

            pub(crate) fn emergency_restore_v2(
                &mut self,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> DispatchReceipt {
                let mut backend = RuntimeDispatchBackend {
                    process,
                    input: &mut self.input,
                    settings_revision: 0,
                    started: self.started,
                };
                let receipt = self.dispatcher_v2.emergency_restore(players, &mut backend);
                self.district_silent.clear();
                self.district_aim.clear();
                crate::platform::raw_input::request_aim(None);
                receipt
            }

            pub fn reset_profile(&mut self) {
                let auth = self.input.auth();
                self.clear_input();
                *self = Self::with_auth(auth);
            }
        }

        #[cfg(test)]
        mod transition_reset_tests {
            use std::cell::{Cell, RefCell};

            use super::*;

            #[test]
            fn legacy_shadow_change_only_discards_shadow_evaluation() {
                let mut engine = UniversalEngine::default();
                assert_eq!(
                    engine
                        .combat_mode_transition
                        .begin(UniversalCombatRuntimeMode::Legacy),
                    CombatModeStep::Ready
                );
                engine
                    .combat_mode_events
                    .push_back(PhysicalMouseEvent::Down);
                engine.trigger_target = Some(44);
                engine.last_click = Some(Instant::now());
                engine.v2_activation_epoch = 9;
                engine.v2_was_active = true;
                engine.state.combat_v2_capabilities = CombatCapabilitiesDto::all();
                engine.state.combat_v2_drop_reason = Some(CombatDropReason::NoTarget);
                engine.state.combat_v2_telemetry = Some(TargetingTelemetryDto {
                    frame_id: 7,
                    ..Default::default()
                });
                engine.state.combat_v2_dispatch = Some(DispatchReceipt {
                    applied: true,
                    ..Default::default()
                });
                engine.state.combat_v2_shadow = Some(CombatShadowDiffDto {
                    frame_id: 7,
                    ..Default::default()
                });

                assert_eq!(
                    engine.begin_combat_mode(UniversalCombatRuntimeMode::Shadow),
                    CombatModeStep::SameFamilyChanged
                );

                assert_eq!(
                    engine.combat_mode_events,
                    VecDeque::from([PhysicalMouseEvent::Down])
                );
                assert_eq!(engine.trigger_target, Some(44));
                assert!(engine.last_click.is_some());
                assert_eq!(engine.v2_activation_epoch, 0);
                assert!(!engine.v2_was_active);
                assert_eq!(
                    engine.state.combat_v2_capabilities,
                    CombatCapabilitiesDto::default()
                );
                assert_eq!(engine.state.combat_v2_drop_reason, None);
                assert_eq!(engine.state.combat_v2_telemetry, None);
                assert_eq!(engine.state.combat_v2_dispatch, None);
                assert_eq!(engine.state.combat_v2_shadow, None);
            }

            #[test]
            fn cross_family_cleanup_blocks_then_retries_before_committing_both_directions() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Legacy,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine.trigger_target = Some(44);
                engine.last_click = Some(Instant::now());
                engine.session_tools.state.macro_recorder.status = "playing".to_string();
                let operations = RefCell::new(Vec::new());
                let fail_once = Cell::new(true);

                let blocked = engine
                    .prepare_combat_mode_with(
                        UniversalCombatRuntimeMode::V2,
                        |engine, outgoing| {
                            operations.borrow_mut().push(("capture", outgoing));
                            engine
                                .combat_mode_events
                                .push_back(PhysicalMouseEvent::Down);
                            CombatModeCapture::Ready
                        },
                        |_, outgoing| {
                            operations.borrow_mut().push(("restore", outgoing));
                            if fail_once.replace(false) {
                                Err("legacy restore failed".to_string())
                            } else {
                                Ok(())
                            }
                        },
                    )
                    .expect("restore failure is a retryable blocked state")
                    .expect("failed cleanup must return a blocked state");

                assert_eq!(
                    operations.borrow().as_slice(),
                    &[
                        ("capture", UniversalCombatRuntimeMode::Legacy),
                        ("restore", UniversalCombatRuntimeMode::Legacy),
                    ]
                );
                assert_eq!(
                    blocked.requested_combat_mode,
                    UniversalCombatRuntimeMode::V2
                );
                assert_eq!(
                    blocked.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Legacy)
                );
                assert!(blocked.combat_mode_transition_pending);
                assert_eq!(
                    blocked.combat_mode_transition_error.as_deref(),
                    Some("legacy restore failed")
                );
                assert_eq!(engine.trigger_target, Some(44));
                assert!(engine.last_click.is_some());
                assert_eq!(engine.session_tools.state.macro_recorder.status, "playing");
                assert_eq!(
                    engine.combat_mode_events,
                    VecDeque::from([PhysicalMouseEvent::Down])
                );

                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::V2,
                            |_, _| panic!("pending cleanup must not capture twice"),
                            |_, outgoing| {
                                operations.borrow_mut().push(("restore", outgoing));
                                Ok(())
                            },
                        )
                        .expect("cleanup retry must not fail")
                        .is_none()
                );
                assert_eq!(
                    engine.state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::V2)
                );
                assert!(!engine.state.combat_mode_transition_pending);
                assert_eq!(engine.state.combat_mode_transition_error, None);
                assert_eq!(engine.trigger_target, None);
                assert_eq!(engine.last_click, None);
                assert!(engine.combat_mode_events.is_empty());
                assert_eq!(engine.session_tools.state.macro_recorder.status, "playing");

                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Shadow,
                            |_, outgoing| {
                                operations.borrow_mut().push(("capture", outgoing));
                                CombatModeCapture::Ready
                            },
                            |_, outgoing| {
                                operations.borrow_mut().push(("restore", outgoing));
                                Ok(())
                            },
                        )
                        .expect("reverse cleanup must not fail")
                        .is_none()
                );
                assert_eq!(
                    operations.borrow().as_slice(),
                    &[
                        ("capture", UniversalCombatRuntimeMode::Legacy),
                        ("restore", UniversalCombatRuntimeMode::Legacy),
                        ("restore", UniversalCombatRuntimeMode::Legacy),
                        ("capture", UniversalCombatRuntimeMode::V2),
                        ("restore", UniversalCombatRuntimeMode::V2),
                    ]
                );
                assert_eq!(
                    engine.state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Shadow)
                );
            }

            #[test]
            fn request_revert_still_finishes_the_started_cleanup_before_resuming() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Legacy,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                let captures = Cell::new(0);
                let restores = Cell::new(0);
                let blocked = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::V2,
                    |_, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        captures.set(captures.get() + 1);
                        CombatModeCapture::Ready
                    },
                    |_, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        restores.set(restores.get() + 1);
                        Err("restore failed".to_string())
                    },
                );
                assert!(
                    blocked
                        .expect("restore failure is a retryable blocked state")
                        .is_some()
                );

                let resumed = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::Legacy,
                    |_, _| panic!("pending cleanup must not capture twice"),
                    |_, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert!(resumed.expect("reverted cleanup must not fail").is_none());
                assert_eq!(captures.get(), 1);
                assert_eq!(restores.get(), 2);
                assert_eq!(
                    engine.state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Legacy)
                );
                assert!(!engine.state.combat_mode_transition_pending);
                assert_eq!(engine.state.combat_mode_transition_error, None);
            }

            #[test]
            fn cross_family_switch_waits_for_captured_physical_up_before_restore() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::V2,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine
                    .dispatcher_v2
                    .transition_event_applied(PhysicalButtonEvent::Down);
                let disarms = Cell::new(0);
                let restores = Cell::new(0);

                let blocked = engine
                    .prepare_combat_mode_with(
                        UniversalCombatRuntimeMode::Legacy,
                        |engine, outgoing| {
                            engine.capture_combat_mode_events_with(outgoing, [], None, true, || {
                                disarms.set(disarms.get() + 1);
                            })
                        },
                        |_, _| {
                            restores.set(restores.get() + 1);
                            Ok(())
                        },
                    )
                    .expect("physical hold is retryable")
                    .expect("a held physical button must block the transition");

                assert!(blocked.combat_mode_transition_pending);
                assert!(
                    blocked
                        .combat_mode_transition_error
                        .as_deref()
                        .is_some_and(|error| error.contains("physical mouse release"))
                );
                assert_eq!(disarms.get(), 0);
                assert_eq!(restores.get(), 0);
                assert!(engine.dispatcher_v2.physical_mouse_down());

                let resumed = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::Legacy,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(
                            outgoing,
                            [PhysicalMouseEvent::Up],
                            None,
                            false,
                            || disarms.set(disarms.get() + 1),
                        )
                    },
                    |engine, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::V2);
                        assert_eq!(
                            engine.combat_mode_events,
                            VecDeque::from([PhysicalMouseEvent::Up])
                        );
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert!(resumed.expect("captured up must resume cleanup").is_none());
                assert_eq!(disarms.get(), 1);
                assert_eq!(restores.get(), 1);
                assert!(engine.combat_mode_events.is_empty());
                assert!(!engine.combat_mode_waiting_for_physical_up);
                assert_eq!(
                    engine.state.applied_combat_mode,
                    Some(UniversalCombatRuntimeMode::Legacy)
                );
            }

            #[test]
            fn pending_physical_down_waits_for_raw_up_and_keeps_handoff_order() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::V2,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine
                    .dispatcher_v2
                    .queue_transition_event(PhysicalButtonEvent::Down);
                let disarms = Cell::new(0);
                let restores = Cell::new(0);

                let blocked = engine
                    .prepare_combat_mode_with(
                        UniversalCombatRuntimeMode::Legacy,
                        |engine, outgoing| {
                            engine.capture_combat_mode_events_with(
                                outgoing,
                                [],
                                None,
                                false,
                                || {
                                    disarms.set(disarms.get() + 1);
                                },
                            )
                        },
                        |_, _| {
                            restores.set(restores.get() + 1);
                            Ok(())
                        },
                    )
                    .expect("pending physical down is retryable")
                    .expect("pending physical down must block cleanup");

                assert!(blocked.combat_mode_transition_pending);
                assert_eq!(disarms.get(), 0);
                assert_eq!(restores.get(), 0);
                assert_eq!(
                    engine.combat_mode_events,
                    VecDeque::from([PhysicalMouseEvent::Down])
                );

                let resumed = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::Legacy,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(
                            outgoing,
                            [PhysicalMouseEvent::Up],
                            None,
                            false,
                            || disarms.set(disarms.get() + 1),
                        )
                    },
                    |engine, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::V2);
                        assert_eq!(
                            engine.combat_mode_events,
                            VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up,])
                        );
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert!(resumed.expect("raw up must resume cleanup").is_none());
                assert_eq!(disarms.get(), 1);
                assert_eq!(restores.get(), 1);
                assert!(engine.combat_mode_events.is_empty());
            }

            #[test]
            fn legacy_switch_waits_for_raw_up_after_an_applied_physical_down() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Legacy,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine.legacy_physical_down = true;
                let disarms = Cell::new(0);
                let restores = Cell::new(0);

                let blocked = engine
                    .prepare_combat_mode_with(
                        UniversalCombatRuntimeMode::V2,
                        |engine, outgoing| {
                            engine.capture_combat_mode_events_with(outgoing, [], None, true, || {
                                disarms.set(disarms.get() + 1)
                            })
                        },
                        |_, _| {
                            restores.set(restores.get() + 1);
                            Ok(())
                        },
                    )
                    .expect("physical hold is retryable")
                    .expect("a held physical button must block the transition");

                assert!(blocked.combat_mode_transition_pending);
                assert_eq!(disarms.get(), 0);
                assert_eq!(restores.get(), 0);

                let resumed = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::V2,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(
                            outgoing,
                            [PhysicalMouseEvent::Up],
                            None,
                            false,
                            || disarms.set(disarms.get() + 1),
                        )
                    },
                    |engine, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        assert_eq!(
                            engine.combat_mode_events,
                            VecDeque::from([PhysicalMouseEvent::Up])
                        );
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert!(resumed.expect("captured up must resume cleanup").is_none());
                assert_eq!(disarms.get(), 1);
                assert_eq!(restores.get(), 1);
                assert!(!engine.legacy_physical_down);
                assert!(engine.combat_mode_events.is_empty());
            }

            #[test]
            fn pending_legacy_down_keeps_raw_event_order_until_up() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Legacy,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );

                let blocked = engine
                    .prepare_combat_mode_with(
                        UniversalCombatRuntimeMode::V2,
                        |engine, outgoing| {
                            engine.capture_combat_mode_events_with(
                                outgoing,
                                [PhysicalMouseEvent::Down],
                                None,
                                false,
                                || panic!("pending physical down must keep the hook active"),
                            )
                        },
                        |_, _| panic!("pending physical down must not restore"),
                    )
                    .expect("pending physical down is retryable")
                    .expect("pending physical down must block cleanup");

                assert!(blocked.combat_mode_transition_pending);
                assert_eq!(
                    engine.combat_mode_events,
                    VecDeque::from([PhysicalMouseEvent::Down])
                );

                let resumed = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::V2,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(
                            outgoing,
                            [PhysicalMouseEvent::Up],
                            None,
                            false,
                            || {},
                        )
                    },
                    |engine, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        assert_eq!(
                            engine.combat_mode_events,
                            VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up])
                        );
                        Ok(())
                    },
                );

                assert!(resumed.expect("raw up must resume cleanup").is_none());
                assert!(engine.combat_mode_events.is_empty());
            }

            #[test]
            fn stale_applied_flags_do_not_wait_after_the_raw_up_was_consumed() {
                for outgoing in [
                    UniversalCombatRuntimeMode::Legacy,
                    UniversalCombatRuntimeMode::V2,
                ] {
                    let requested = if outgoing == UniversalCombatRuntimeMode::V2 {
                        UniversalCombatRuntimeMode::Legacy
                    } else {
                        UniversalCombatRuntimeMode::V2
                    };
                    let mut engine = UniversalEngine::default();
                    assert!(
                        engine
                            .prepare_combat_mode_with(
                                outgoing,
                                |_, _| panic!("initial mode must not capture"),
                                |_, _| panic!("initial mode must not restore"),
                            )
                            .expect("initial mode must not fail")
                            .is_none()
                    );
                    if outgoing == UniversalCombatRuntimeMode::V2 {
                        engine
                            .dispatcher_v2
                            .transition_event_applied(PhysicalButtonEvent::Down);
                    } else {
                        engine.legacy_physical_down = true;
                    }
                    let restores = Cell::new(0);

                    let switched = engine.prepare_combat_mode_with(
                        requested,
                        |engine, outgoing| {
                            engine.capture_combat_mode_events_with(outgoing, [], None, false, || {})
                        },
                        |_, restored| {
                            assert_eq!(restored, outgoing);
                            restores.set(restores.get() + 1);
                            Ok(())
                        },
                    );

                    assert!(
                        switched
                            .expect("stale applied state must not block")
                            .is_none()
                    );
                    assert_eq!(restores.get(), 1);
                }
            }

            #[test]
            fn automated_legacy_trigger_state_does_not_count_as_a_physical_hold() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::Legacy,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine.trigger_fired = Some(0x1234);
                let restores = Cell::new(0);

                let switched = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::V2,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(outgoing, [], None, false, || {})
                    },
                    |_, outgoing| {
                        assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert!(
                    switched
                        .expect("trigger state must not block cleanup")
                        .is_none()
                );
                assert_eq!(restores.get(), 1);
                assert!(engine.trigger_fired.is_none());
            }

            #[test]
            fn physical_hold_restores_redirected_memory_on_every_waiting_frame() {
                for outgoing in [
                    UniversalCombatRuntimeMode::Legacy,
                    UniversalCombatRuntimeMode::V2,
                ] {
                    let requested = if outgoing == UniversalCombatRuntimeMode::V2 {
                        UniversalCombatRuntimeMode::Legacy
                    } else {
                        UniversalCombatRuntimeMode::V2
                    };
                    let mut engine = UniversalEngine::default();
                    assert!(
                        engine
                            .prepare_combat_mode_with(
                                outgoing,
                                |_, _| panic!("initial mode must not capture"),
                                |_, _| panic!("initial mode must not restore"),
                            )
                            .expect("initial mode must not fail")
                            .is_none()
                    );
                    let captures = Cell::new(0);
                    let memory_restores = Cell::new(0);
                    let full_restores = Cell::new(0);

                    let first = engine
                        .prepare_combat_mode_with_memory(
                            requested,
                            |_, restored| {
                                assert_eq!(restored, outgoing);
                                captures.set(captures.get() + 1);
                                CombatModeCapture::WaitingForPhysicalUp
                            },
                            |_, restored| {
                                assert_eq!(restored, outgoing);
                                memory_restores.set(memory_restores.get() + 1);
                                Err("memory write failed".to_string())
                            },
                            |_, _| {
                                full_restores.set(full_restores.get() + 1);
                                Ok(())
                            },
                        )
                        .expect("physical hold is retryable")
                        .expect("physical hold must block cleanup");

                    assert!(
                        first
                            .combat_mode_transition_error
                            .as_deref()
                            .is_some_and(|error| error.contains("memory restore is still retrying"))
                    );
                    assert_eq!(memory_restores.get(), 1);
                    assert_eq!(full_restores.get(), 0);

                    let second = engine
                        .prepare_combat_mode_with_memory(
                            requested,
                            |_, restored| {
                                assert_eq!(restored, outgoing);
                                captures.set(captures.get() + 1);
                                CombatModeCapture::WaitingForPhysicalUp
                            },
                            |_, restored| {
                                assert_eq!(restored, outgoing);
                                memory_restores.set(memory_restores.get() + 1);
                                Ok(())
                            },
                            |_, _| {
                                full_restores.set(full_restores.get() + 1);
                                Ok(())
                            },
                        )
                        .expect("memory restore retry must stay recoverable")
                        .expect("physical hold must still block cleanup");

                    assert!(
                        second.combat_mode_transition_error.as_deref().is_some_and(
                            |error| !error.contains("memory restore is still retrying")
                        )
                    );
                    assert_eq!(memory_restores.get(), 2);
                    assert_eq!(full_restores.get(), 0);

                    let finished = engine.prepare_combat_mode_with_memory(
                        requested,
                        |_, restored| {
                            assert_eq!(restored, outgoing);
                            captures.set(captures.get() + 1);
                            CombatModeCapture::Ready
                        },
                        |_, _| panic!("ready capture goes directly to full cleanup"),
                        |_, restored| {
                            assert_eq!(restored, outgoing);
                            full_restores.set(full_restores.get() + 1);
                            Ok(())
                        },
                    );

                    assert!(finished.expect("full cleanup must succeed").is_none());
                    assert_eq!(captures.get(), 3);
                    assert_eq!(memory_restores.get(), 2);
                    assert_eq!(full_restores.get(), 1);
                }
            }

            #[test]
            fn hook_overflow_is_fatal_and_never_waits_forever_on_a_lost_up() {
                let mut engine = UniversalEngine::default();
                assert!(
                    engine
                        .prepare_combat_mode_with(
                            UniversalCombatRuntimeMode::V2,
                            |_, _| panic!("initial mode must not capture"),
                            |_, _| panic!("initial mode must not restore"),
                        )
                        .expect("initial mode must not fail")
                        .is_none()
                );
                engine
                    .dispatcher_v2
                    .queue_transition_event(PhysicalButtonEvent::Down);
                let disarms = Cell::new(0);
                let restores = Cell::new(0);

                let fatal = engine.prepare_combat_mode_with(
                    UniversalCombatRuntimeMode::Legacy,
                    |engine, outgoing| {
                        engine.capture_combat_mode_events_with(
                            outgoing,
                            [],
                            Some("physical mouse event queue overflowed".to_string()),
                            false,
                            || disarms.set(disarms.get() + 1),
                        )
                    },
                    |_, _| {
                        restores.set(restores.get() + 1);
                        Ok(())
                    },
                );

                assert_eq!(
                    fatal,
                    Err(
                        "mouse hook failed during combat mode transition: physical mouse event queue overflowed"
                            .to_string()
                    )
                );
                assert_eq!(disarms.get(), 1);
                assert_eq!(restores.get(), 0);
                assert!(engine.combat_mode_events.is_empty());
                assert!(!engine.combat_mode_waiting_for_physical_up);
            }

            #[test]
            fn captured_event_order_resolves_the_final_physical_state() {
                assert!(physical_mouse_held_after(true, &VecDeque::new()));
                assert!(!physical_mouse_held_after(false, &VecDeque::new()));
                assert!(!physical_mouse_held_after(
                    true,
                    &VecDeque::from([PhysicalMouseEvent::Up])
                ));
                assert!(physical_mouse_held_after(
                    false,
                    &VecDeque::from([PhysicalMouseEvent::Down])
                ));
                assert!(!physical_mouse_held_after(
                    false,
                    &VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up])
                ));
            }
        }
    }
    mod silent {
        use super::*;

        const __restore_retry_window: Duration = Duration::from_millis(25);
        const __restore_epsilon: f32 = 0.001;

        fn physical_replay_applied(
            pressed: bool,
            receipt: crate::platform::platform_input::MouseButtonReceipt,
            owns_busy_claim: bool,
        ) -> bool {
            if receipt.owner != crate::platform::platform_input::PrimaryInputOwner::Legacy
                || receipt.pressed != pressed
            {
                return false;
            }
            if receipt.applied {
                return true;
            }
            if pressed {
                return matches!(
                    receipt.acquisition,
                    Some(crate::platform::platform_input::PrimaryAcquireOutcome::Busy(claim))
                        if claim.owner
                            == crate::platform::platform_input::PrimaryInputOwner::Legacy
                                && owns_busy_claim
                );
            }
            receipt.release == Some(crate::platform::platform_input::PrimaryReleaseOutcome::Vacant)
        }

        #[derive(Clone)]
        pub(super) struct SilentTarget {
            pub(super) key: PlayerKey,
            pub(super) character_address: usize,
            pub(super) player_address: usize,
            pub(super) name: String,
            pub(super) part_address: usize,
            pub(super) predicted_world: Vec3,
            pub(super) screen_distance: f32,
        }
        #[derive(Clone, Copy)]
        pub(crate) struct SilentTransaction {
            pid: u32,
            process_token: u64,
            key: PlayerKey,
            character_address: usize,
            part_address: usize,
            primitive_address: usize,
            original_position: Vec3,
            redirect_position: Vec3,
            restore_at: Instant,
            retry_until: Instant,
            retries: u8,
        }

        impl UniversalEngine {
            pub(super) fn restore_legacy_memory(
                &mut self,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> Result<(), String> {
                let Some(transaction) = self.silent_transaction.take() else {
                    return if self.silent_restore_blocked {
                        Err(self
                            .state
                            .silent_aim_restore_error
                            .clone()
                            .unwrap_or_else(|| "silent restore is blocked".to_string()))
                    } else {
                        Ok(())
                    };
                };
                let identity_valid = process.pid == transaction.pid
                    && process.identity_token() == transaction.process_token
                    && silent_identity_matches(
                        players,
                        transaction.key,
                        transaction.character_address,
                        transaction.part_address,
                    );
                let mut restored = false;
                if identity_valid {
                    for _ in 0..3 {
                        restored = restore_position(process, &transaction);
                        if restored {
                            break;
                        }
                    }
                }
                if restored {
                    self.silent_restore_blocked = false;
                    self.state.silent_aim_restore_error = None;
                    self.state.silent_aim_restored = true;
                    self.state.silent_aim_transaction_phase = "restored".to_string();
                } else {
                    self.silent_restore_blocked = true;
                    self.state.silent_aim_status = if identity_valid {
                        "restore_error"
                    } else {
                        "restore_stale_generation"
                    }
                    .to_string();
                    self.state.silent_aim_restore_error = Some(if identity_valid {
                        "part restore failed during emergency release".to_string()
                    } else {
                        "restore skipped because the character generation changed".to_string()
                    });
                    self.silent_transaction = Some(transaction);
                }
                self.state
                    .silent_aim_restore_error
                    .clone()
                    .map_or(Ok(()), Err)
            }

            pub(crate) fn emergency_restore(
                &mut self,
                players: &[PlayerData],
                process: &TargetProcess,
            ) -> Result<(), String> {
                let result = self.restore_legacy_memory(players, process);
                self.input.release_mouse();
                disarm_mouse_hook();
                result
            }

            pub(super) fn replay_physical_events(
                &mut self,
                events: &[PhysicalMouseEvent],
                allow_presses: bool,
            ) {
                for event in events {
                    let pressed = *event == PhysicalMouseEvent::Down;
                    if pressed
                        && (!allow_presses
                            || self.silent_transaction.is_some()
                            || self.silent_restore_blocked)
                    {
                        continue;
                    }
                    self.replay_silent_button(pressed);
                }
            }

            pub(super) fn start_silent_transaction(
                &mut self,
                players: &[PlayerData],
                camera: CameraAccess<'_>,
                settings: &UniversalSilentAimSettings,
                selected: SilentTarget,
                now: Instant,
            ) {
                let valid = silent_identity_matches(
                    players,
                    selected.key,
                    selected.character_address,
                    selected.part_address,
                );
                if !valid || camera.process.pid == 0 || !camera.process.is_alive() {
                    self.replay_silent_button(true);
                    self.state.silent_aim_status = "stale_target".to_string();
                    return;
                }
                let result = (|| -> Result<SilentTransaction, String> {
                    let primitive = camera
                        .process
                        .read::<usize>(selected.part_address + offsets::base_part::__primitive)
                        .map_err(string_error)?;
                    if primitive == 0 {
                        return Err("selected part primitive is unavailable".to_string());
                    }
                    let original = camera
                        .process
                        .read::<Vec3>(primitive + offsets::primitive::__position)
                        .map_err(string_error)?;
                    if ![original.x, original.y, original.z]
                        .iter()
                        .all(|value| value.is_finite())
                    {
                        return Err("selected part position is invalid".to_string());
                    }
                    let camera_position = camera
                        .process
                        .read::<Vec3>(camera.address + offsets::camera::__position)
                        .map_err(string_error)?;
                    let rotation = camera
                        .process
                        .read::<Mat3>(camera.address + offsets::camera::__rotation)
                        .map_err(string_error)?;
                    let redirect =
                        redirect_point(camera_position, rotation, selected.predicted_world)
                            .ok_or_else(|| "camera forward ray is invalid".to_string())?;
                    let transaction = SilentTransaction {
                        pid: camera.process.pid,
                        process_token: camera.process.identity_token(),
                        key: selected.key,
                        character_address: selected.character_address,
                        part_address: selected.part_address,
                        primitive_address: primitive,
                        original_position: original,
                        redirect_position: redirect,
                        restore_at: now
                            + Duration::from_millis(u64::from(settings.redirect_hold_ms)),
                        retry_until: now + __restore_retry_window,
                        retries: 0,
                    };
                    self.silent_transaction = Some(transaction);
                    camera
                        .process
                        .write(primitive + offsets::primitive::__position, &redirect)
                        .map_err(string_error)?;
                    let written = camera
                        .process
                        .read::<Vec3>(primitive + offsets::primitive::__position)
                        .map_err(string_error)?;
                    if !written.distance(redirect).is_finite()
                        || written.distance(redirect) > __restore_epsilon
                    {
                        return Err("part redirect read-back did not match".to_string());
                    }
                    Ok(transaction)
                })();
                match result {
                    Ok(transaction) => {
                        self.state.silent_aim_part_redirected = true;
                        self.state.silent_aim_redirect_point = Some(transaction.redirect_position);
                        self.state.silent_aim_transaction_phase = "redirected".to_string();
                        self.silent_transaction = Some(transaction);
                        self.replay_silent_button(true);
                    }
                    Err(error) => {
                        self.state.silent_aim_status = "redirect_failed".to_string();
                        let cleanup = self
                            .silent_transaction
                            .is_some()
                            .then(|| self.emergency_restore(players, camera.process).err())
                            .flatten();
                        self.state.silent_aim_restore_error = Some(match cleanup {
                            Some(cleanup) => format!("{error}; {cleanup}"),
                            None => error,
                        });
                        if self.silent_restore_blocked {
                            self.input.release_mouse();
                            disarm_mouse_hook();
                        } else {
                            self.replay_silent_button(true);
                        }
                    }
                }
            }

            pub(super) fn replay_silent_button(&mut self, pressed: bool) {
                let result = self.input.send_input(InputRequest::MouseButton {
                    owner: crate::platform::platform_input::PrimaryInputOwner::Legacy,
                    pressed,
                });
                self.replay_silent_button_with(pressed, result);
            }

            fn replay_silent_button_with(
                &mut self,
                pressed: bool,
                result: Result<InputDispatchReceipt, String>,
            ) {
                self.legacy_physical_down = pressed;
                let receipt = match result {
                    Ok(InputDispatchReceipt::MouseButton(receipt)) => receipt,
                    Ok(_) => {
                        self.state.silent_aim_restore_error =
                            Some("input dispatcher returned the wrong receipt".to_string());
                        return;
                    }
                    Err(error) => {
                        self.state.silent_aim_restore_error = Some(error);
                        return;
                    }
                };
                let owns_busy_claim = match receipt.acquisition {
                    Some(crate::platform::platform_input::PrimaryAcquireOutcome::Busy(claim)) => {
                        self.input.owns_primary_claim(claim)
                    }
                    _ => false,
                };
                if !physical_replay_applied(pressed, receipt, owns_busy_claim) {
                    self.state.silent_aim_restore_error = Some(format!(
                        "physical mouse event could not be reconciled: {receipt:?}"
                    ));
                    return;
                }
                self.state.silent_aim_input_replayed = true;
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub(super) fn project_silent_target(
            player: &PlayerData,
            local_position: Vec3,
            matrix: Mat4,
            bounds: WindowBounds,
            center: Vec2,
            settings: &UniversalSilentAimSettings,
            require_fov: bool,
            seed: u64,
            observed_at_ms: u64,
        ) -> Option<SilentTarget> {
            if !allowed(
                player,
                local_position,
                settings.team_check,
                settings.render_bots,
                settings.range,
                settings.health_check,
                false,
            ) {
                return None;
            }
            let part = match settings.target_bone {
                UniversalAimPart::Random => {
                    let available = __aim_parts
                        .iter()
                        .filter_map(|part| fixed_part_entry(player, *part))
                        .collect::<Vec<_>>();
                    available
                        .get(random_part_index(seed, player.address, available.len())?)
                        .cloned()
                }
                UniversalAimPart::ClosestPart => __aim_parts
                    .iter()
                    .filter_map(|part| fixed_part_entry(player, *part))
                    .filter_map(|entry| {
                        let screen = world_to_screen(
                            entry.1,
                            matrix,
                            bounds.width as f32,
                            bounds.height as f32,
                        )?;
                        Some((entry, screen_distance(center, screen)))
                    })
                    .min_by(|left, right| left.1.total_cmp(&right.1))
                    .map(|entry| entry.0),
                part => fixed_part_entry(player, part),
            }?;
            if settings.wallcheck
                && !player
                    .part_visibility
                    .get(&part.0)
                    .copied()
                    .unwrap_or(false)
            {
                return None;
            }
            let predicted = predict_silent_position(
                part.1,
                player.root_velocity,
                settings,
                prediction_age_ms(player.updated_at_ms, observed_at_ms),
            );
            let screen =
                world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
            let distance = screen_distance(center, screen);
            if require_fov && distance > settings.fov {
                return None;
            }
            Some(SilentTarget {
                key: player.key,
                character_address: player.character_address,
                player_address: player.address,
                name: player.name.clone(),
                part_address: part.2,
                predicted_world: predicted,
                screen_distance: distance,
            })
        }

        pub(crate) fn redirect_point(position: Vec3, rotation: Mat3, target: Vec3) -> Option<Vec3> {
            let forward = normalize(Vec3 {
                x: -rotation.data[2],
                y: -rotation.data[5],
                z: -rotation.data[8],
            })?;
            let depth = position.distance(target);
            if !depth.is_finite() || depth <= f32::EPSILON {
                return None;
            }
            Some(Vec3 {
                x: position.x + forward.x * depth,
                y: position.y + forward.y * depth,
                z: position.z + forward.z * depth,
            })
        }

        pub(crate) fn silent_identity_matches(
            players: &[PlayerData],
            key: PlayerKey,
            character_address: usize,
            part_address: usize,
        ) -> bool {
            players.iter().any(|player| {
                player.key == key
                    && player.character_address == character_address
                    && player
                        .part_addresses
                        .values()
                        .any(|address| *address == part_address)
            })
        }

        pub(crate) fn restore_retry_allowed(retries: u8, now: Instant, deadline: Instant) -> bool {
            retries < 3 && now <= deadline
        }

        fn restore_position(process: &TargetProcess, transaction: &SilentTransaction) -> bool {
            if process
                .read::<usize>(transaction.part_address + offsets::base_part::__primitive)
                .ok()
                != Some(transaction.primitive_address)
            {
                return false;
            }
            let address = transaction.primitive_address + offsets::primitive::__position;
            crate::process::write_value(&process.cleanup(), address, &transaction.original_position)
                .and_then(|_| process.read::<Vec3>(address))
                .is_ok_and(|position| {
                    position.distance(transaction.original_position) <= __restore_epsilon
                })
        }

        impl UniversalEngine {
            pub(crate) fn restore_silent(
                &mut self,
                players: &[PlayerData],
                process: &TargetProcess,
                now: Instant,
            ) {
                if self.silent_restore_blocked {
                    return;
                }
                let Some(mut transaction) = self.silent_transaction.take() else {
                    return;
                };
                if now < transaction.restore_at {
                    self.silent_transaction = Some(transaction);
                    return;
                }
                let identity_valid = process.pid == transaction.pid
                    && process.identity_token() == transaction.process_token
                    && silent_identity_matches(
                        players,
                        transaction.key,
                        transaction.character_address,
                        transaction.part_address,
                    );
                if !identity_valid {
                    self.silent_transaction = Some(transaction);
                    self.silent_restore_blocked = true;
                    self.state.silent_aim_status = "restore_stale_generation".to_string();
                    self.state.silent_aim_restore_error = Some(
                        "restore skipped because the character generation changed".to_string(),
                    );
                    self.input.release_mouse();
                    return;
                }
                let restored = restore_position(process, &transaction);
                if restored {
                    self.silent_restore_blocked = false;
                    self.state.silent_aim_restore_error = None;
                    self.state.silent_aim_restored = true;
                    self.state.silent_aim_transaction_phase = "restored".to_string();
                    self.state.silent_aim_status = "armed".to_string();
                    return;
                }
                transaction.retries += 1;
                if restore_retry_allowed(transaction.retries, now, transaction.retry_until) {
                    transaction.restore_at = now;
                    self.silent_transaction = Some(transaction);
                    self.state.silent_aim_transaction_phase = "restore_retry".to_string();
                    return;
                }
                self.silent_restore_blocked = true;
                self.state.silent_aim_status = "restore_error".to_string();
                self.state.silent_aim_restore_error =
                    Some("part restore failed after three attempts".to_string());
                self.silent_transaction = Some(transaction);
                self.input.release_mouse();
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;
            use crate::platform::platform_input::{
                MouseButtonReceipt, PrimaryAcquireOutcome, PrimaryClaimToken, PrimaryInputOwner,
                PrimaryReleaseOutcome,
            };

            fn receipt(
                pressed: bool,
                applied: bool,
                acquisition: Option<PrimaryAcquireOutcome>,
                release: Option<PrimaryReleaseOutcome>,
            ) -> MouseButtonReceipt {
                MouseButtonReceipt {
                    owner: PrimaryInputOwner::Legacy,
                    pressed,
                    applied,
                    acquisition,
                    release,
                }
            }

            #[test]
            fn legacy_fallback_tracks_raw_down_and_next_frame_up_even_when_release_fails() {
                let mut engine = UniversalEngine::default();
                engine.replay_silent_button_with(
                    true,
                    Ok(InputDispatchReceipt::MouseButton(receipt(
                        true, true, None, None,
                    ))),
                );

                assert!(engine.legacy_physical_down);
                assert!(engine.state.silent_aim_input_replayed);

                engine.state.silent_aim_input_replayed = false;
                engine.replay_silent_button_with(false, Err("release queued".to_string()));

                assert!(!engine.legacy_physical_down);
                assert!(!engine.state.silent_aim_input_replayed);
                assert_eq!(
                    engine.state.silent_aim_restore_error.as_deref(),
                    Some("release queued")
                );
            }

            #[test]
            fn physical_replay_only_reconciles_an_exact_busy_down_or_vacant_up() {
                let legacy = PrimaryClaimToken {
                    owner: PrimaryInputOwner::Legacy,
                    generation: 7,
                };
                let foreign = PrimaryClaimToken {
                    owner: PrimaryInputOwner::V2,
                    generation: 8,
                };

                assert!(physical_replay_applied(
                    true,
                    receipt(true, false, Some(PrimaryAcquireOutcome::Busy(legacy)), None,),
                    true,
                ));
                assert!(!physical_replay_applied(
                    true,
                    receipt(true, false, Some(PrimaryAcquireOutcome::Busy(legacy)), None,),
                    false,
                ));
                assert!(!physical_replay_applied(
                    true,
                    receipt(
                        true,
                        false,
                        Some(PrimaryAcquireOutcome::Busy(foreign)),
                        None,
                    ),
                    true,
                ));
                assert!(physical_replay_applied(
                    false,
                    receipt(false, false, None, Some(PrimaryReleaseOutcome::Vacant),),
                    false,
                ));
            }
        }
    }
    mod silent_update {
        use super::silent::project_silent_target;
        use super::*;

        impl UniversalEngine {
            #[allow(clippy::too_many_arguments)]
            pub(crate) fn update_silent_aim(
                &mut self,
                players: &[PlayerData],
                local_position: Vec3,
                matrix: Mat4,
                bounds: WindowBounds,
                crosshair: Vec2,
                process: Option<&TargetProcess>,
                camera: Option<CameraAccess<'_>>,
                settings: &UniversalSilentAimSettings,
                active: bool,
                prediction_active: bool,
                input_allowed: bool,
                input_lost: bool,
                intent_max_age: Duration,
                now: Instant,
                part_seed: u64,
            ) {
                if input_lost {
                    if let Some(process) = process {
                        let _ = self.emergency_restore(players, process);
                    } else {
                        self.input.release_mouse();
                        disarm_mouse_hook();
                    }
                } else if !active {
                    if let Some(process) = process {
                        let _ = self.restore_legacy_memory(players, process);
                    } else {
                        self.input.release_mouse();
                        disarm_mouse_hook();
                    }
                }
                if let Some(camera) = camera {
                    self.restore_silent(players, camera.process, now);
                }
                let events = std::iter::from_fn(next_mouse_event).collect::<Vec<_>>();
                if let Some(error) = take_hook_error() {
                    self.input.release_mouse();
                    self.state.silent_aim_restore_error = Some(error);
                }
                if !active {
                    stop_mouse_hook();
                    self.replay_physical_events(
                        &events,
                        input_allowed && !input_lost && process.is_some(),
                    );
                    self.silent_target = None;
                    self.state.silent_aim_status = if self.silent_restore_blocked {
                        "restore_error"
                    } else {
                        "disabled"
                    }
                    .to_string();
                    self.state.silent_aim_transaction_phase =
                        if self.silent_transaction.is_some() {
                            "restoring"
                        } else {
                            "idle"
                        }
                        .to_string();
                    return;
                }
                if settings.wallcheck && !self.state.wallcheck_supported {
                    stop_mouse_hook();
                    self.replay_physical_events(&events, input_allowed);
                    self.silent_target = None;
                    self.state.silent_aim_status = "wallcheck_unavailable".to_string();
                    return;
                }
                let Some(camera) = camera else {
                    if let Some(process) = process {
                        let _ = self.restore_legacy_memory(players, process);
                        stop_mouse_hook();
                    } else {
                        self.input.release_mouse();
                        disarm_mouse_hook();
                    }
                    self.replay_physical_events(&events, input_allowed && process.is_some());
                    self.state.silent_aim_status = if self.silent_restore_blocked {
                        "restore_error"
                    } else {
                        "camera_unavailable"
                    }
                    .to_string();
                    return;
                };
                let mut effective = settings.clone();
                effective.prediction_enabled = prediction_active;
                let sticky = settings
                    .sticky_aim
                    .then_some(self.silent_target)
                    .flatten()
                    .and_then(|key| {
                        players
                            .iter()
                            .find(|player| player.key == key)
                            .and_then(|player| {
                                project_silent_target(
                                    player,
                                    local_position,
                                    matrix,
                                    bounds,
                                    crosshair,
                                    &effective,
                                    false,
                                    part_seed,
                                    self.observed_at_ms,
                                )
                            })
                    });
                let selected = sticky.or_else(|| {
                    players
                        .iter()
                        .filter_map(|player| {
                            project_silent_target(
                                player,
                                local_position,
                                matrix,
                                bounds,
                                crosshair,
                                &effective,
                                true,
                                part_seed,
                                self.observed_at_ms,
                            )
                        })
                        .min_by(|left, right| {
                            left.screen_distance
                                .total_cmp(&right.screen_distance)
                                .then_with(|| left.player_address.cmp(&right.player_address))
                        })
                });
                let Some(selected) = selected else {
                    stop_mouse_hook();
                    self.replay_physical_events(&events, input_allowed);
                    self.silent_target = None;
                    self.state.silent_aim_status = "no_target".to_string();
                    return;
                };

                self.silent_target = Some(selected.key);
                self.state.silent_aim_target = Some(selected.name.clone());
                self.state.silent_aim_redirect_point = Some(selected.predicted_world);
                if self.silent_restore_blocked {
                    disarm_mouse_hook();
                    self.replay_physical_events(&events, input_allowed);
                    self.state.silent_aim_status = "restore_error".to_string();
                    return;
                }
                let intent_ready = pointer_intent_ready(process, now, intent_max_age);
                let armed = input_allowed
                    && intent_ready
                    && camera.process.can_write()
                    && self.silent_transaction.is_none()
                    && camera.process.is_alive();
                let hook_ready = arm_mouse_hook(camera.process.hwnd, armed);
                self.state.silent_aim_status = if !input_allowed {
                    "input_blocked"
                } else if !intent_ready {
                    "stale_or_unfocused"
                } else if !camera.process.can_write() {
                    "write_unavailable"
                } else if !hook_ready {
                    "hook_starting"
                } else if self.silent_transaction.is_some() {
                    "redirecting"
                } else {
                    "armed"
                }
                .to_string();
                if self.state.silent_aim_transaction_phase.is_empty() {
                    self.state.silent_aim_transaction_phase =
                        if self.silent_transaction.is_some() {
                            "redirecting"
                        } else {
                            "idle"
                        }
                        .to_string();
                }

                for event in events {
                    match event {
                        PhysicalMouseEvent::Down => {
                            if !armed {
                                if input_allowed
                                    && self.silent_transaction.is_none()
                                    && !self.silent_restore_blocked
                                {
                                    self.replay_silent_button(true);
                                }
                            } else {
                                self.start_silent_transaction(
                                    players,
                                    camera,
                                    settings,
                                    selected.clone(),
                                    now,
                                );
                            }
                        }
                        PhysicalMouseEvent::Up => self.replay_silent_button(false),
                    }
                }
            }
        }
    }
    mod trigger {
        use super::*;

        impl UniversalEngine {
            #[allow(clippy::too_many_arguments)]
            pub(crate) fn update_triggerbot(
                &mut self,
                players: &[PlayerData],
                local_position: Vec3,
                matrix: Mat4,
                bounds: WindowBounds,
                crosshair: Vec2,
                process: Option<&TargetProcess>,
                settings: &UniversalTriggerbotSettings,
                active: bool,
                prediction_active: bool,
                input_allowed: bool,
                input_lost: bool,
                intent_max_age: Duration,
                now: Instant,
                part_seed: u64,
            ) {
                if input_lost {
                    self.input.release_mouse();
                    self.reset_trigger();
                }
                if !active {
                    self.reset_trigger();
                    self.state.triggerbot_status = "disabled".to_string();
                    return;
                }
                if settings.wallcheck && !self.state.wallcheck_supported {
                    self.reset_trigger();
                    self.state.triggerbot_status = "wallcheck_unavailable".to_string();
                    return;
                }

                let mut effective = settings.clone();
                effective.prediction_enabled = prediction_active;
                let selected = players
                    .iter()
                    .filter_map(|player| {
                        project_trigger_target(
                            player,
                            local_position,
                            matrix,
                            bounds,
                            &effective,
                            crosshair,
                            part_seed,
                            self.observed_at_ms,
                        )
                    })
                    .filter(|target| {
                        trigger_hitbox_contains(
                            target.player,
                            matrix,
                            bounds,
                            crosshair,
                            settings.hitbox_multiplier,
                            settings.threshold,
                        )
                    })
                    .min_by(|left, right| {
                        left.screen_distance
                            .total_cmp(&right.screen_distance)
                            .then_with(|| left.player.address.cmp(&right.player.address))
                    });
                let Some(selected) = selected else {
                    self.reset_trigger();
                    self.state.triggerbot_status = "armed".to_string();
                    return;
                };

                self.state.triggerbot_target = Some(selected.player.name.clone());
                self.state.triggerbot_prediction_point = Some(selected.predicted_screen);
                if self.trigger_target != Some(selected.player.address) {
                    self.trigger_target = Some(selected.player.address);
                    self.trigger_started = Some(now);
                    self.trigger_fired = None;
                }
                let started = self.trigger_started.get_or_insert(now);
                let elapsed = now.duration_since(*started);
                let delay = Duration::from_millis(u64::from(settings.delay_ms));
                if elapsed < delay {
                    self.state.triggerbot_status = "waiting".to_string();
                    self.state.triggerbot_pending_ms = Some((delay - elapsed).as_millis() as u64);
                    return;
                }
                if self.trigger_fired == Some(selected.player.address) {
                    self.state.triggerbot_status = "latched".to_string();
                    return;
                }
                if self
                    .last_click
                    .is_some_and(|last_click| now.duration_since(last_click) < __click_cooldown)
                {
                    self.state.triggerbot_status = "cooldown".to_string();
                    return;
                }
                if !input_allowed {
                    self.state.triggerbot_status = "input_blocked".to_string();
                    return;
                }
                if !pointer_intent_ready(process, now, intent_max_age) {
                    self.input.release_mouse();
                    self.state.triggerbot_status = "stale_or_unfocused".to_string();
                    self.state.triggerbot_input_result =
                        Some("discrete intent dropped before dispatch".to_string());
                    return;
                }
                if self.trigger_backoff_until.is_some_and(|until| now < until) {
                    self.state.triggerbot_status = "input_backoff".to_string();
                    return;
                }

                self.click_sequence = self.click_sequence.wrapping_add(1).max(1);
                let roll = hitchance_roll(self.click_sequence, selected.player.address);
                self.state.triggerbot_roll = Some(roll);
                if roll > settings.hitchance {
                    self.trigger_fired = Some(selected.player.address);
                    self.state.triggerbot_status = "hitchance_miss".to_string();
                    return;
                }
                match self.input.send_input(InputRequest::TimedClick {
                    owner: crate::platform::platform_input::PrimaryInputOwner::Legacy,
                    release_ms: settings.release_ms,
                }) {
                    Ok(InputDispatchReceipt::TimedClick(receipt)) if receipt.down_sent => {
                        self.trigger_fired = Some(selected.player.address);
                        self.trigger_backoff_until = None;
                        self.last_click = Some(now);
                        self.state.triggerbot_status = "fired".to_string();
                        self.state.triggerbot_input_result = Some(format!(
                            "mouse down {} dispatched; release scheduled in {} ms",
                            receipt.sequence, receipt.release_ms,
                        ));
                    }
                    Ok(InputDispatchReceipt::TimedClick(_)) => {
                        self.state.triggerbot_status = "mouse_latched".to_string();
                        self.state.triggerbot_input_result =
                            Some("previous mouse release is still pending".to_string());
                    }
                    Ok(_) => {
                        self.trigger_backoff_until = Some(now + __input_backoff);
                        self.state.triggerbot_status = "input_error".to_string();
                        self.state.triggerbot_input_result =
                            Some("input dispatcher returned the wrong receipt".to_string());
                    }
                    Err(error) => {
                        self.trigger_backoff_until = Some(now + __input_backoff);
                        self.state.triggerbot_status = "input_error".to_string();
                        self.state.triggerbot_input_result = Some(error);
                    }
                }
            }

            fn reset_trigger(&mut self) {
                self.trigger_target = None;
                self.trigger_started = None;
                self.trigger_fired = None;
            }
        }
    }

    #[cfg(test)]
    pub(in crate::games::universal::engine) use aim::{smooth_axis_factor, smooth_axis_factor_dt};
    pub(crate) use combat_control_types::CameraAccess;
    #[cfg(test)]
    pub use combat_control_types::CombatShadowDiffDto;
    pub use combat_control_types::{
        CombatShadowReason, ControlIntentDto, UniversalActivity, UniversalEngine,
        UniversalStateDto, ViewportSampleDto, WorldSnapshotDto,
    };
    pub(crate) use silent::SilentTransaction;
    #[cfg(test)]
    pub(in crate::games::universal::engine) use silent::{
        redirect_point, restore_retry_allowed, silent_identity_matches,
    };

    pub(super) fn pointer_intent_ready(
        process: Option<&TargetProcess>,
        created_at: Instant,
        max_age: Duration,
    ) -> bool {
        pointer_intent_fresh(created_at, max_age, Instant::now())
            && process.is_none_or(TargetProcess::should_show_overlay)
    }

    fn pointer_intent_fresh(created_at: Instant, max_age: Duration, observed_at: Instant) -> bool {
        observed_at.saturating_duration_since(created_at) <= max_age
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn continuous_pointer_intents_expire_after_two_display_frames() {
            let created_at = Instant::now();
            let frame = Duration::from_nanos(1_000_000_000 / 479);

            assert!(pointer_intent_fresh(
                created_at,
                frame.saturating_mul(2),
                created_at + frame.saturating_mul(2),
            ));
            assert!(!pointer_intent_fresh(
                created_at,
                frame.saturating_mul(2),
                created_at + frame.saturating_mul(3),
            ));
        }
    }
}
mod dispatch {
    use super::part_names;
    use super::*;
    use super::{
        AimDecision, CombatInputOwner, PhysicalButtonEvent, SilentDecision, TriggerAction,
        TriggerDecision, critical_spring_step, smooth_scalar,
    };
    use crate::settings::{
        UniversalCombatOutputMode, UniversalCombatSettingsV2, UniversalRedirectHoldMode,
        UniversalSmoothingMethod,
    };

    const __readback_epsilon: f32 = 0.001;
    const __restore_window: Duration = Duration::from_millis(25);
    const __initial_degrees_per_count: f32 = 0.15;
    const __max_initial_mouse_counts: f32 = 96.0;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum PrimaryMouseDispatch {
        Applied,
        Busy(Option<crate::platform::platform_input::PrimaryInputOwner>),
        Reconciled,
        Pending,
        Vacant,
        Foreign(crate::platform::platform_input::PrimaryInputOwner),
        Unowned,
    }

    pub(crate) trait CombatDispatchBackend {
        fn process_identity(&self) -> CombatProcessIdentity;
        fn settings_revision(&self) -> u64;
        fn now_qpc(&self) -> Duration;
        fn send_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String>;
        fn send_mouse_button(&mut self, pressed: bool) -> Result<PrimaryMouseDispatch, String>;
        fn primary_owner(&self) -> Option<crate::platform::platform_input::PrimaryInputOwner> {
            None
        }
        fn read_usize(&self, address: usize) -> Result<usize, String>;
        fn read_vec3(&self, address: usize) -> Result<Vec3, String>;
        fn write_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String>;
        fn restore_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {
            self.write_vec3(address, value)
        }
        fn read_mat3(&self, address: usize) -> Result<Mat3, String>;
        fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String>;
        fn restore_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {
            self.write_mat3(address, value)
        }
    }

    pub(crate) struct RuntimeDispatchBackend<'a> {
        pub(crate) process: &'a TargetProcess,
        pub(crate) input: &'a mut WindowsInput,
        pub(crate) settings_revision: u64,
        pub(crate) started: Instant,
    }

    impl CombatDispatchBackend for RuntimeDispatchBackend<'_> {
        fn process_identity(&self) -> CombatProcessIdentity {
            let generation = self.process.identity_token();
            CombatProcessIdentity {
                pid: self.process.pid,
                generation,
                image_identity: generation
                    ^ (self.process.module_base as u64).rotate_left(17)
                    ^ self.process.module_size as u64,
            }
        }

        fn settings_revision(&self) -> u64 {
            self.settings_revision
        }

        fn now_qpc(&self) -> Duration {
            Instant::now().saturating_duration_since(self.started)
        }

        fn send_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {
            match self.input.send_input(InputRequest::MoveMouse { x, y })? {
                InputDispatchReceipt::MouseMoved => Ok(()),
                _ => Err("input dispatcher returned the wrong mouse-move receipt".to_string()),
            }
        }

        fn send_mouse_button(&mut self, pressed: bool) -> Result<PrimaryMouseDispatch, String> {
            match self.input.send_input(InputRequest::MouseButton {
                owner: crate::platform::platform_input::PrimaryInputOwner::V2,
                pressed,
            })? {
                InputDispatchReceipt::MouseButton(receipt) if receipt.pressed == pressed => {
                    match (receipt.applied, receipt.acquisition, receipt.release) {
                        (true, _, _) => Ok(PrimaryMouseDispatch::Applied),
                        (
                            false,
                            Some(crate::platform::platform_input::PrimaryAcquireOutcome::Busy(
                                claim,
                            )),
                            _,
                        ) if claim.owner
                            == crate::platform::platform_input::PrimaryInputOwner::V2 =>
                        {
                            match self.input.release_primary(
                                crate::platform::platform_input::PrimaryInputOwner::V2,
                            ) {
                                Ok(
                                    crate::platform::platform_input::PrimaryReleaseOutcome::Released
                                    | crate::platform::platform_input::PrimaryReleaseOutcome::Vacant,
                                ) => Ok(PrimaryMouseDispatch::Reconciled),
                                Ok(
                                    crate::platform::platform_input::PrimaryReleaseOutcome::Pending,
                                ) => Ok(PrimaryMouseDispatch::Busy(Some(claim.owner))),
                                Ok(
                                    crate::platform::platform_input::PrimaryReleaseOutcome::Foreign(
                                        current,
                                    ),
                                ) => Ok(PrimaryMouseDispatch::Busy(Some(current.owner))),
                                Ok(
                                    crate::platform::platform_input::PrimaryReleaseOutcome::Unowned,
                                ) => Ok(PrimaryMouseDispatch::Unowned),
                                Err(error) => Err(format!(
                                    "stale v2 primary claim reconciliation failed: {error}"
                                )),
                            }
                        }
                        (
                            false,
                            Some(
                                crate::platform::platform_input::PrimaryAcquireOutcome::Busy(claim)
                                | crate::platform::platform_input::PrimaryAcquireOutcome::InFlight(
                                    claim,
                                ),
                            ),
                            _,
                        ) => Ok(PrimaryMouseDispatch::Busy(Some(claim.owner))),
                        (false, Some(_), _) => Ok(PrimaryMouseDispatch::Busy(None)),
                        (
                            false,
                            _,
                            Some(crate::platform::platform_input::PrimaryReleaseOutcome::Pending),
                        ) => Ok(PrimaryMouseDispatch::Pending),
                        (
                            false,
                            _,
                            Some(crate::platform::platform_input::PrimaryReleaseOutcome::Vacant),
                        ) => Ok(PrimaryMouseDispatch::Vacant),
                        (
                            false,
                            _,
                            Some(crate::platform::platform_input::PrimaryReleaseOutcome::Foreign(
                                claim,
                            )),
                        ) => Ok(PrimaryMouseDispatch::Foreign(claim.owner)),
                        (
                            false,
                            _,
                            Some(crate::platform::platform_input::PrimaryReleaseOutcome::Unowned),
                        ) => Ok(PrimaryMouseDispatch::Unowned),
                        _ => Err("primary mouse input returned an invalid receipt".to_string()),
                    }
                }
                _ => Err("input dispatcher returned the wrong mouse-button receipt".to_string()),
            }
        }

        fn primary_owner(&self) -> Option<crate::platform::platform_input::PrimaryInputOwner> {
            self.input.primary_owner()
        }

        fn read_usize(&self, address: usize) -> Result<usize, String> {
            self.process.read(address).map_err(string_error)
        }

        fn read_vec3(&self, address: usize) -> Result<Vec3, String> {
            self.process.read(address).map_err(string_error)
        }

        fn write_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {
            self.process.write(address, &value).map_err(string_error)
        }

        fn restore_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {
            crate::process::write_value(&self.process.cleanup(), address, &value)
                .map_err(string_error)
        }

        fn read_mat3(&self, address: usize) -> Result<Mat3, String> {
            self.process.read(address).map_err(string_error)
        }

        fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {
            self.process.write(address, &value).map_err(string_error)
        }

        fn restore_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {
            crate::process::write_value(&self.process.cleanup(), address, &value)
                .map_err(string_error)
        }
    }

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum SilentDispatchPhase {
        #[default]
        Armed,
        Redirected,
        ClickReplayed,
        Restoring,
        Restored,
        EmergencyRestore,
        Blocked,
    }

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct DispatchReceipt {
        pub applied: bool,
        pub owner: Option<CombatInputOwner>,
        pub dispatch_ms: f32,
        pub physical_replayed: bool,
        pub mouse_pressed: bool,
        pub silent_phase: SilentDispatchPhase,
        pub silent_redirected: bool,
        pub silent_restored: bool,
        pub blocked: bool,
        pub error: Option<String>,
    }

    #[derive(Clone, Copy, Debug)]
    struct MouseCalibrationSample {
        process: CombatProcessIdentity,
        settings_revision: u64,
        camera_address: usize,
        yaw_degrees: f32,
        pitch_degrees: f32,
        x_counts: i32,
        y_counts: i32,
        physical_sequence: Option<u64>,
    }

    #[derive(Clone, Copy, Debug)]
    struct SilentDispatchTransaction {
        process: CombatProcessIdentity,
        key: PlayerKey,
        character_address: usize,
        part_address: usize,
        primitive_address: usize,
        original_position: Vec3,
        redirect_position: Vec3,
        camera_address: usize,
        rotation_address: usize,
        original_rotation: Mat3,
        redirect_rotation: Mat3,
        camera_restored: bool,
        settings_revision: u64,
        restore_at: Duration,
        retry_until: Duration,
        retries: u8,
    }

    #[derive(Debug)]
    pub(crate) struct CombatDispatcher {
        process: Option<CombatProcessIdentity>,
        settings_revision: Option<u64>,
        camera_address: usize,
        viewport_anchor_mode: Option<ViewportAnchorMode>,
        sensitivity: f32,
        degrees_per_count: Vec2,
        calibration_ready: bool,
        calibration: Option<MouseCalibrationSample>,
        mouse_remainder: Vec2,
        mouse_spring_velocity: Vec2,
        last_mouse_rate: Vec2,
        camera_spring_velocity: f32,
        last_camera_rate: f32,
        last_camera_at: Option<Duration>,
        trigger_down: bool,
        physical_down: bool,
        release_pending: bool,
        last_event_frame: Option<u64>,
        pending_events: VecDeque<PhysicalButtonEvent>,
        silent: Option<SilentDispatchTransaction>,
        silent_roll_sequence: u64,
        silent_phase: SilentDispatchPhase,
        silent_blocked: bool,
    }

    impl Default for CombatDispatcher {
        fn default() -> Self {
            Self {
                process: None,
                settings_revision: None,
                camera_address: 0,
                viewport_anchor_mode: None,
                sensitivity: 1.0,
                degrees_per_count: Vec2 {
                    x: __initial_degrees_per_count,
                    y: __initial_degrees_per_count,
                },
                calibration_ready: false,
                calibration: None,
                mouse_remainder: Vec2::default(),
                mouse_spring_velocity: Vec2::default(),
                last_mouse_rate: Vec2::default(),
                camera_spring_velocity: 0.0,
                last_camera_rate: 0.0,
                last_camera_at: None,
                trigger_down: false,
                physical_down: false,
                release_pending: false,
                last_event_frame: None,
                pending_events: VecDeque::new(),
                silent: None,
                silent_roll_sequence: 0,
                silent_phase: SilentDispatchPhase::Armed,
                silent_blocked: false,
            }
        }
    }

    impl CombatDispatcher {
        pub(crate) fn input_idle(&self) -> bool {
            !self.trigger_down
                && !self.physical_down
                && !self.release_pending
                && !self.silent_blocked
                && self.silent.is_none()
                && self.pending_events.is_empty()
        }

        pub(crate) fn physical_mouse_down(&self) -> bool {
            self.physical_down
        }

        pub(crate) fn blocked(&self) -> bool {
            self.silent_blocked
        }

        pub(crate) fn take_transition_events(&mut self) -> VecDeque<PhysicalButtonEvent> {
            std::mem::take(&mut self.pending_events)
        }

        #[cfg(test)]
        pub(crate) fn queue_transition_event(&mut self, event: PhysicalButtonEvent) {
            self.pending_events.push_back(event);
        }

        pub(crate) fn transition_event_applied(&mut self, event: PhysicalButtonEvent) {
            self.physical_down = event == PhysicalButtonEvent::Down;
        }

        fn apply_primary_button(
            &mut self,
            pressed: bool,
            result: Result<PrimaryMouseDispatch, String>,
            receipt: &mut DispatchReceipt,
        ) -> bool {
            match result {
                Ok(PrimaryMouseDispatch::Applied) => {
                    if !pressed {
                        self.trigger_down = false;
                        self.physical_down = false;
                        self.release_pending = false;
                    }
                    receipt.applied = true;
                    receipt.mouse_pressed = pressed;
                    true
                }
                Ok(PrimaryMouseDispatch::Busy(owner)) if pressed => {
                    self.release_pending = false;
                    receipt.error = Some(match owner {
                        Some(owner) => format!("primary mouse input is busy under {owner:?}"),
                        None => "primary mouse input is busy".to_string(),
                    });
                    false
                }
                Ok(PrimaryMouseDispatch::Reconciled) if pressed => {
                    self.trigger_down = false;
                    self.physical_down = false;
                    self.release_pending = false;
                    receipt.error =
                        Some("stale v2 primary mouse claim was released for retry".to_string());
                    false
                }
                Ok(PrimaryMouseDispatch::Pending) if !pressed => {
                    self.release_pending = true;
                    receipt.error = Some("primary mouse release is still pending".to_string());
                    false
                }
                Ok(
                    PrimaryMouseDispatch::Vacant
                    | PrimaryMouseDispatch::Foreign(_)
                    | PrimaryMouseDispatch::Unowned,
                ) if !pressed => {
                    let mismatch = self.trigger_down || self.physical_down || self.release_pending;
                    self.trigger_down = false;
                    self.physical_down = false;
                    self.release_pending = false;
                    if mismatch {
                        self.pending_events.clear();
                        receipt.error = Some(
                            "v2 mouse state disagreed with the primary input claim".to_string(),
                        );
                    }
                    false
                }
                Ok(outcome) => {
                    receipt.error = Some(format!(
                        "primary mouse input returned an invalid {outcome:?} outcome"
                    ));
                    false
                }
                Err(error) => {
                    if !pressed {
                        self.release_pending = true;
                    }
                    receipt.error = Some(error);
                    false
                }
            }
        }

        pub(crate) fn reset(&mut self) {
            *self = Self::default();
        }

        pub(crate) fn emergency_restore(
            &mut self,
            players: &[PlayerData],
            backend: &mut impl CombatDispatchBackend,
        ) -> DispatchReceipt {
            let started = backend.now_qpc();
            let mut receipt = DispatchReceipt {
                owner: Some(CombatInputOwner::EmergencyRestore),
                silent_phase: SilentDispatchPhase::EmergencyRestore,
                ..Default::default()
            };
            self.restore_memory_into(players, backend, &mut receipt);
            if self.trigger_down
                || self.physical_down
                || self.release_pending
                || backend.primary_owner()
                    == Some(crate::platform::platform_input::PrimaryInputOwner::V2)
            {
                let previous = receipt.error.take();
                self.apply_primary_button(false, backend.send_mouse_button(false), &mut receipt);
                if let Some(previous) = previous {
                    receipt.error = Some(match receipt.error.take() {
                        Some(error) => format!("{previous}; {error}"),
                        None => previous,
                    });
                }
            }
            self.pending_events.clear();
            self.finish_receipt(receipt, started, backend)
        }

        pub(crate) fn restore_memory(
            &mut self,
            players: &[PlayerData],
            backend: &mut impl CombatDispatchBackend,
        ) -> DispatchReceipt {
            let started = backend.now_qpc();
            let mut receipt = DispatchReceipt {
                owner: Some(CombatInputOwner::EmergencyRestore),
                silent_phase: SilentDispatchPhase::EmergencyRestore,
                ..Default::default()
            };
            self.restore_memory_into(players, backend, &mut receipt);
            self.finish_receipt(receipt, started, backend)
        }

        fn restore_memory_into(
            &mut self,
            players: &[PlayerData],
            backend: &mut impl CombatDispatchBackend,
            receipt: &mut DispatchReceipt,
        ) {
            if let Some(mut transaction) = self.silent.take() {
                let valid = backend.process_identity() == transaction.process
                    && self.camera_address == transaction.camera_address
                    && player_slice_identity_matches(
                        players,
                        transaction.key,
                        transaction.character_address,
                        transaction.part_address,
                    );
                if valid {
                    let mut restored = false;
                    for _ in 0..3 {
                        if self.restore_once(backend, &mut transaction).is_ok() {
                            restored = true;
                            break;
                        }
                    }
                    if restored {
                        self.silent_blocked = false;
                        receipt.applied = true;
                        receipt.silent_restored = true;
                        receipt.silent_phase = SilentDispatchPhase::Restored;
                        self.silent_phase = SilentDispatchPhase::Restored;
                    } else {
                        self.silent = Some(transaction);
                        self.silent_blocked = true;
                        self.silent_phase = SilentDispatchPhase::Blocked;
                        receipt.blocked = true;
                        receipt.silent_phase = SilentDispatchPhase::Blocked;
                        receipt.error = Some("silent emergency restore failed".to_string());
                    }
                } else {
                    let camera_restored = backend.process_identity() == transaction.process
                        && self.camera_address == transaction.camera_address
                        && (0..3)
                            .any(|_| self.restore_camera_once(backend, &mut transaction).is_ok());
                    self.silent = Some(transaction);
                    self.silent_blocked = true;
                    self.silent_phase = SilentDispatchPhase::Blocked;
                    receipt.blocked = true;
                    receipt.silent_phase = SilentDispatchPhase::Blocked;
                    receipt.error = Some(if camera_restored {
                        "silent camera restored; primitive restore skipped for stale generation"
                            .to_string()
                    } else {
                        "silent emergency restore skipped for stale generation".to_string()
                    });
                }
            }
        }

        fn finish_receipt(
            &self,
            mut receipt: DispatchReceipt,
            started: Duration,
            backend: &impl CombatDispatchBackend,
        ) -> DispatchReceipt {
            receipt.dispatch_ms = backend.now_qpc().saturating_sub(started).as_secs_f32() * 1_000.0;
            receipt.blocked |= self.silent_blocked;
            if receipt.silent_phase == SilentDispatchPhase::Armed {
                receipt.silent_phase = self.silent_phase;
            }
            receipt
        }
    }

    mod combat_dispatch_apply {

        use super::*;

        impl CombatDispatcher {
            pub(crate) fn dispatch(
                &mut self,
                decision: &CombatDecision,
                frame: &CombatFrame,
                settings: &UniversalCombatSettingsV2,
                backend: &mut impl CombatDispatchBackend,
            ) -> DispatchReceipt {
                let started = backend.now_qpc();
                let process_changed = self.sync_context(frame, settings);
                let input_loss = matches!(
                    decision.drop_reason,
                    Some(
                        CombatDropReason::FocusLost
                            | CombatDropReason::AuthenticationLost
                            | CombatDropReason::InputBlocked
                            | CombatDropReason::MenuOpen
                            | CombatDropReason::InvalidProcess
                    )
                );
                if input_loss {
                    self.reset_output_tracking(self.sensitivity);
                }
                self.update_mouse_calibration(frame);
                self.queue_events(frame);
                if input_loss {
                    self.pending_events.clear();
                }
                let mut receipt = DispatchReceipt {
                    silent_phase: self.silent_phase,
                    blocked: self.silent_blocked,
                    ..Default::default()
                };

                if process_changed {
                    let lost_silent = self.silent.is_some();
                    let needed_release = self.trigger_down
                        || self.physical_down
                        || self.release_pending
                        || backend.primary_owner()
                            == Some(crate::platform::platform_input::PrimaryInputOwner::V2);
                    receipt.owner = Some(CombatInputOwner::EmergencyRestore);
                    if needed_release {
                        self.apply_primary_button(
                            false,
                            backend.send_mouse_button(false),
                            &mut receipt,
                        );
                    }
                    self.pending_events.clear();
                    if lost_silent {
                        self.silent_blocked = true;
                        self.silent_phase = SilentDispatchPhase::Blocked;
                        receipt.blocked = true;
                        receipt.silent_phase = SilentDispatchPhase::Blocked;
                        receipt.error = Some(
                            "silent restore blocked because process identity changed".to_string(),
                        );
                    } else {
                        self.silent_blocked = false;
                        self.silent_phase = SilentDispatchPhase::Armed;
                        receipt.blocked = false;
                        receipt.silent_phase = SilentDispatchPhase::Armed;
                    }
                    if needed_release || lost_silent {
                        return self.finish_receipt(receipt, started, backend);
                    }
                }

                if let Some(transaction) = self.silent
                    && !self.silent_blocked
                {
                    let release_requested = self
                        .pending_events
                        .iter()
                        .any(|event| *event == PhysicalButtonEvent::Up)
                        || decision.drop_reason.is_some()
                        || transaction.settings_revision != frame.settings_revision;
                    if release_requested || backend.now_qpc() >= transaction.restore_at {
                        receipt.owner = Some(CombatInputOwner::EmergencyRestore);
                        receipt.silent_phase = SilentDispatchPhase::Restoring;
                        match self.restore_silent(frame, backend, transaction) {
                            Ok(true) => {
                                receipt.applied = true;
                                receipt.silent_restored = true;
                                receipt.silent_phase = SilentDispatchPhase::Restored;
                                return self.finish_receipt(receipt, started, backend);
                            }
                            Ok(false) => {
                                receipt.silent_phase = SilentDispatchPhase::Restoring;
                                return self.finish_receipt(receipt, started, backend);
                            }
                            Err(error) => {
                                receipt.error = Some(error);
                                receipt.blocked = true;
                                receipt.silent_phase = SilentDispatchPhase::Blocked;
                            }
                        }
                    } else {
                        receipt.owner = Some(CombatInputOwner::Silent);
                        match self.maintain_silent(frame, backend, transaction) {
                            Ok(applied) => {
                                receipt.applied = applied;
                                receipt.silent_redirected = true;
                                receipt.silent_phase = SilentDispatchPhase::ClickReplayed;
                                return self.finish_receipt(receipt, started, backend);
                            }
                            Err(error) => {
                                receipt.error = Some(error);
                                receipt.blocked = self.silent_blocked;
                                receipt.silent_phase = self.silent_phase;
                            }
                        }
                    }
                }

                if self.release_pending
                    || ((decision.drop_reason.is_some() || receipt.blocked)
                        && (self.trigger_down || self.physical_down))
                {
                    receipt.owner = Some(CombatInputOwner::EmergencyRestore);
                    self.apply_primary_button(
                        false,
                        backend.send_mouse_button(false),
                        &mut receipt,
                    );
                    return self.finish_receipt(receipt, started, backend);
                }

                if receipt.blocked || self.silent.is_some() {
                    return self.finish_receipt(receipt, started, backend);
                }

                if self.trigger_down
                    && (!matches!(decision.owner, Some(CombatInputOwner::Trigger))
                        || !dispatch_frame_matches(frame, backend))
                {
                    receipt.owner = Some(CombatInputOwner::EmergencyRestore);
                    self.apply_primary_button(
                        false,
                        backend.send_mouse_button(false),
                        &mut receipt,
                    );
                    return self.finish_receipt(receipt, started, backend);
                }

                let wants_silent = decision.silent.is_some()
                    && self.pending_events.front() == Some(&PhysicalButtonEvent::Down);
                if wants_silent {
                    receipt.owner = Some(CombatInputOwner::Silent);
                    let silent = decision.silent.expect("checked above");
                    self.silent_roll_sequence = self.silent_roll_sequence.wrapping_add(1).max(1);
                    let roll = hitchance_roll(self.silent_roll_sequence, silent.key.player_address);
                    if roll > settings.silent.fire_chance {
                        let replayed = self.replay_next_event(backend, &mut receipt);
                        receipt.applied = replayed;
                        receipt.physical_replayed = replayed;
                        return self.finish_receipt(receipt, started, backend);
                    }
                    match self.start_silent(frame, settings, backend, silent) {
                        Ok(()) => {
                            receipt.applied = true;
                            receipt.physical_replayed = true;
                            receipt.mouse_pressed = true;
                            receipt.silent_redirected = true;
                            receipt.silent_phase = self.silent_phase;
                            self.pending_events.pop_front();
                            return self.finish_receipt(receipt, started, backend);
                        }
                        Err(error) => {
                            receipt.error = Some(error);
                            receipt.blocked = self.silent_blocked;
                            receipt.silent_phase = self.silent_phase;
                            receipt.silent_restored =
                                self.silent_phase == SilentDispatchPhase::Restored;
                            let replayed = !self.silent_blocked
                                && self.silent.is_none()
                                && self.replay_next_event(backend, &mut receipt);
                            receipt.applied = replayed;
                            receipt.physical_replayed = replayed;
                            return self.finish_receipt(receipt, started, backend);
                        }
                    }
                }

                if !self.pending_events.is_empty() {
                    receipt.owner = Some(CombatInputOwner::PhysicalReplay);
                    receipt.applied = self.replay_next_event(backend, &mut receipt);
                    receipt.physical_replayed = receipt.applied;
                    return self.finish_receipt(receipt, started, backend);
                }

                if !dispatch_frame_matches(frame, backend) {
                    receipt.error = Some("combat frame changed before dispatch".to_string());
                    return self.finish_receipt(receipt, started, backend);
                }

                if let Some(trigger) = decision.trigger {
                    receipt.owner = Some(CombatInputOwner::Trigger);
                    if let Err(error) = validate_trigger(frame, trigger) {
                        receipt.error = Some(error);
                        return self.finish_receipt(receipt, started, backend);
                    }
                    let pressed = trigger.action == TriggerAction::Press;
                    if (pressed
                        && (self.trigger_down || self.physical_down || self.silent.is_some()))
                        || (!pressed && !self.trigger_down)
                    {
                        return self.finish_receipt(receipt, started, backend);
                    }
                    let applied = self.apply_primary_button(
                        pressed,
                        backend.send_mouse_button(pressed),
                        &mut receipt,
                    );
                    if applied {
                        self.trigger_down = pressed;
                    }
                    return self.finish_receipt(receipt, started, backend);
                }

                let Some(aim) = decision.aim else {
                    return self.finish_receipt(receipt, started, backend);
                };
                if let Err(error) = validate_aim(frame, aim) {
                    receipt.error = Some(error);
                    return self.finish_receipt(receipt, started, backend);
                }
                match aim.output {
                    UniversalCombatOutputMode::MouseRelative
                    | UniversalCombatOutputMode::CameraSmooth => {
                        receipt.owner = Some(CombatInputOwner::RelativeMouse);
                        match self.dispatch_mouse(frame, settings, backend, aim) {
                            Ok(applied) => receipt.applied = applied,
                            Err(error) => receipt.error = Some(error),
                        }
                    }
                    UniversalCombatOutputMode::CameraSnap => {
                        receipt.owner = Some(CombatInputOwner::Camera);
                        match self.dispatch_camera(frame, settings, backend, aim) {
                            Ok(applied) => receipt.applied = applied,
                            Err(error) => receipt.error = Some(error),
                        }
                    }
                }
                self.finish_receipt(receipt, started, backend)
            }
        }
    }
    mod combat_dispatch_helpers {

        use super::*;

        pub(super) fn limit_axis_step(
            requested_step: f32,
            previous_rate: f32,
            interval: Duration,
            method: UniversalSmoothingMethod,
            maximum_rate: f32,
            maximum_acceleration: f32,
        ) -> (f32, f32) {
            let seconds = interval.as_secs_f32().clamp(0.000_001, 0.05);
            if method == UniversalSmoothingMethod::Snap {
                return (requested_step, requested_step / seconds);
            }
            let requested_rate =
                (requested_step / seconds).clamp(-maximum_rate.max(0.0), maximum_rate.max(0.0));
            let acceleration_step = maximum_acceleration.max(0.0) * seconds;
            let rate = previous_rate
                + (requested_rate - previous_rate).clamp(-acceleration_step, acceleration_step);
            (rate * seconds, rate)
        }

        pub(super) fn dispatch_frame_matches(
            frame: &CombatFrame,
            backend: &impl CombatDispatchBackend,
        ) -> bool {
            if frame.process != backend.process_identity()
                || frame.settings_revision != backend.settings_revision()
            {
                return false;
            }
            let age_limit = frame
                .control_interval
                .saturating_mul(2)
                .max(Duration::from_millis(20))
                .min(Duration::from_millis(50));
            backend.now_qpc().saturating_sub(frame.timestamp_qpc) <= age_limit
        }

        pub(super) fn restore_frame_matches(
            frame: &CombatFrame,
            backend: &impl CombatDispatchBackend,
        ) -> bool {
            if frame.process != backend.process_identity() {
                return false;
            }
            let age_limit = frame
                .control_interval
                .saturating_mul(2)
                .max(Duration::from_millis(20))
                .min(Duration::from_millis(50));
            backend.now_qpc().saturating_sub(frame.timestamp_qpc) <= age_limit
        }

        pub(super) fn validate_aim(frame: &CombatFrame, aim: AimDecision) -> Result<(), String> {
            let player = frame
                .players
                .iter()
                .find(|player| player.key == aim.key)
                .ok_or_else(|| "aim target generation changed before dispatch".to_string())?;
            let parts = part_names(aim.part)
                .ok_or_else(|| "aim target part is not dispatchable".to_string())?;
            if !parts.iter().any(|part| player.parts.contains_key(*part)) {
                return Err("aim target part changed before dispatch".to_string());
            }
            Ok(())
        }

        pub(super) fn validate_trigger(
            frame: &CombatFrame,
            trigger: TriggerDecision,
        ) -> Result<(), String> {
            if trigger.settings_revision != frame.settings_revision
                || trigger.character_generation != trigger.key.generation
            {
                return Err("trigger intent generation changed before dispatch".to_string());
            }
            let player = frame
                .players
                .iter()
                .find(|player| player.key == trigger.key)
                .ok_or_else(|| "trigger target generation changed before dispatch".to_string())?;
            let parts = part_names(trigger.part)
                .ok_or_else(|| "trigger target part is not dispatchable".to_string())?;
            if !parts.iter().any(|part| player.parts.contains_key(*part)) {
                return Err("trigger target part changed before dispatch".to_string());
            }
            Ok(())
        }

        pub(super) fn validate_silent(
            frame: &CombatFrame,
            backend: &impl CombatDispatchBackend,
            silent: SilentDecision,
        ) -> Result<(), String> {
            if !dispatch_frame_matches(frame, backend)
                || silent.settings_revision != frame.settings_revision
                || !frame.capabilities.primitive_read
                || !frame.capabilities.primitive_write
                || !frame.capabilities.camera_read
                || !frame.capabilities.camera_write
            {
                return Err("silent intent is stale or missing a capability".to_string());
            }
            if !player_identity_matches(
                frame,
                silent.key,
                silent.character_address,
                silent.part_address,
            ) {
                return Err("silent target generation changed before redirect".to_string());
            }
            Ok(())
        }

        pub(super) fn player_identity_matches(
            frame: &CombatFrame,
            key: PlayerKey,
            character_address: usize,
            part_address: usize,
        ) -> bool {
            frame.players.iter().any(|player| {
                player.key == key
                    && player.character_address == character_address
                    && player
                        .part_addresses
                        .values()
                        .any(|address| *address == part_address)
            })
        }

        pub(super) fn player_slice_identity_matches(
            players: &[PlayerData],
            key: PlayerKey,
            character_address: usize,
            part_address: usize,
        ) -> bool {
            players.iter().any(|player| {
                player.key == key
                    && player.character_address == character_address
                    && player
                        .part_addresses
                        .values()
                        .any(|address| *address == part_address)
            })
        }

        pub(super) fn camera_angles(rotation: Mat3) -> Option<(f32, f32)> {
            let forward = normalize(Vec3 {
                x: -rotation.data[2],
                y: -rotation.data[5],
                z: -rotation.data[8],
            })?;
            Some((
                forward.x.atan2(forward.z).to_degrees(),
                forward.y.clamp(-1.0, 1.0).asin().to_degrees(),
            ))
        }

        pub(super) fn angular_error(frame: &CombatFrame, target: Vec3) -> Option<(f32, f32)> {
            let desired = normalize(Vec3 {
                x: target.x - frame.camera_position.x,
                y: target.y - frame.camera_position.y,
                z: target.z - frame.camera_position.z,
            })?;
            let current = normalize(frame.camera_forward)?;
            let desired_yaw = desired.x.atan2(desired.z).to_degrees();
            let current_yaw = current.x.atan2(current.z).to_degrees();
            let desired_pitch = desired.y.clamp(-1.0, 1.0).asin().to_degrees();
            let current_pitch = current.y.clamp(-1.0, 1.0).asin().to_degrees();
            Some((
                wrap_degrees(desired_yaw - current_yaw),
                desired_pitch - current_pitch,
            ))
        }

        pub(super) fn angular_error_for_rotation(
            camera_position: Vec3,
            camera_rotation: Mat3,
            target: Vec3,
        ) -> Option<(f32, f32)> {
            let desired = normalize(Vec3 {
                x: target.x - camera_position.x,
                y: target.y - camera_position.y,
                z: target.z - camera_position.z,
            })?;
            let current = normalize(Vec3 {
                x: -camera_rotation.data[2],
                y: -camera_rotation.data[5],
                z: -camera_rotation.data[8],
            })?;
            let desired_yaw = desired.x.atan2(desired.z).to_degrees();
            let current_yaw = current.x.atan2(current.z).to_degrees();
            let desired_pitch = desired.y.clamp(-1.0, 1.0).asin().to_degrees();
            let current_pitch = current.y.clamp(-1.0, 1.0).asin().to_degrees();
            Some((
                wrap_degrees(desired_yaw - current_yaw),
                desired_pitch - current_pitch,
            ))
        }

        pub(super) fn camera_response_ms(
            yaw_error: f32,
            pitch_error: f32,
            response_x_ms: f32,
            response_y_ms: f32,
        ) -> f32 {
            let yaw_weight = yaw_error.abs();
            let pitch_weight = pitch_error.abs();
            let total = yaw_weight + pitch_weight;
            if total <= f32::EPSILON {
                return response_x_ms.max(response_y_ms);
            }
            (response_x_ms * yaw_weight + response_y_ms * pitch_weight) / total
        }

        pub(super) fn wrap_degrees(value: f32) -> f32 {
            (value + 180.0).rem_euclid(360.0) - 180.0
        }

        pub(super) fn rotation_error_degrees(left: Mat3, right: Mat3) -> Option<f32> {
            let left = normalize(Vec3 {
                x: -left.data[2],
                y: -left.data[5],
                z: -left.data[8],
            })?;
            let right = normalize(Vec3 {
                x: -right.data[2],
                y: -right.data[5],
                z: -right.data[8],
            })?;
            Some(
                (left.x * right.x + left.y * right.y + left.z * right.z)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees(),
            )
        }

        pub(super) fn matrix_distance(left: Mat3, right: Mat3) -> f32 {
            left.data
                .iter()
                .zip(right.data)
                .map(|(left, right)| (left - right).abs())
                .fold(0.0, f32::max)
        }

        pub(super) fn redirect_target(
            position: Vec3,
            rotation: Mat3,
            target: Vec3,
        ) -> Option<Vec3> {
            let forward = normalize(Vec3 {
                x: -rotation.data[2],
                y: -rotation.data[5],
                z: -rotation.data[8],
            })?;
            let depth = position.distance(target);
            if !depth.is_finite() || depth <= f32::EPSILON {
                return None;
            }
            Some(Vec3 {
                x: position.x + forward.x * depth,
                y: position.y + forward.y * depth,
                z: position.z + forward.z * depth,
            })
        }
    }
    mod mouse {
        use super::*;

        impl CombatDispatcher {
            pub(super) fn update_mouse_calibration(&mut self, frame: &CombatFrame) {
                let Some(sample) = self.calibration.take() else {
                    return;
                };
                if sample.process != frame.process
                    || sample.settings_revision != frame.settings_revision
                    || sample.camera_address != frame.camera_address
                    || sample.physical_sequence != frame.aim_mouse.map(|mouse| mouse.sequence)
                    || frame.aim_mouse.is_some_and(|mouse| mouse.moved)
                {
                    return;
                }
                let Some((yaw, pitch)) = camera_angles(frame.camera_rotation) else {
                    return;
                };
                // several control frames can land before roblox consumes the mouse input.
                if yaw == sample.yaw_degrees && pitch == sample.pitch_degrees {
                    self.calibration = Some(sample);
                    return;
                }
                if sample.x_counts != 0 {
                    let observed = wrap_degrees(yaw - sample.yaw_degrees).abs()
                        / sample.x_counts.unsigned_abs() as f32;
                    if (0.001..=10.0).contains(&observed) {
                        self.degrees_per_count.x = self.degrees_per_count.x * 0.8 + observed * 0.2;
                        self.calibration_ready = true;
                    }
                }
                if sample.y_counts != 0 {
                    let observed = (pitch - sample.pitch_degrees).abs()
                        / sample.y_counts.unsigned_abs() as f32;
                    if (0.001..=10.0).contains(&observed) {
                        self.degrees_per_count.y = self.degrees_per_count.y * 0.8 + observed * 0.2;
                        self.calibration_ready = true;
                    }
                }
            }

            pub(crate) fn clear_pointer(&mut self) {
                self.calibration = None;
                self.mouse_remainder = Vec2::default();
                self.mouse_spring_velocity = Vec2::default();
                self.last_mouse_rate = Vec2::default();
            }

            pub(super) fn dispatch_mouse(
                &mut self,
                frame: &CombatFrame,
                settings: &UniversalCombatSettingsV2,
                backend: &mut impl CombatDispatchBackend,
                aim: AimDecision,
            ) -> Result<bool, String> {
                if !frame.capabilities.relative_mouse {
                    return Err("relative mouse capability is unavailable".to_string());
                }
                let (yaw_error, pitch_error) = angular_error(frame, aim.world_point)
                    .ok_or_else(|| "mouse target angle is invalid".to_string())?;
                let mut smoothing = settings.aimbot.output.smoothing;
                if frame
                    .aim_mouse
                    .and_then(|mouse| mouse.count_limit)
                    .is_some()
                {
                    // physical motion already limits assist; another ramp loses small corrections.
                    smoothing.method = UniversalSmoothingMethod::Snap;
                }
                let (requested_x, requested_y) =
                    if smoothing.method == UniversalSmoothingMethod::CriticalSpring {
                        (
                            critical_spring_step(
                                -yaw_error,
                                &mut self.mouse_spring_velocity.x,
                                frame.control_interval,
                                smoothing.response_x_ms,
                            ),
                            critical_spring_step(
                                -pitch_error,
                                &mut self.mouse_spring_velocity.y,
                                frame.control_interval,
                                smoothing.response_y_ms,
                            ),
                        )
                    } else {
                        self.mouse_spring_velocity = Vec2::default();
                        (
                            smooth_scalar(
                                -yaw_error,
                                frame.control_interval,
                                smoothing.method,
                                smoothing.response_x_ms,
                                smoothing.max_angular_rate_degrees_per_second,
                            ),
                            smooth_scalar(
                                -pitch_error,
                                frame.control_interval,
                                smoothing.method,
                                smoothing.response_y_ms,
                                smoothing.max_angular_rate_degrees_per_second,
                            ),
                        )
                    };
                let (x_step, x_rate) = limit_axis_step(
                    requested_x,
                    self.last_mouse_rate.x,
                    frame.control_interval,
                    smoothing.method,
                    smoothing.max_angular_rate_degrees_per_second,
                    smoothing.max_angular_acceleration_degrees_per_second_squared,
                );
                let (y_step, y_rate) = limit_axis_step(
                    requested_y,
                    self.last_mouse_rate.y,
                    frame.control_interval,
                    smoothing.method,
                    smoothing.max_angular_rate_degrees_per_second,
                    smoothing.max_angular_acceleration_degrees_per_second_squared,
                );
                let initial_cap = if self.calibration_ready {
                    f32::MAX
                } else {
                    __max_initial_mouse_counts
                };
                let raw_x = (x_step / self.degrees_per_count.x.max(0.001) + self.mouse_remainder.x)
                    .clamp(-initial_cap, initial_cap);
                let raw_y = (y_step / self.degrees_per_count.y.max(0.001) + self.mouse_remainder.y)
                    .clamp(-initial_cap, initial_cap);
                let mut x = raw_x.round() as i32;
                let mut y = raw_y.round() as i32;
                self.mouse_remainder = Vec2 {
                    x: raw_x - x as f32,
                    y: raw_y - y as f32,
                };
                if let Some(limit) = frame.aim_mouse.and_then(|mouse| mouse.count_limit) {
                    self.mouse_remainder = Vec2::default();
                    if !limit.is_finite() || limit < 0.0 {
                        return Err("physical mouse budget is unavailable".to_string());
                    }
                    let length = (x as f32).hypot(y as f32);
                    if length > limit.floor() {
                        let requested = (x, y);
                        let scale = limit.floor() / length;
                        x = (x as f32 * scale).trunc() as i32;
                        y = (y as f32 * scale).trunc() as i32;
                        if x == 0 && y == 0 && limit >= 1.0 {
                            if requested.0.unsigned_abs() >= requested.1.unsigned_abs() {
                                x = requested.0.signum();
                            } else {
                                y = requested.1.signum();
                            }
                        }
                    }
                }
                if x == 0 && y == 0 {
                    return Ok(false);
                }
                let (yaw, pitch) = camera_angles(frame.camera_rotation)
                    .ok_or_else(|| "camera rotation is invalid".to_string())?;
                backend.send_mouse_move(x, y)?;
                self.last_mouse_rate = Vec2 {
                    x: x_rate,
                    y: y_rate,
                };
                let sample = MouseCalibrationSample {
                    process: frame.process,
                    settings_revision: frame.settings_revision,
                    camera_address: frame.camera_address,
                    yaw_degrees: yaw,
                    pitch_degrees: pitch,
                    x_counts: x,
                    y_counts: y,
                    physical_sequence: frame.aim_mouse.map(|mouse| mouse.sequence),
                };
                self.calibration = if frame.aim_mouse.is_some_and(|mouse| mouse.moved) {
                    None
                } else if let Some(previous) = self.calibration.take().filter(|previous| {
                    previous.process == sample.process
                        && previous.settings_revision == sample.settings_revision
                        && previous.camera_address == sample.camera_address
                        && previous.physical_sequence == sample.physical_sequence
                        && previous.yaw_degrees == sample.yaw_degrees
                        && previous.pitch_degrees == sample.pitch_degrees
                }) {
                    previous
                        .x_counts
                        .checked_add(x)
                        .zip(previous.y_counts.checked_add(y))
                        .map(|(x_counts, y_counts)| MouseCalibrationSample {
                            x_counts,
                            y_counts,
                            ..previous
                        })
                } else {
                    Some(sample)
                };
                Ok(true)
            }

            pub(super) fn dispatch_camera(
                &mut self,
                frame: &CombatFrame,
                settings: &UniversalCombatSettingsV2,
                backend: &mut impl CombatDispatchBackend,
                aim: AimDecision,
            ) -> Result<bool, String> {
                if !frame.capabilities.camera_read || !frame.capabilities.camera_write {
                    return Err("camera write capability is unavailable".to_string());
                }
                if frame.camera_address == 0 {
                    return Err("current camera is unavailable".to_string());
                }
                let rotation_address = frame
                    .camera_address
                    .checked_add(offsets::camera::__rotation)
                    .ok_or_else(|| "camera rotation address overflowed".to_string())?;
                let current = backend.read_mat3(rotation_address)?;
                let desired = look_at_rotation(frame.camera_position, aim.world_point)
                    .ok_or_else(|| "camera target direction is invalid".to_string())?;
                let current_quaternion = quaternion_from_matrix(current)
                    .ok_or_else(|| "current camera rotation is invalid".to_string())?;
                let desired_quaternion = quaternion_from_matrix(desired)
                    .ok_or_else(|| "target camera rotation is invalid".to_string())?;
                let angle = rotation_error_degrees(current, desired).unwrap_or_default();
                if angle <= 0.0001 {
                    return Ok(false);
                }
                let smoothing = settings.aimbot.output.smoothing;
                let method = if aim.output == UniversalCombatOutputMode::CameraSnap {
                    UniversalSmoothingMethod::Snap
                } else {
                    smoothing.method
                };
                let (yaw_error, pitch_error) =
                    angular_error_for_rotation(frame.camera_position, current, aim.world_point)
                        .ok_or_else(|| "camera target angle is invalid".to_string())?;
                let response = camera_response_ms(
                    yaw_error,
                    pitch_error,
                    smoothing.response_x_ms,
                    smoothing.response_y_ms,
                );
                let requested_step = if method == UniversalSmoothingMethod::CriticalSpring {
                    critical_spring_step(
                        angle,
                        &mut self.camera_spring_velocity,
                        frame.control_interval,
                        response,
                    )
                } else {
                    self.camera_spring_velocity = 0.0;
                    smooth_scalar(
                        angle,
                        frame.control_interval,
                        method,
                        response,
                        smoothing.max_angular_rate_degrees_per_second,
                    )
                }
                .abs()
                .min(angle);
                let seconds = frame.control_interval.as_secs_f32().clamp(0.000_001, 0.05);
                let requested_rate = requested_step / seconds;
                let maximum_rate = smoothing.max_angular_rate_degrees_per_second.max(0.0);
                let acceleration = smoothing
                    .max_angular_acceleration_degrees_per_second_squared
                    .max(0.0);
                let rate = if method == UniversalSmoothingMethod::Snap {
                    requested_rate
                } else if self.last_camera_at.is_some() {
                    let requested_rate = requested_rate.min(maximum_rate);
                    self.last_camera_rate
                        + (requested_rate - self.last_camera_rate)
                            .clamp(-acceleration * seconds, acceleration * seconds)
                } else {
                    requested_rate.min(maximum_rate)
                }
                .max(0.0);
                let step = (rate * seconds).min(angle);
                let amount = (step / angle).clamp(0.0, 1.0);
                let rotation =
                    matrix_from_quaternion(slerp(current_quaternion, desired_quaternion, amount));
                backend.write_mat3(rotation_address, rotation)?;
                let written = backend.read_mat3(rotation_address)?;
                if matrix_distance(written, rotation) > __readback_epsilon {
                    return Err("camera write readback did not match".to_string());
                }
                self.last_camera_rate = step / seconds;
                self.last_camera_at = Some(backend.now_qpc());
                Ok(true)
            }
        }
    }
    mod silent {
        use super::*;

        impl CombatDispatcher {
            pub(super) fn sync_context(
                &mut self,
                frame: &CombatFrame,
                settings: &UniversalCombatSettingsV2,
            ) -> bool {
                let sensitivity = settings.aimbot.output.sensitivity.max(0.01);
                let process_changed = self.process.is_some_and(|value| value != frame.process);
                let changed = self.process.is_some_and(|value| value != frame.process)
                    || self
                        .settings_revision
                        .is_some_and(|value| value != frame.settings_revision)
                    || self.camera_address != frame.camera_address
                    || self
                        .viewport_anchor_mode
                        .is_some_and(|value| value != frame.viewport_anchor_mode)
                    || (self.sensitivity - sensitivity).abs() > f32::EPSILON;
                if changed {
                    self.reset_output_tracking(sensitivity);
                }
                self.process = Some(frame.process);
                self.settings_revision = Some(frame.settings_revision);
                self.camera_address = frame.camera_address;
                self.viewport_anchor_mode = Some(frame.viewport_anchor_mode);
                self.sensitivity = sensitivity;
                process_changed
            }

            pub(super) fn reset_output_tracking(&mut self, sensitivity: f32) {
                self.calibration = None;
                self.calibration_ready = false;
                self.mouse_remainder = Vec2::default();
                self.mouse_spring_velocity = Vec2::default();
                self.last_mouse_rate = Vec2::default();
                self.camera_spring_velocity = 0.0;
                self.degrees_per_count = Vec2 {
                    x: __initial_degrees_per_count / sensitivity.max(0.01),
                    y: __initial_degrees_per_count / sensitivity.max(0.01),
                };
                self.last_camera_rate = 0.0;
                self.last_camera_at = None;
            }

            pub(super) fn queue_events(&mut self, frame: &CombatFrame) {
                if self.last_event_frame == Some(frame.frame_id) {
                    return;
                }
                self.last_event_frame = Some(frame.frame_id);
                self.pending_events
                    .extend(frame.physical_events.iter().copied());
            }

            pub(super) fn replay_next_event(
                &mut self,
                backend: &mut impl CombatDispatchBackend,
                receipt: &mut DispatchReceipt,
            ) -> bool {
                let Some(event) = self.pending_events.front().copied() else {
                    return false;
                };
                let pressed = event == PhysicalButtonEvent::Down;
                if pressed && (self.silent_blocked || self.silent.is_some()) {
                    return false;
                }
                let result = backend.send_mouse_button(pressed);
                let already_released =
                    !pressed && matches!(result, Ok(PrimaryMouseDispatch::Vacant));
                let applied = self.apply_primary_button(pressed, result, receipt);
                if applied || already_released {
                    if self.pending_events.front().copied() == Some(event) {
                        self.pending_events.pop_front();
                    }
                    self.physical_down = pressed;
                }
                applied
            }

            pub(super) fn start_silent(
                &mut self,
                frame: &CombatFrame,
                settings: &UniversalCombatSettingsV2,
                backend: &mut impl CombatDispatchBackend,
                silent: SilentDecision,
            ) -> Result<(), String> {
                if self.silent_blocked {
                    return Err(
                        "silent redirect is blocked until reconnect or safe reset".to_string()
                    );
                }
                if self.silent.is_some() {
                    return Err("silent redirect is still awaiting restore".to_string());
                }
                self.silent_phase = SilentDispatchPhase::Armed;
                validate_silent(frame, backend, silent)?;
                let primitive_address = backend.read_usize(
                    silent
                        .part_address
                        .checked_add(offsets::base_part::__primitive)
                        .ok_or_else(|| "part primitive address overflowed".to_string())?,
                )?;
                if primitive_address == 0 {
                    return Err("selected part primitive is unavailable".to_string());
                }
                let position_address = primitive_address
                    .checked_add(offsets::primitive::__position)
                    .ok_or_else(|| "primitive position address overflowed".to_string())?;
                let original_position = backend.read_vec3(position_address)?;
                if !original_position.x.is_finite()
                    || !original_position.y.is_finite()
                    || !original_position.z.is_finite()
                {
                    return Err("selected part original position is invalid".to_string());
                }
                let rotation_address = frame
                    .camera_address
                    .checked_add(offsets::camera::__rotation)
                    .ok_or_else(|| "camera rotation address overflowed".to_string())?;
                let original_rotation = backend.read_mat3(rotation_address)?;
                let redirect_rotation = look_at_rotation(frame.camera_position, silent.world_point)
                    .ok_or_else(|| "silent camera target direction is invalid".to_string())?;
                let redirect_position =
                    redirect_target(frame.camera_position, redirect_rotation, silent.world_point)
                        .ok_or_else(|| "redirect camera forward ray is invalid".to_string())?;
                validate_silent(frame, backend, silent)?;
                let current_primitive = backend.read_usize(
                    silent
                        .part_address
                        .checked_add(offsets::base_part::__primitive)
                        .ok_or_else(|| "part primitive address overflowed".to_string())?,
                )?;
                if current_primitive != primitive_address {
                    return Err("selected part primitive changed before redirect".to_string());
                }
                let hold = match settings.silent.hold_mode {
                    UniversalRedirectHoldMode::Auto => frame
                        .control_interval
                        .saturating_mul(2)
                        .clamp(Duration::from_millis(4), Duration::from_millis(16)),
                    UniversalRedirectHoldMode::Manual => {
                        Duration::from_millis(u64::from(settings.silent.redirect_hold_ms.min(50)))
                    }
                };
                let now = backend.now_qpc();
                let transaction = SilentDispatchTransaction {
                    process: frame.process,
                    key: silent.key,
                    character_address: silent.character_address,
                    part_address: silent.part_address,
                    primitive_address,
                    original_position,
                    redirect_position,
                    camera_address: frame.camera_address,
                    rotation_address,
                    original_rotation,
                    redirect_rotation,
                    camera_restored: false,
                    settings_revision: frame.settings_revision,
                    restore_at: now.saturating_add(hold),
                    retry_until: now.saturating_add(__restore_window),
                    retries: 0,
                };
                self.silent = Some(transaction);
                if let Err(error) = backend.write_vec3(position_address, redirect_position) {
                    let restore = self.restore_after_failed_redirect(backend, transaction);
                    return Err(match restore {
                        Ok(()) => format!("part redirect write failed: {error}"),
                        Err(restore_error) => format!("{error}; {restore_error}"),
                    });
                }
                let redirected = match backend.read_vec3(position_address) {
                    Ok(value) => value,
                    Err(error) => {
                        let restore = self.restore_after_failed_redirect(backend, transaction);
                        return Err(match restore {
                            Ok(()) => format!("part redirect readback failed: {error}"),
                            Err(restore_error) => format!("{error}; {restore_error}"),
                        });
                    }
                };
                let distance = redirected.distance(redirect_position);
                if !distance.is_finite() || distance > __readback_epsilon {
                    self.restore_after_failed_redirect(backend, transaction)?;
                    return Err("part redirect readback did not match".to_string());
                }
                if let Err(error) = backend.write_mat3(rotation_address, redirect_rotation) {
                    let restore = self.restore_after_failed_redirect(backend, transaction);
                    return Err(match restore {
                        Ok(()) => format!("camera redirect write failed: {error}"),
                        Err(restore_error) => format!("{error}; {restore_error}"),
                    });
                }
                let redirected_rotation = match backend.read_mat3(rotation_address) {
                    Ok(value) => value,
                    Err(error) => {
                        let restore = self.restore_after_failed_redirect(backend, transaction);
                        return Err(match restore {
                            Ok(()) => format!("camera redirect readback failed: {error}"),
                            Err(restore_error) => format!("{error}; {restore_error}"),
                        });
                    }
                };
                if matrix_distance(redirected_rotation, redirect_rotation) > __readback_epsilon {
                    self.restore_after_failed_redirect(backend, transaction)?;
                    return Err("camera redirect readback did not match".to_string());
                }
                self.silent_phase = SilentDispatchPhase::Redirected;
                let mut button_receipt = DispatchReceipt::default();
                if !self.apply_primary_button(
                    true,
                    backend.send_mouse_button(true),
                    &mut button_receipt,
                ) {
                    let restore = self.restore_after_failed_redirect(backend, transaction);
                    let error = button_receipt
                        .error
                        .unwrap_or_else(|| "primary mouse input was not applied".to_string());
                    return Err(match restore {
                        Ok(()) => error,
                        Err(restore_error) => format!("{error}; {restore_error}"),
                    });
                }
                self.physical_down = true;
                self.silent_phase = SilentDispatchPhase::ClickReplayed;
                Ok(())
            }

            pub(super) fn maintain_silent(
                &mut self,
                frame: &CombatFrame,
                backend: &mut impl CombatDispatchBackend,
                transaction: SilentDispatchTransaction,
            ) -> Result<bool, String> {
                if !restore_frame_matches(frame, backend)
                    || transaction.process != frame.process
                    || transaction.camera_address != frame.camera_address
                    || !player_identity_matches(
                        frame,
                        transaction.key,
                        transaction.character_address,
                        transaction.part_address,
                    )
                {
                    return Err(self.block_silent(
                        frame,
                        backend,
                        transaction,
                        "redirect target changed before primitive restore",
                    ));
                }
                let part_pointer = transaction
                    .part_address
                    .checked_add(offsets::base_part::__primitive)
                    .ok_or_else(|| "part primitive address overflowed".to_string())?;
                if backend.read_usize(part_pointer)? != transaction.primitive_address {
                    return Err(self.block_silent(
                        frame,
                        backend,
                        transaction,
                        "selected part primitive changed during redirect",
                    ));
                }
                let position_address = transaction
                    .primitive_address
                    .checked_add(offsets::primitive::__position)
                    .ok_or_else(|| "primitive position address overflowed".to_string())?;
                let mut applied = false;
                let current_position = backend.read_vec3(position_address)?;
                if current_position.distance(transaction.redirect_position) > __readback_epsilon {
                    backend.write_vec3(position_address, transaction.redirect_position)?;
                    let redirected = backend.read_vec3(position_address)?;
                    if redirected.distance(transaction.redirect_position) > __readback_epsilon {
                        return Err(self.block_silent(
                            frame,
                            backend,
                            transaction,
                            "silent part redirect could not be maintained",
                        ));
                    }
                    applied = true;
                }
                let current_rotation = backend.read_mat3(transaction.rotation_address)?;
                if matrix_distance(current_rotation, transaction.redirect_rotation)
                    > __readback_epsilon
                {
                    backend
                        .write_mat3(transaction.rotation_address, transaction.redirect_rotation)?;
                    let redirected = backend.read_mat3(transaction.rotation_address)?;
                    if matrix_distance(redirected, transaction.redirect_rotation)
                        > __readback_epsilon
                    {
                        return Err(self.block_silent(
                            frame,
                            backend,
                            transaction,
                            "silent camera redirect could not be maintained",
                        ));
                    }
                    applied = true;
                }
                self.silent_phase = SilentDispatchPhase::ClickReplayed;
                Ok(applied)
            }

            fn block_silent(
                &mut self,
                frame: &CombatFrame,
                backend: &mut impl CombatDispatchBackend,
                mut transaction: SilentDispatchTransaction,
                error: &str,
            ) -> String {
                let camera_restored = transaction.process == frame.process
                    && backend.process_identity() == transaction.process
                    && transaction.camera_address == frame.camera_address
                    && self.restore_camera_once(backend, &mut transaction).is_ok();
                self.silent = Some(transaction);
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                if camera_restored {
                    format!("silent camera restored; {error}")
                } else {
                    error.to_string()
                }
            }

            pub(super) fn restore_after_failed_redirect(
                &mut self,
                backend: &mut impl CombatDispatchBackend,
                mut transaction: SilentDispatchTransaction,
            ) -> Result<(), String> {
                for _ in 0..3 {
                    if self.restore_once(backend, &mut transaction).is_ok() {
                        self.silent = None;
                        self.silent_blocked = false;
                        self.silent_phase = SilentDispatchPhase::Restored;
                        return Ok(());
                    }
                }
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                Err("silent restore failed after redirect failure".to_string())
            }

            pub(super) fn restore_silent(
                &mut self,
                frame: &CombatFrame,
                backend: &mut impl CombatDispatchBackend,
                mut transaction: SilentDispatchTransaction,
            ) -> Result<bool, String> {
                self.silent_phase = SilentDispatchPhase::Restoring;
                if !restore_frame_matches(frame, backend)
                    || transaction.process != frame.process
                    || transaction.camera_address != frame.camera_address
                {
                    self.silent = Some(transaction);
                    self.silent_blocked = true;
                    self.silent_phase = SilentDispatchPhase::Blocked;
                    return Err(
                        "silent restore blocked because process or camera context changed"
                            .to_string(),
                    );
                }
                if !player_identity_matches(
                    frame,
                    transaction.key,
                    transaction.character_address,
                    transaction.part_address,
                ) {
                    let camera_restored =
                        self.restore_camera_once(backend, &mut transaction).is_ok();
                    self.silent = Some(transaction);
                    self.silent_blocked = true;
                    self.silent_phase = SilentDispatchPhase::Blocked;
                    return Err(if camera_restored {
                        "silent camera restored; primitive restore blocked because target generation changed"
                            .to_string()
                    } else {
                        "silent restore blocked because target generation changed".to_string()
                    });
                }
                if self.restore_once(backend, &mut transaction).is_ok() {
                    self.silent = None;
                    self.silent_phase = SilentDispatchPhase::Restored;
                    return Ok(true);
                }
                transaction.retries = transaction.retries.saturating_add(1);
                if transaction.retries >= 3 || backend.now_qpc() > transaction.retry_until {
                    self.silent = Some(transaction);
                    self.silent_blocked = true;
                    self.silent_phase = SilentDispatchPhase::Blocked;
                    return Err("silent restore failed after three attempts or 25 ms".to_string());
                }
                self.silent = Some(transaction);
                Ok(false)
            }

            pub(super) fn restore_once(
                &self,
                backend: &mut impl CombatDispatchBackend,
                transaction: &mut SilentDispatchTransaction,
            ) -> Result<(), String> {
                if backend.process_identity() != transaction.process {
                    return Err("process identity changed before restore".to_string());
                }
                if self.camera_address != transaction.camera_address {
                    return Err("camera identity changed before restore".to_string());
                }
                self.restore_camera_once(backend, transaction)?;
                let part_pointer = transaction
                    .part_address
                    .checked_add(offsets::base_part::__primitive)
                    .ok_or_else(|| "part primitive address overflowed".to_string())?;
                if backend.read_usize(part_pointer)? != transaction.primitive_address {
                    return Err("part primitive changed before restore".to_string());
                }
                let position_address = transaction
                    .primitive_address
                    .checked_add(offsets::primitive::__position)
                    .ok_or_else(|| "primitive position address overflowed".to_string())?;
                backend.restore_vec3(position_address, transaction.original_position)?;
                let restored = backend.read_vec3(position_address)?;
                if !restored.x.is_finite()
                    || !restored.y.is_finite()
                    || !restored.z.is_finite()
                    || restored.distance(transaction.original_position) > __readback_epsilon
                {
                    return Err("silent restore readback did not match".to_string());
                }
                Ok(())
            }

            pub(super) fn restore_camera_once(
                &self,
                backend: &mut impl CombatDispatchBackend,
                transaction: &mut SilentDispatchTransaction,
            ) -> Result<(), String> {
                if transaction.camera_restored {
                    return Ok(());
                }
                if backend.process_identity() != transaction.process {
                    return Err("process identity changed before camera restore".to_string());
                }
                backend
                    .restore_mat3(transaction.rotation_address, transaction.original_rotation)?;
                let restored_rotation = backend.read_mat3(transaction.rotation_address)?;
                if matrix_distance(restored_rotation, transaction.original_rotation)
                    > __readback_epsilon
                {
                    return Err("silent camera restore readback did not match".to_string());
                }
                transaction.camera_restored = true;
                Ok(())
            }
        }
    }
    use combat_dispatch_helpers::*;

    #[cfg(test)]
    mod cases {
        use super::*;

        #[cfg(test)]
        mod tests {
            use std::cell::Cell;
            use std::collections::HashMap;
            use std::sync::Arc;

            use super::*;
            use crate::settings::{
                UniversalCombatOutputMode, UniversalCombatSettingsV2, UniversalRedirectHoldMode,
            };

            #[derive(Clone, Debug, PartialEq)]
            enum Operation {
                Move(i32, i32),
                Button(bool),
                WriteVec3(usize, Vec3),
                WriteMat3(usize, Mat3),
            }

            struct FakeBackend {
                identity: CombatProcessIdentity,
                revision: u64,
                now: Duration,
                operations: Vec<Operation>,
                usize_values: HashMap<usize, usize>,
                vec3_values: HashMap<usize, Vec3>,
                mat3_values: HashMap<usize, Mat3>,
                fail_vec3_write: bool,
                vec3_write_attempts: usize,
                vec3_read_failures_after_write: Cell<usize>,
                fail_button: bool,
                button_failures_remaining: usize,
                button_attempts: usize,
                button_outcomes: VecDeque<PrimaryMouseDispatch>,
            }

            impl Default for FakeBackend {
                fn default() -> Self {
                    Self {
                        identity: CombatProcessIdentity {
                            pid: 77,
                            generation: 4,
                            image_identity: 9,
                        },
                        revision: 3,
                        now: Duration::from_millis(1_000),
                        operations: Vec::new(),
                        usize_values: HashMap::new(),
                        vec3_values: HashMap::new(),
                        mat3_values: HashMap::new(),
                        fail_vec3_write: false,
                        vec3_write_attempts: 0,
                        vec3_read_failures_after_write: Cell::new(0),
                        fail_button: false,
                        button_failures_remaining: 0,
                        button_attempts: 0,
                        button_outcomes: VecDeque::new(),
                    }
                }
            }

            impl CombatDispatchBackend for FakeBackend {
                fn process_identity(&self) -> CombatProcessIdentity {
                    self.identity
                }

                fn settings_revision(&self) -> u64 {
                    self.revision
                }

                fn now_qpc(&self) -> Duration {
                    self.now
                }

                fn send_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {
                    self.operations.push(Operation::Move(x, y));
                    Ok(())
                }

                fn send_mouse_button(
                    &mut self,
                    pressed: bool,
                ) -> Result<PrimaryMouseDispatch, String> {
                    self.button_attempts = self.button_attempts.saturating_add(1);
                    if self.button_failures_remaining > 0 {
                        self.button_failures_remaining -= 1;
                        return Err("button failed".to_string());
                    }
                    if self.fail_button {
                        return Err("button failed".to_string());
                    }
                    if let Some(outcome) = self.button_outcomes.pop_front() {
                        if outcome == PrimaryMouseDispatch::Applied {
                            self.operations.push(Operation::Button(pressed));
                        }
                        return Ok(outcome);
                    }
                    self.operations.push(Operation::Button(pressed));
                    Ok(PrimaryMouseDispatch::Applied)
                }

                fn read_usize(&self, address: usize) -> Result<usize, String> {
                    self.usize_values
                        .get(&address)
                        .copied()
                        .ok_or_else(|| "missing usize".to_string())
                }

                fn read_vec3(&self, address: usize) -> Result<Vec3, String> {
                    let remaining = self.vec3_read_failures_after_write.get();
                    if self.vec3_write_attempts > 0 && remaining > 0 {
                        self.vec3_read_failures_after_write.set(remaining - 1);
                        return Err("vec3 read failed".to_string());
                    }
                    self.vec3_values
                        .get(&address)
                        .copied()
                        .ok_or_else(|| "missing vec3".to_string())
                }

                fn write_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {
                    self.vec3_write_attempts = self.vec3_write_attempts.saturating_add(1);
                    if self.fail_vec3_write {
                        return Err("write failed".to_string());
                    }
                    self.vec3_values.insert(address, value);
                    self.operations.push(Operation::WriteVec3(address, value));
                    Ok(())
                }

                fn read_mat3(&self, address: usize) -> Result<Mat3, String> {
                    self.mat3_values
                        .get(&address)
                        .copied()
                        .ok_or_else(|| "missing mat3".to_string())
                }

                fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {
                    self.mat3_values.insert(address, value);
                    self.operations.push(Operation::WriteMat3(address, value));
                    Ok(())
                }
            }

            fn frame(events: &[PhysicalButtonEvent]) -> CombatFrame {
                let mut player = PlayerData {
                    key: PlayerKey {
                        player_address: 10,
                        generation: 1,
                    },
                    address: 10,
                    character_address: 20,
                    health: 100.0,
                    max_health: 100.0,
                    visible: Some(true),
                    ..Default::default()
                };
                player.parts.insert(
                    "HumanoidRootPart".to_string(),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                );
                player.parts.insert(
                    "Head".to_string(),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                );
                player.part_addresses.insert("Head".to_string(), 30);
                CombatFrame {
                    frame_id: 1,
                    timestamp_qpc: Duration::from_millis(1_000),
                    process: CombatProcessIdentity {
                        pid: 77,
                        generation: 4,
                        image_identity: 9,
                    },
                    settings_revision: 3,
                    world_sequence: 1,
                    world_timestamp_qpc: Duration::from_millis(1_000),
                    viewport_generation: 1,
                    viewport_anchor_mode: ViewportAnchorMode::Free,
                    viewport_timestamp_qpc: Duration::from_millis(1_000),
                    visibility_generation: 1,
                    visibility_timestamp_qpc: Duration::from_millis(1_000),
                    render_interval: Duration::from_millis(4),
                    control_interval: Duration::from_millis(4),
                    matrix: Mat4::default(),
                    bounds: WindowBounds {
                        width: 1_000,
                        height: 1_000,
                        ..Default::default()
                    },
                    anchor: Vec2 { x: 500.0, y: 500.0 },
                    crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
                    cursor_anchor: Some(Vec2 { x: 500.0, y: 500.0 }),
                    camera_position: Vec3::default(),
                    camera_forward: Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    camera_address: 100,
                    camera_rotation: Mat3::default(),
                    local_position: Vec3::default(),
                    ping_ms: None,
                    ping_timestamp_qpc: None,
                    physical_mouse_down: false,
                    physical_events: Arc::from(events),
                    capabilities: CombatCapabilities::all(),
                    players: Arc::from([player]),
                    target_allowed: None,
                    screen_targets_only: false,
                    aim_mouse: None,
                }
            }

            #[test]
            fn mouse_output_moves_toward_the_camera_right_side() {
                for forward in [
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: -1.0,
                    },
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    Vec3 {
                        x: 1.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    Vec3 {
                        x: -1.0,
                        y: 0.0,
                        z: 0.0,
                    },
                ] {
                    let mut frame = frame(&[]);
                    frame.camera_forward = forward;
                    frame.camera_rotation = look_at_rotation(Vec3::default(), forward).unwrap();
                    let right = Vec3 {
                        x: frame.camera_rotation.data[0],
                        y: frame.camera_rotation.data[3],
                        z: frame.camera_rotation.data[6],
                    };
                    let target = Vec3 {
                        x: forward.x * 10.0 + right.x * 2.0,
                        y: forward.y * 10.0 + right.y * 2.0,
                        z: forward.z * 10.0 + right.z * 2.0,
                    };
                    let mut player = frame.players[0].clone();
                    player.parts.insert("Head".to_string(), target);
                    frame.players = Arc::from([player]);
                    let mut settings = UniversalCombatSettingsV2::default();
                    settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
                    let aim = AimDecision {
                        key: frame.players[0].key,
                        part: UniversalAimPart::Head,
                        current_world_point: target,
                        world_point: target,
                        screen_point: Vec2 { x: 600.0, y: 500.0 },
                        output: UniversalCombatOutputMode::MouseRelative,
                    };
                    let decision = CombatDecision {
                        aim: Some(aim),
                        owner: Some(CombatInputOwner::RelativeMouse),
                        ..Default::default()
                    };
                    let mut backend = FakeBackend::default();
                    let receipt = CombatDispatcher::default().dispatch(
                        &decision,
                        &frame,
                        &settings,
                        &mut backend,
                    );
                    assert!(receipt.applied);
                    assert!(
                        backend.operations.iter().any(|operation| {
                            matches!(operation, Operation::Move(x, _) if *x > 0)
                        }),
                        "right-side target received {:?}",
                        backend.operations
                    );
                }
            }

            #[test]
            fn camera_smooth_uses_game_mouse_input_for_persistent_rotation() {
                let mut frame = frame(&[]);
                frame.camera_rotation = look_at_rotation(
                    Vec3::default(),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                )
                .unwrap();
                let target = Vec3 {
                    x: 2.0,
                    y: 0.0,
                    z: 10.0,
                };
                let mut player = frame.players[0].clone();
                player.parts.insert("Head".to_string(), target);
                frame.players = Arc::from([player]);
                let aim = AimDecision {
                    key: frame.players[0].key,
                    part: UniversalAimPart::Head,
                    current_world_point: target,
                    world_point: target,
                    screen_point: Vec2 { x: 600.0, y: 500.0 },
                    output: UniversalCombatOutputMode::CameraSmooth,
                };
                let decision = CombatDecision {
                    aim: Some(aim),
                    owner: Some(CombatInputOwner::RelativeMouse),
                    ..Default::default()
                };
                let mut backend = FakeBackend::default();

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(receipt.applied);
                assert_eq!(receipt.owner, Some(CombatInputOwner::RelativeMouse));
                assert!(
                    backend
                        .operations
                        .iter()
                        .any(|operation| matches!(operation, Operation::Move(_, _)))
                );
                assert!(
                    !backend
                        .operations
                        .iter()
                        .any(|operation| matches!(operation, Operation::WriteMat3(_, _)))
                );
            }

            #[test]
            fn vacant_mouse_up_does_not_block_the_next_silent_click() {
                let mut dispatcher = CombatDispatcher::default();
                dispatcher
                    .pending_events
                    .extend([PhysicalButtonEvent::Up, PhysicalButtonEvent::Down]);
                let mut backend = FakeBackend::default();
                backend
                    .button_outcomes
                    .extend([PrimaryMouseDispatch::Vacant, PrimaryMouseDispatch::Applied]);
                let mut receipt = DispatchReceipt::default();

                assert!(!dispatcher.replay_next_event(&mut backend, &mut receipt));
                assert!(!receipt.applied);
                assert!(backend.operations.is_empty());
                assert_eq!(
                    dispatcher.pending_events.front(),
                    Some(&PhysicalButtonEvent::Down)
                );
                assert!(dispatcher.replay_next_event(&mut backend, &mut receipt));
                assert!(dispatcher.pending_events.is_empty());
                assert_eq!(backend.operations, [Operation::Button(true)]);
            }

            fn silent_decision(frame: &CombatFrame) -> CombatDecision {
                CombatDecision {
                    silent: Some(SilentDecision {
                        key: frame.players[0].key,
                        part: UniversalAimPart::Head,
                        character_address: frame.players[0].character_address,
                        part_address: frame.players[0].part_addresses["Head"],
                        settings_revision: frame.settings_revision,
                        world_point: Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 10.0,
                        },
                    }),
                    owner: Some(CombatInputOwner::Silent),
                    ..Default::default()
                }
            }

            fn silent_backend(frame: &CombatFrame) -> (FakeBackend, usize, Vec3) {
                let mut backend = FakeBackend::default();
                let primitive_address = 1_000usize;
                let primitive_pointer = frame.players[0].part_addresses["Head"]
                    .checked_add(offsets::base_part::__primitive)
                    .unwrap();
                let position_address = primitive_address
                    .checked_add(offsets::primitive::__position)
                    .unwrap();
                let rotation_address = frame
                    .camera_address
                    .checked_add(offsets::camera::__rotation)
                    .unwrap();
                let original = Vec3 {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                };
                backend
                    .usize_values
                    .insert(primitive_pointer, primitive_address);
                backend.vec3_values.insert(position_address, original);
                backend.mat3_values.insert(
                    rotation_address,
                    look_at_rotation(
                        Vec3::default(),
                        Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 1.0,
                        },
                    )
                    .unwrap(),
                );
                (backend, position_address, original)
            }

            #[test]
            fn silent_hit_chance_miss_replays_the_original_click_without_redirecting() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.fire_chance = 0;
                let (mut backend, position_address, original_position) = silent_backend(&first);

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &first,
                    &settings,
                    &mut backend,
                );

                assert!(receipt.applied);
                assert!(receipt.physical_replayed);
                assert!(!receipt.silent_redirected);
                assert_eq!(backend.vec3_values[&position_address], original_position);
                assert_eq!(backend.operations, [Operation::Button(true)]);
            }

            #[test]
            fn silent_click_aligns_the_camera_then_restores_the_exact_rotation() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let mut decision = silent_decision(&first);
                decision.silent.as_mut().unwrap().world_point = Vec3 {
                    x: 10.0,
                    y: 0.0,
                    z: 10.0,
                };
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 1;
                let (mut backend, position_address, _) = silent_backend(&first);
                let rotation_address = first.camera_address + offsets::camera::__rotation;
                let original_rotation = backend.mat3_values[&rotation_address];
                let target = decision.silent.unwrap().world_point;
                let redirect_rotation = look_at_rotation(first.camera_position, target).unwrap();
                let mut dispatcher = CombatDispatcher::default();

                let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);

                assert!(redirected.silent_redirected);
                assert_eq!(backend.mat3_values[&rotation_address], redirect_rotation);
                assert!(
                    backend.vec3_values[&position_address].distance(target) <= __readback_epsilon
                );
                let camera_write = backend
                    .operations
                    .iter()
                    .position(|operation| {
                        operation == &Operation::WriteMat3(rotation_address, redirect_rotation)
                    })
                    .unwrap();
                let click = backend
                    .operations
                    .iter()
                    .position(|operation| operation == &Operation::Button(true))
                    .unwrap();
                assert!(camera_write < click);

                let mut restore_frame = frame(&[]);
                restore_frame.frame_id = 2;
                restore_frame.timestamp_qpc = Duration::from_millis(1_002);
                backend.now = restore_frame.timestamp_qpc;
                let restored = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &restore_frame,
                    &settings,
                    &mut backend,
                );

                assert!(restored.silent_restored);
                assert_eq!(backend.mat3_values[&rotation_address], original_rotation);
            }

            #[test]
            fn stale_target_restores_camera_without_writing_the_stale_primitive() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let mut decision = silent_decision(&first);
                decision.silent.as_mut().unwrap().world_point = Vec3 {
                    x: 10.0,
                    y: 0.0,
                    z: 10.0,
                };
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 16;
                let (mut backend, position_address, original_position) = silent_backend(&first);
                let rotation_address = first.camera_address + offsets::camera::__rotation;
                let original_rotation = backend.mat3_values[&rotation_address];
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(&decision, &first, &settings, &mut backend)
                        .silent_redirected
                );
                assert_ne!(backend.vec3_values[&position_address], original_position);
                assert_ne!(backend.mat3_values[&rotation_address], original_rotation);
                let operations_before_stale = backend.operations.len();

                let mut stale = frame(&[]);
                stale.frame_id = 2;
                stale.timestamp_qpc = Duration::from_millis(1_001);
                stale.players = Arc::from([]);
                backend.now = stale.timestamp_qpc;
                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &stale,
                    &settings,
                    &mut backend,
                );

                assert!(receipt.blocked);
                assert!(
                    receipt
                        .error
                        .as_deref()
                        .is_some_and(|error| error.contains("silent camera restored"))
                );
                assert_eq!(backend.mat3_values[&rotation_address], original_rotation);
                assert_ne!(backend.vec3_values[&position_address], original_position);
                assert_eq!(
                    &backend.operations[operations_before_stale..],
                    &[
                        Operation::WriteMat3(rotation_address, original_rotation),
                        Operation::Button(false),
                    ]
                );
            }

            #[test]
            fn replaced_camera_never_restores_through_the_old_address() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 16;
                let (mut backend, _, _) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(&decision, &first, &settings, &mut backend)
                        .silent_redirected
                );
                let operations_before_replacement = backend.operations.len();

                let mut replaced = frame(&[]);
                replaced.frame_id = 2;
                replaced.timestamp_qpc = Duration::from_millis(1_001);
                replaced.camera_address = 200;
                backend.now = replaced.timestamp_qpc;
                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &replaced,
                    &settings,
                    &mut backend,
                );

                assert!(receipt.blocked);
                assert_eq!(
                    receipt.error.as_deref(),
                    Some("redirect target changed before primitive restore")
                );
                assert_eq!(
                    &backend.operations[operations_before_replacement..],
                    &[Operation::Button(false)]
                );
            }

            #[test]
            fn trigger_owns_tick_and_suppresses_aim_output() {
                let frame = frame(&[]);
                let aim = AimDecision {
                    key: frame.players[0].key,
                    part: UniversalAimPart::Head,
                    current_world_point: Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                    world_point: Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                    screen_point: Vec2 { x: 510.0, y: 500.0 },
                    output: UniversalCombatOutputMode::MouseRelative,
                };
                let trigger = TriggerDecision {
                    action: TriggerAction::Press,
                    key: frame.players[0].key,
                    part: UniversalAimPart::Head,
                    character_generation: 1,
                    settings_revision: 3,
                    world_point: aim.world_point,
                    roll: 1,
                    approximate_shape: false,
                };
                let decision = CombatDecision {
                    aim: Some(aim),
                    trigger: Some(trigger),
                    owner: Some(CombatInputOwner::Trigger),
                    ..Default::default()
                };
                let mut backend = FakeBackend::default();

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(receipt.applied);
                assert_eq!(receipt.owner, Some(CombatInputOwner::Trigger));
                assert_eq!(backend.operations, vec![Operation::Button(true)]);
            }

            #[test]
            fn r6_part_alias_survives_dispatch_revalidation() {
                let mut frame = frame(&[]);
                let mut player = frame.players[0].clone();
                let torso = Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                };
                player.parts.insert("Torso".to_string(), torso);
                frame.players = Arc::from([player]);
                let aim = AimDecision {
                    key: frame.players[0].key,
                    part: UniversalAimPart::UpperTorso,
                    current_world_point: torso,
                    world_point: torso,
                    screen_point: frame.anchor,
                    output: UniversalCombatOutputMode::MouseRelative,
                };
                let trigger = TriggerDecision {
                    action: TriggerAction::Press,
                    key: frame.players[0].key,
                    part: UniversalAimPart::UpperTorso,
                    character_generation: frame.players[0].key.generation,
                    settings_revision: frame.settings_revision,
                    world_point: torso,
                    roll: 1,
                    approximate_shape: false,
                };

                assert_eq!(validate_aim(&frame, aim), Ok(()));
                assert_eq!(validate_trigger(&frame, trigger), Ok(()));
            }

            #[test]
            fn stale_generation_never_writes_silent_target() {
                let mut frame = frame(&[PhysicalButtonEvent::Down]);
                let stale = PlayerKey {
                    player_address: 10,
                    generation: 2,
                };
                let decision = CombatDecision {
                    silent: Some(SilentDecision {
                        key: stale,
                        part: UniversalAimPart::Head,
                        character_address: 20,
                        part_address: 30,
                        settings_revision: 3,
                        world_point: Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 10.0,
                        },
                    }),
                    owner: Some(CombatInputOwner::Silent),
                    ..Default::default()
                };
                frame.physical_mouse_down = true;
                let mut backend = FakeBackend::default();

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(receipt.applied);
                assert_eq!(backend.operations, vec![Operation::Button(true)]);
                assert!(
                    !backend
                        .operations
                        .iter()
                        .any(|operation| matches!(operation, Operation::WriteVec3(_, _)))
                );
            }

            #[test]
            fn failed_redirect_replays_physical_click_once() {
                let frame = frame(&[PhysicalButtonEvent::Down]);
                let decision = CombatDecision {
                    silent: Some(SilentDecision {
                        key: frame.players[0].key,
                        part: UniversalAimPart::Head,
                        character_address: 20,
                        part_address: 30,
                        settings_revision: 3,
                        world_point: Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 10.0,
                        },
                    }),
                    owner: Some(CombatInputOwner::Silent),
                    ..Default::default()
                };
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                let mut backend = FakeBackend::default();

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &settings,
                    &mut backend,
                );

                assert!(receipt.applied);
                assert_eq!(backend.operations, vec![Operation::Button(true)]);
            }

            #[test]
            fn redirect_readback_failure_restores_before_replaying_the_click() {
                let frame = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&frame);
                let (mut backend, position_address, original) = silent_backend(&frame);
                backend.vec3_read_failures_after_write.set(1);

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(receipt.applied);
                assert!(receipt.physical_replayed);
                assert!(!receipt.blocked);
                assert_eq!(backend.vec3_values[&position_address], original);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));
                assert_eq!(
                    backend
                        .operations
                        .iter()
                        .filter(|operation| matches!(operation, Operation::WriteVec3(_, _)))
                        .count(),
                    2
                );
            }

            #[test]
            fn redirected_click_failure_restores_before_the_single_replay() {
                let frame = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&frame);
                let (mut backend, position_address, original) = silent_backend(&frame);
                backend.button_failures_remaining = 1;

                let receipt = CombatDispatcher::default().dispatch(
                    &decision,
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(receipt.applied);
                assert!(receipt.physical_replayed);
                assert!(!receipt.blocked);
                assert_eq!(receipt.silent_phase, SilentDispatchPhase::Restored);
                assert_eq!(backend.vec3_values[&position_address], original);
                assert_eq!(backend.button_attempts, 2);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));
            }

            #[test]
            fn silent_reapplies_redirect_when_the_game_overwrites_it_before_restore() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 10;
                let (mut backend, position_address, _) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();

                let started = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
                assert!(started.silent_redirected);
                let redirect = backend.vec3_values[&position_address];
                backend.vec3_values.insert(
                    position_address,
                    Vec3 {
                        x: 90.0,
                        y: 80.0,
                        z: 70.0,
                    },
                );

                let mut waiting = frame(&[]);
                waiting.frame_id = 2;
                waiting.timestamp_qpc = Duration::from_millis(1_001);
                backend.now = waiting.timestamp_qpc;
                let maintained = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &waiting,
                    &settings,
                    &mut backend,
                );

                assert!(maintained.applied);
                assert!(maintained.silent_redirected);
                assert_eq!(maintained.owner, Some(CombatInputOwner::Silent));
                assert_eq!(backend.vec3_values[&position_address], redirect);
                assert_eq!(
                    backend.operations.last(),
                    Some(&Operation::WriteVec3(position_address, redirect))
                );
            }

            #[test]
            fn physical_release_waits_until_silent_restore_finishes() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 10;
                let (mut backend, position_address, original) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();

                let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
                assert!(redirected.silent_redirected);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(true)));

                let mut release_frame = frame(&[PhysicalButtonEvent::Up]);
                release_frame.frame_id = 2;
                release_frame.timestamp_qpc = Duration::from_millis(1_001);
                backend.now = release_frame.timestamp_qpc;
                let restored = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &release_frame,
                    &settings,
                    &mut backend,
                );
                assert_eq!(restored.owner, Some(CombatInputOwner::EmergencyRestore));
                assert!(restored.silent_restored);
                assert_eq!(backend.vec3_values[&position_address], original);
                assert_eq!(
                    backend.operations.last(),
                    Some(&Operation::WriteVec3(position_address, original))
                );

                let mut replay_frame = frame(&[]);
                replay_frame.frame_id = 3;
                replay_frame.timestamp_qpc = Duration::from_millis(1_002);
                backend.now = replay_frame.timestamp_qpc;
                let replayed = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &replay_frame,
                    &settings,
                    &mut backend,
                );
                assert_eq!(replayed.owner, Some(CombatInputOwner::PhysicalReplay));
                assert!(replayed.physical_replayed);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
            }

            #[test]
            fn transition_memory_restore_keeps_the_v2_physical_claim_until_full_cleanup() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                let (mut backend, position_address, original) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();
                let redirected = dispatcher.dispatch(&decision, &first, &settings, &mut backend);
                assert!(redirected.silent_redirected);
                let button_operations = backend
                    .operations
                    .iter()
                    .filter(|operation| matches!(operation, Operation::Button(_)))
                    .count();

                let memory = dispatcher.restore_memory(&first.players, &mut backend);

                assert!(memory.silent_restored);
                assert_eq!(backend.vec3_values[&position_address], original);
                assert!(dispatcher.physical_mouse_down());
                assert_eq!(
                    backend
                        .operations
                        .iter()
                        .filter(|operation| matches!(operation, Operation::Button(_)))
                        .count(),
                    button_operations
                );

                let cleanup = dispatcher.emergency_restore(&first.players, &mut backend);

                assert!(!cleanup.blocked);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
                assert!(!dispatcher.physical_mouse_down());
            }

            #[test]
            fn settings_change_restores_before_any_new_output() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 16;
                let (mut backend, position_address, original) = silent_backend(&first);
                let rotation_address = first.camera_address + offsets::camera::__rotation;
                let original_rotation = backend.mat3_values[&rotation_address];
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(&decision, &first, &settings, &mut backend)
                        .silent_redirected
                );
                let operations_before_restore = backend.operations.len();

                let mut changed = frame(&[]);
                changed.frame_id = 2;
                changed.settings_revision = 4;
                changed.timestamp_qpc = Duration::from_millis(1_001);
                backend.revision = 4;
                backend.now = changed.timestamp_qpc;
                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &changed,
                    &settings,
                    &mut backend,
                );

                assert_eq!(receipt.owner, Some(CombatInputOwner::EmergencyRestore));
                assert!(receipt.silent_restored);
                assert_eq!(backend.vec3_values[&position_address], original);
                assert_eq!(
                    &backend.operations[operations_before_restore..],
                    &[
                        Operation::WriteMat3(rotation_address, original_rotation),
                        Operation::WriteVec3(position_address, original),
                    ]
                );
            }

            #[test]
            fn restore_blocks_after_three_failures() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 0;
                let (mut backend, _, _) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(&decision, &first, &settings, &mut backend)
                        .silent_redirected
                );
                let writes_before_restore = backend.vec3_write_attempts;
                backend.fail_vec3_write = true;

                for frame_id in 2..4 {
                    let mut retry = frame(&[]);
                    retry.frame_id = frame_id;
                    retry.timestamp_qpc = Duration::from_millis(1_000 + frame_id);
                    backend.now = retry.timestamp_qpc;
                    let receipt = dispatcher.dispatch(
                        &CombatDecision::default(),
                        &retry,
                        &settings,
                        &mut backend,
                    );
                    assert_eq!(receipt.silent_phase, SilentDispatchPhase::Restoring);
                    assert!(!receipt.blocked);
                }
                let mut final_retry = frame(&[]);
                final_retry.frame_id = 4;
                final_retry.timestamp_qpc = Duration::from_millis(1_004);
                backend.now = final_retry.timestamp_qpc;
                let blocked = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &final_retry,
                    &settings,
                    &mut backend,
                );

                assert!(blocked.blocked);
                assert_eq!(blocked.silent_phase, SilentDispatchPhase::Blocked);
                assert_eq!(backend.vec3_write_attempts - writes_before_restore, 3);
                assert!(dispatcher.blocked());
                backend.fail_vec3_write = false;
                let restored = dispatcher.emergency_restore(&first.players, &mut backend);
                assert!(restored.silent_restored);
                assert!(!restored.blocked);
                assert!(dispatcher.silent.is_none());
            }

            #[test]
            fn repeated_frame_replays_physical_event_exactly_once() {
                let frame = frame(&[PhysicalButtonEvent::Down]);
                let mut backend = FakeBackend::default();
                let mut dispatcher = CombatDispatcher::default();

                let first = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );
                let repeated = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(first.physical_replayed);
                assert!(!repeated.physical_replayed);
                assert_eq!(backend.operations, vec![Operation::Button(true)]);
            }

            #[test]
            fn stale_same_owner_claim_is_reconciled_before_queued_down_retries() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let mut backend = FakeBackend::default();
                backend.button_outcomes = VecDeque::from([
                    PrimaryMouseDispatch::Reconciled,
                    PrimaryMouseDispatch::Applied,
                ]);
                let mut dispatcher = CombatDispatcher::default();

                let reconciled = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &first,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(!reconciled.applied);
                assert_eq!(
                    reconciled.error.as_deref(),
                    Some("stale v2 primary mouse claim was released for retry")
                );
                assert!(!dispatcher.release_pending);
                assert_eq!(
                    dispatcher.pending_events,
                    VecDeque::from([PhysicalButtonEvent::Down])
                );
                assert!(backend.operations.is_empty());

                let mut retry = first.clone();
                retry.frame_id = 2;
                retry.physical_events = Arc::from([]);
                let applied = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &retry,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(applied.applied);
                assert!(applied.physical_replayed);
                assert!(dispatcher.pending_events.is_empty());
                assert!(dispatcher.physical_down);
                assert_eq!(backend.operations, vec![Operation::Button(true)]);
            }

            #[test]
            fn foreign_primary_contention_preserves_queued_down_without_release_state() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let mut backend = FakeBackend::default();
                backend.button_outcomes = VecDeque::from([PrimaryMouseDispatch::Busy(Some(
                    crate::platform::platform_input::PrimaryInputOwner::Legacy,
                ))]);
                let mut dispatcher = CombatDispatcher::default();

                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &first,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(!receipt.applied);
                assert!(
                    receipt
                        .error
                        .as_deref()
                        .is_some_and(|error| error.contains("Legacy"))
                );
                assert!(!dispatcher.release_pending);
                assert!(!dispatcher.physical_down);
                assert_eq!(
                    dispatcher.pending_events,
                    VecDeque::from([PhysicalButtonEvent::Down])
                );
                assert!(backend.operations.is_empty());
            }

            #[test]
            fn foreign_release_mismatch_clears_only_stale_v2_state_once() {
                let current = frame(&[PhysicalButtonEvent::Up]);
                let mut backend = FakeBackend::default();
                backend.button_outcomes = VecDeque::from([PrimaryMouseDispatch::Foreign(
                    crate::platform::platform_input::PrimaryInputOwner::Legacy,
                )]);
                let mut dispatcher = CombatDispatcher {
                    physical_down: true,
                    ..Default::default()
                };

                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &current,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(!receipt.applied);
                assert_eq!(
                    receipt.error.as_deref(),
                    Some("v2 mouse state disagreed with the primary input claim")
                );
                assert!(!dispatcher.physical_down);
                assert!(!dispatcher.trigger_down);
                assert!(!dispatcher.release_pending);
                assert!(dispatcher.pending_events.is_empty());
                assert!(backend.operations.is_empty());
            }

            #[test]
            fn transition_handoff_keeps_every_queued_hook_event_in_order() {
                let mut dispatcher = CombatDispatcher {
                    pending_events: VecDeque::from([
                        PhysicalButtonEvent::Down,
                        PhysicalButtonEvent::Up,
                        PhysicalButtonEvent::Down,
                    ]),
                    ..Default::default()
                };

                let events = dispatcher.take_transition_events();

                assert_eq!(
                    events,
                    VecDeque::from([
                        PhysicalButtonEvent::Down,
                        PhysicalButtonEvent::Up,
                        PhysicalButtonEvent::Down,
                    ])
                );
                assert!(dispatcher.pending_events.is_empty());
                for event in events {
                    dispatcher.transition_event_applied(event);
                }
                assert!(dispatcher.physical_down);
            }

            #[test]
            fn process_change_never_restores_through_stale_address() {
                let first = frame(&[PhysicalButtonEvent::Down]);
                let decision = silent_decision(&first);
                let mut settings = UniversalCombatSettingsV2::default();
                settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
                settings.silent.redirect_hold_ms = 16;
                let (mut backend, _, _) = silent_backend(&first);
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(&decision, &first, &settings, &mut backend)
                        .silent_redirected
                );
                let writes_before_change = backend.vec3_write_attempts;

                let mut replaced = frame(&[]);
                replaced.frame_id = 2;
                replaced.process.generation = 5;
                replaced.process.image_identity = 10;
                backend.identity = replaced.process;
                backend.now = Duration::from_millis(1_001);
                let receipt = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &replaced,
                    &settings,
                    &mut backend,
                );

                assert!(receipt.blocked);
                assert_eq!(receipt.owner, Some(CombatInputOwner::EmergencyRestore));
                assert_eq!(backend.vec3_write_attempts, writes_before_change);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
            }

            #[test]
            fn camera_replacement_resets_mouse_calibration() {
                let initial = frame(&[]);
                let mut dispatcher = CombatDispatcher {
                    process: Some(initial.process),
                    settings_revision: Some(initial.settings_revision),
                    camera_address: initial.camera_address,
                    calibration_ready: true,
                    degrees_per_count: Vec2 { x: 0.7, y: 0.8 },
                    ..Default::default()
                };
                let mut replaced = initial.clone();
                replaced.frame_id = 2;
                replaced.camera_address = 200;
                let mut backend = FakeBackend::default();

                dispatcher.dispatch(
                    &CombatDecision::default(),
                    &replaced,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );

                assert!(!dispatcher.calibration_ready);
                assert_eq!(
                    dispatcher.degrees_per_count,
                    Vec2 {
                        x: __initial_degrees_per_count,
                        y: __initial_degrees_per_count,
                    }
                );
            }

            #[test]
            fn viewport_mode_focus_and_sensitivity_changes_reset_mouse_calibration() {
                let initial = frame(&[]);
                let mut dispatcher = CombatDispatcher {
                    process: Some(initial.process),
                    settings_revision: Some(initial.settings_revision),
                    camera_address: initial.camera_address,
                    viewport_anchor_mode: Some(ViewportAnchorMode::Free),
                    calibration_ready: true,
                    degrees_per_count: Vec2 { x: 0.7, y: 0.8 },
                    ..Default::default()
                };
                let mut captured = initial.clone();
                captured.frame_id = 2;
                captured.viewport_anchor_mode = ViewportAnchorMode::Captured;
                let mut backend = FakeBackend::default();

                dispatcher.dispatch(
                    &CombatDecision::default(),
                    &captured,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );
                assert!(!dispatcher.calibration_ready);

                dispatcher.calibration_ready = true;
                let lost_focus = CombatDecision {
                    drop_reason: Some(CombatDropReason::FocusLost),
                    ..Default::default()
                };
                let mut focused_frame = captured.clone();
                focused_frame.frame_id = 3;
                dispatcher.dispatch(
                    &lost_focus,
                    &focused_frame,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );
                assert!(!dispatcher.calibration_ready);

                dispatcher.calibration_ready = true;
                let mut sensitive = UniversalCombatSettingsV2::default();
                sensitive.aimbot.output.sensitivity = 2.0;
                focused_frame.frame_id = 4;
                dispatcher.dispatch(
                    &CombatDecision::default(),
                    &focused_frame,
                    &sensitive,
                    &mut backend,
                );
                assert!(!dispatcher.calibration_ready);
                assert_eq!(
                    dispatcher.degrees_per_count,
                    Vec2 {
                        x: __initial_degrees_per_count / 2.0,
                        y: __initial_degrees_per_count / 2.0,
                    }
                );
            }

            #[test]
            fn failed_button_dispatch_forces_release_before_any_later_output() {
                let first = frame(&[]);
                let trigger = TriggerDecision {
                    action: TriggerAction::Press,
                    key: first.players[0].key,
                    part: UniversalAimPart::Head,
                    character_generation: first.players[0].key.generation,
                    settings_revision: first.settings_revision,
                    world_point: first.players[0].parts["Head"],
                    roll: 1,
                    approximate_shape: false,
                };
                let press = CombatDecision {
                    trigger: Some(trigger),
                    owner: Some(CombatInputOwner::Trigger),
                    ..Default::default()
                };
                let mut backend = FakeBackend::default();
                let mut dispatcher = CombatDispatcher::default();
                assert!(
                    dispatcher
                        .dispatch(
                            &press,
                            &first,
                            &UniversalCombatSettingsV2::default(),
                            &mut backend,
                        )
                        .applied
                );

                let mut second = first.clone();
                second.frame_id = 2;
                let release = CombatDecision {
                    trigger: Some(TriggerDecision {
                        action: TriggerAction::Release,
                        ..trigger
                    }),
                    owner: Some(CombatInputOwner::Trigger),
                    ..Default::default()
                };
                backend.fail_button = true;
                let failed = dispatcher.dispatch(
                    &release,
                    &second,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );
                assert!(!failed.applied);
                assert!(dispatcher.release_pending);

                let mut recovery = second.clone();
                recovery.frame_id = 3;
                backend.fail_button = false;
                let released = dispatcher.dispatch(
                    &CombatDecision::default(),
                    &recovery,
                    &UniversalCombatSettingsV2::default(),
                    &mut backend,
                );
                assert_eq!(released.owner, Some(CombatInputOwner::EmergencyRestore));
                assert!(released.applied);
                assert!(!dispatcher.trigger_down);
                assert!(!dispatcher.release_pending);
                assert_eq!(backend.operations.last(), Some(&Operation::Button(false)));
            }

            #[test]
            fn camera_response_uses_the_axis_that_contains_the_error() {
                assert_eq!(camera_response_ms(30.0, 0.0, 90.0, 110.0), 90.0);
                assert_eq!(camera_response_ms(0.0, -20.0, 90.0, 110.0), 110.0);
                assert_eq!(camera_response_ms(10.0, 10.0, 90.0, 110.0), 100.0);
            }

            #[test]
            fn vd_aim_calibration_rejects_physical_motion_between_samples() {
                let mut current = frame(&[]);
                current.aim_mouse = Some(AimMouse {
                    sequence: 4,
                    moved: false,
                    count_limit: None,
                });
                let mut dispatcher = CombatDispatcher::default();
                let original = dispatcher.degrees_per_count;
                dispatcher.calibration = Some(MouseCalibrationSample {
                    process: current.process,
                    settings_revision: current.settings_revision,
                    camera_address: current.camera_address,
                    yaw_degrees: 15.0,
                    pitch_degrees: 5.0,
                    x_counts: 10,
                    y_counts: 5,
                    physical_sequence: Some(2),
                });
                dispatcher.update_mouse_calibration(&current);
                assert_eq!(dispatcher.degrees_per_count, original);
                assert!(!dispatcher.calibration_ready);
                assert!(dispatcher.calibration.is_none());
            }

            #[test]
            fn vd_aim_calibration_counts_every_output_before_the_next_camera_sample() {
                let mut current = frame(&[]);
                current.camera_rotation = Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                };
                current.aim_mouse = Some(AimMouse {
                    sequence: 2,
                    moved: false,
                    count_limit: None,
                });
                let mut settings = UniversalCombatSettingsV2::default();
                settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
                let aim = AimDecision {
                    key: current.players[0].key,
                    part: UniversalAimPart::Head,
                    current_world_point: current.players[0].parts["Head"],
                    world_point: Vec3 {
                        x: 20.0,
                        y: 5.0,
                        z: -50.0,
                    },
                    screen_point: Vec2 { x: 600.0, y: 350.0 },
                    output: UniversalCombatOutputMode::MouseRelative,
                };
                let mut dispatcher = CombatDispatcher::default();
                let mut backend = FakeBackend::default();
                for _ in 0..3 {
                    dispatcher.update_mouse_calibration(&current);
                    assert!(
                        dispatcher
                            .dispatch_mouse(&current, &settings, &mut backend, aim)
                            .unwrap()
                    );
                }
                let counts = backend.operations.iter().fold((0, 0), |(x, y), operation| {
                    let Operation::Move(dx, dy) = operation else {
                        panic!("unexpected input");
                    };
                    (x + dx, y + dy)
                });
                let sample = dispatcher.calibration.as_ref().unwrap();
                assert_eq!((sample.x_counts, sample.y_counts), counts);
                assert!(!dispatcher.calibration_ready);
                current.camera_rotation =
                    look_at_rotation(current.camera_position, aim.world_point).unwrap();
                current.viewport_generation += 1;
                dispatcher.update_mouse_calibration(&current);
                assert!(dispatcher.calibration.is_none());
                assert!(dispatcher.calibration_ready);
            }

            #[test]
            fn mouse_calibration_counts_outputs_while_the_game_camera_is_unchanged() {
                for sequence in [None, Some(2)] {
                    let mut current = frame(&[]);
                    current.camera_rotation = Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    };
                    current.aim_mouse = sequence.map(|sequence| AimMouse {
                        sequence,
                        moved: false,
                        count_limit: None,
                    });
                    let mut settings = UniversalCombatSettingsV2::default();
                    settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::Snap;
                    let aim = AimDecision {
                        key: current.players[0].key,
                        part: UniversalAimPart::Head,
                        current_world_point: current.players[0].parts["Head"],
                        world_point: Vec3 {
                            x: 20.0,
                            y: 5.0,
                            z: -50.0,
                        },
                        screen_point: Vec2 { x: 600.0, y: 350.0 },
                        output: UniversalCombatOutputMode::MouseRelative,
                    };
                    let mut dispatcher = CombatDispatcher::default();
                    let original = dispatcher.degrees_per_count;
                    let mut backend = FakeBackend::default();
                    for _ in 0..4 {
                        current.viewport_generation += 1;
                        dispatcher.update_mouse_calibration(&current);
                        assert!(
                            dispatcher
                                .dispatch_mouse(&current, &settings, &mut backend, aim)
                                .unwrap()
                        );
                    }
                    let counts = backend.operations.iter().fold((0, 0), |(x, y), operation| {
                        let Operation::Move(dx, dy) = operation else {
                            panic!("unexpected input");
                        };
                        (x + dx, y + dy)
                    });
                    let sample = dispatcher.calibration.unwrap();
                    assert_eq!((sample.x_counts, sample.y_counts), counts, "{sequence:?}");
                    assert!(!dispatcher.calibration_ready);
                    current.camera_rotation =
                        look_at_rotation(current.camera_position, aim.world_point).unwrap();
                    current.viewport_generation += 1;
                    let (yaw, pitch) = camera_angles(current.camera_rotation).unwrap();
                    dispatcher.update_mouse_calibration(&current);
                    assert!(dispatcher.calibration.is_none());
                    assert!(dispatcher.calibration_ready);
                    let expected_x = original.x * 0.8
                        + wrap_degrees(yaw - sample.yaw_degrees).abs()
                            / counts.0.unsigned_abs() as f32
                            * 0.2;
                    let expected_y = original.y * 0.8
                        + (pitch - sample.pitch_degrees).abs() / counts.1.unsigned_abs() as f32
                            * 0.2;
                    assert!((dispatcher.degrees_per_count.x - expected_x).abs() < 0.00001);
                    assert!((dispatcher.degrees_per_count.y - expected_y).abs() < 0.00001);
                }
            }

            #[test]
            fn vd_aim_assist_never_exceeds_the_current_physical_count_budget() {
                let mut current = frame(&[]);
                current.camera_rotation = Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                };
                let mut settings = UniversalCombatSettingsV2::default();
                settings.aimbot.output.smoothing.method = UniversalSmoothingMethod::CriticalSpring;
                let aim = AimDecision {
                    key: current.players[0].key,
                    part: UniversalAimPart::Head,
                    current_world_point: current.players[0].parts["Head"],
                    world_point: Vec3 {
                        x: 100.0,
                        y: 40.0,
                        z: -50.0,
                    },
                    screen_point: Vec2 { x: 700.0, y: 300.0 },
                    output: UniversalCombatOutputMode::MouseRelative,
                };
                let mut dispatcher = CombatDispatcher::default();
                for budget in [0.0, 0.4, 1.0, 4.8, 12.0, 0.0] {
                    let mut backend = FakeBackend::default();
                    current.aim_mouse = Some(AimMouse {
                        sequence: 2,
                        moved: budget > 0.0,
                        count_limit: Some(budget),
                    });
                    let applied = dispatcher
                        .dispatch_mouse(&current, &settings, &mut backend, aim)
                        .unwrap();
                    assert_eq!(applied, budget >= 1.0);
                    for operation in backend.operations {
                        let Operation::Move(x, y) = operation else {
                            panic!("aim emitted a non-motion input");
                        };
                        assert!(
                            (x as f32).hypot(y as f32) <= budget,
                            "{x},{y} exceeds {budget}"
                        );
                    }
                    if budget > 0.0 {
                        assert!(dispatcher.calibration.is_none());
                    }
                    assert_eq!(dispatcher.mouse_remainder, Vec2::default());
                }
            }

            #[test]
            fn every_input_loss_reason_releases_trigger_before_new_output() {
                let reasons = [
                    CombatDropReason::FocusLost,
                    CombatDropReason::AuthenticationLost,
                    CombatDropReason::InputBlocked,
                    CombatDropReason::MenuOpen,
                    CombatDropReason::InvalidProcess,
                ];

                for reason in reasons {
                    let first = frame(&[]);
                    let trigger = TriggerDecision {
                        action: TriggerAction::Press,
                        key: first.players[0].key,
                        part: UniversalAimPart::Head,
                        character_generation: first.players[0].key.generation,
                        settings_revision: first.settings_revision,
                        world_point: first.players[0].parts["Head"],
                        roll: 1,
                        approximate_shape: false,
                    };
                    let mut backend = FakeBackend::default();
                    let mut dispatcher = CombatDispatcher::default();
                    let pressed = dispatcher.dispatch(
                        &CombatDecision {
                            trigger: Some(trigger),
                            owner: Some(CombatInputOwner::Trigger),
                            ..Default::default()
                        },
                        &first,
                        &UniversalCombatSettingsV2::default(),
                        &mut backend,
                    );
                    assert!(pressed.applied);

                    let mut lost = first.clone();
                    lost.frame_id = 2;
                    let released = dispatcher.dispatch(
                        &CombatDecision {
                            aim: Some(AimDecision {
                                key: first.players[0].key,
                                part: UniversalAimPart::Head,
                                current_world_point: first.players[0].parts["Head"],
                                world_point: first.players[0].parts["Head"],
                                screen_point: Vec2 { x: 520.0, y: 500.0 },
                                output: UniversalCombatOutputMode::MouseRelative,
                            }),
                            owner: Some(CombatInputOwner::RelativeMouse),
                            drop_reason: Some(reason),
                            ..Default::default()
                        },
                        &lost,
                        &UniversalCombatSettingsV2::default(),
                        &mut backend,
                    );

                    assert_eq!(released.owner, Some(CombatInputOwner::EmergencyRestore));
                    assert!(released.applied);
                    assert!(!dispatcher.trigger_down);
                    assert_eq!(
                        backend.operations,
                        vec![Operation::Button(true), Operation::Button(false)]
                    );
                }
            }
        }
    }
}

#[cfg(test)]
pub(in crate::games::universal::engine) use combat_input::hook_ignores;
use combat_input::*;
pub use combat_types::*;
pub(crate) use control::CameraAccess;
#[cfg(test)]
pub use control::CombatShadowDiffDto;
pub use control::{CombatShadowReason, UniversalActivity, UniversalEngine, UniversalStateDto};
#[cfg(test)]
pub(in crate::games::universal::engine) use control::{
    redirect_point, restore_retry_allowed, silent_identity_matches, smooth_axis_factor,
    smooth_axis_factor_dt,
};
pub use dispatch::DispatchReceipt;
pub(crate) use dispatch::SilentDispatchPhase;
pub(crate) use dispatch::{CombatDispatcher, RuntimeDispatchBackend};

/**begin current target point */
pub(crate) fn current_part(player: &PlayerData, part: UniversalAimPart) -> Option<Vec3> {
    part_names(part)?.iter().find_map(|name| {
        player
            .parts
            .get(*name)
            .copied()
            .filter(|value| finite_vec3(*value))
    })
}

#[derive(Clone, Copy, Debug)]
struct MotionSample {
    sequence: u64,
    timestamp: Duration,
    position: Vec3,
}

#[derive(Clone, Debug, Default)]
struct MotionHistory {
    samples: VecDeque<MotionSample>,
}

#[derive(Clone, Copy, Debug, Default)]
struct AirFallbackState {
    airborne: bool,
    stable_since: Option<Duration>,
    stable_y: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct MotionEstimate {
    raw_velocity: Option<Vec3>,
    history_velocity: Option<Vec3>,
    acceleration: Option<Vec3>,
    resolved_velocity: Option<Vec3>,
    confidence: f32,
    raw_velocity_rejected: bool,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    player_index: usize,
    key: PlayerKey,
    priority: bool,
    part: UniversalAimPart,
    current_world: Vec3,
    current_screen: Vec2,
    anchor: Vec2,
    fov_metric: f32,
    visible: Option<bool>,
    score: TargetScoreDto,
}

#[derive(Clone, Copy, Debug)]
struct TargetLock {
    key: PlayerKey,
    part: UniversalAimPart,
    acquired_at: Duration,
    visibility_verified: bool,
}

#[derive(Clone, Copy, Debug)]
struct Challenge {
    key: PlayerKey,
    part: UniversalAimPart,
    started_at: Duration,
}

#[derive(Clone, Copy, Debug, Default)]
struct Debounce {
    started_at: Option<Duration>,
    samples: u8,
    last_sequence: u64,
}

#[derive(Clone, Debug, Default)]
struct TargetState {
    target_lock: Option<TargetLock>,
    challenge: Option<Challenge>,
    outside_fov: Debounce,
    occluded: Debounce,
    reacquire_blocked: bool,
    challenger_margin: Option<f32>,
    lock_event: Option<CombatLockEvent>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerPhase {
    #[default]
    Idle,
    Armed,
    Dwelling,
    Ready,
    Fired,
    Cooldown,
}

#[derive(Clone, Copy, Debug, Default)]
struct TriggerRuntime {
    phase: UniversalTriggerPhase,
    key: Option<PlayerKey>,
    part: Option<UniversalAimPart>,
    settings_revision: u64,
    started_at: Duration,
    pressed_at: Duration,
    cooldown_until: Duration,
    delay_ms: u16,
    roll: u8,
    visibility: Option<bool>,
    shape_signature: u64,
}

#[derive(Default)]
pub(crate) struct TargetingEngine {
    histories: HashMap<PlayerKey, MotionHistory>,
    air_states: HashMap<PlayerKey, AirFallbackState>,
    aim_state: TargetState,
    silent_state: TargetState,
    trigger_state: TargetState,
    trigger_runtime: TriggerRuntime,
    trigger_acquisition: u64,
    last_process: Option<CombatProcessIdentity>,
    last_settings_revision: Option<u64>,
    last_activation_epoch: Option<u64>,
    dispatch_latency_ms: f32,
    motion_target: Option<(PlayerKey, UniversalAimPart)>,
}

mod channel {
    use super::*;

    impl TargetingEngine {
        pub(super) fn evaluate_channel(
            &mut self,
            channel: TargetChannel,
            frame: &CombatFrame,
            targeting: &UniversalTargetingSettings,
            activation_epoch: u64,
            screen_only: bool,
        ) -> Result<Option<FeatureEvaluation>, CombatDropReason> {
            if targeting.wallcheck && !frame.capabilities.visibility {
                return Err(CombatDropReason::VisibilityStale);
            }
            let visibility_stale = targeting.wallcheck
                && (frame.visibility_generation == 0
                    || frame
                        .timestamp_qpc
                        .saturating_sub(frame.visibility_timestamp_qpc)
                        > Duration::from_millis(50));
            let closest_shape_point = matches!(channel, TargetChannel::Trigger);
            let selected = {
                let state = match channel {
                    TargetChannel::Aim => &mut self.aim_state,
                    TargetChannel::Silent => &mut self.silent_state,
                    TargetChannel::Trigger => &mut self.trigger_state,
                };
                state.lock_event = None;
                if targeting.sticky {
                    Self::select_sticky(
                        state,
                        frame,
                        targeting,
                        activation_epoch,
                        &self.air_states,
                        closest_shape_point,
                        screen_only,
                    )
                } else {
                    *state = TargetState::default();
                    let selected = best_candidate(
                        frame,
                        targeting,
                        activation_epoch,
                        true,
                        true,
                        &self.air_states,
                        closest_shape_point,
                        screen_only,
                    )
                    .or_else(|| {
                        targeting.wallcheck.then(|| {
                            best_candidate(
                                frame,
                                targeting,
                                activation_epoch,
                                true,
                                false,
                                &self.air_states,
                                closest_shape_point,
                                screen_only,
                            )
                        })?
                    });
                    if let Some(selected) = selected
                        && targeting.wallcheck
                        && selected.visible != Some(true)
                    {
                        Self::set_lock(
                            state,
                            selected,
                            frame.timestamp_qpc,
                            CombatLockEvent::Acquired,
                        );
                    }
                    selected
                }
            };
            let Some(candidate) = selected else {
                return Ok(None);
            };
            if visibility_stale || (targeting.wallcheck && candidate.visible != Some(true)) {
                return if visibility_stale {
                    Err(CombatDropReason::VisibilityStale)
                } else {
                    Ok(None)
                };
            }
            let player = &frame.players[candidate.player_index];
            let estimate = self.motion_estimate(player, frame, &targeting.motion);
            let (mut predicted_world, mut timing, mut trajectory_screen) = predict_target(
                candidate.current_world,
                estimate,
                frame,
                targeting,
                self.dispatch_latency_ms,
            )?;
            let mut predicted_screen = world_to_screen(
                predicted_world,
                frame.matrix,
                frame.bounds.width as f32,
                frame.bounds.height as f32,
            )
            .ok_or(CombatDropReason::InvalidPrediction)?;
            let aim_prediction_offscreen = matches!(channel, TargetChannel::Aim)
                && (predicted_screen.x < 0.0
                    || predicted_screen.y < 0.0
                    || predicted_screen.x > frame.bounds.width as f32
                    || predicted_screen.y > frame.bounds.height as f32);
            if targeting.wallcheck || aim_prediction_offscreen {
                predicted_world = candidate.current_world;
                predicted_screen = candidate.current_screen;
                timing.effective_lead_ms = 0.0;
                trajectory_screen = [None; 17];
            }
            let state = match channel {
                TargetChannel::Aim => &self.aim_state,
                TargetChannel::Silent => &self.silent_state,
                TargetChannel::Trigger => &self.trigger_state,
            };
            let lock_age_ms = state
                .target_lock
                .filter(|locked| locked.key == candidate.key)
                .map(|locked| duration_ms(frame.timestamp_qpc.saturating_sub(locked.acquired_at)));
            Ok(Some(FeatureEvaluation {
                candidate,
                predicted_world,
                predicted_screen,
                estimate,
                timing,
                trajectory_screen,
                lock_age_ms,
                challenger_margin: state.challenger_margin,
                challenger_dwell_ms: state.challenge.map(|challenge| {
                    duration_ms(frame.timestamp_qpc.saturating_sub(challenge.started_at))
                }),
                lock_event: state.lock_event,
                fov_unit: targeting.fov.unit,
                fov_anchor: targeting.fov.anchor,
            }))
        }

        pub(super) fn update_trigger(
            &mut self,
            frame: &CombatFrame,
            settings: &UniversalCombatSettingsV2,
            evaluation: FeatureEvaluation,
            silent_active: bool,
        ) -> Option<TriggerDecision> {
            let trigger = &settings.trigger;
            let player = &frame.players[evaluation.candidate.player_index];
            let Some(shape) = predicted_shape_test(
                player,
                evaluation.candidate.part,
                evaluation.predicted_world,
                frame,
                trigger.hit_test,
                trigger.precision,
                evaluation.candidate.anchor,
                trigger.world_scale,
                trigger.screen_padding_px,
            ) else {
                if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                    self.trigger_runtime = TriggerRuntime {
                        phase: UniversalTriggerPhase::Armed,
                        ..Default::default()
                    };
                }
                return self.pending_trigger_release(frame, trigger);
            };
            if !shape.contains {
                if self.trigger_runtime.phase != UniversalTriggerPhase::Fired {
                    self.trigger_runtime = TriggerRuntime {
                        phase: UniversalTriggerPhase::Armed,
                        ..Default::default()
                    };
                }
                return self.pending_trigger_release(frame, trigger);
            }
            if self.trigger_runtime.phase == UniversalTriggerPhase::Cooldown {
                if frame.timestamp_qpc < self.trigger_runtime.cooldown_until {
                    return None;
                }
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }
            if self.trigger_runtime.phase == UniversalTriggerPhase::Fired {
                return self.pending_trigger_release(frame, trigger);
            }
            let same_target = self.trigger_runtime.key == Some(evaluation.candidate.key)
                && self.trigger_runtime.part == Some(evaluation.candidate.part)
                && self.trigger_runtime.settings_revision == frame.settings_revision
                && self.trigger_runtime.visibility == evaluation.candidate.visible
                && self.trigger_runtime.shape_signature == shape.signature;
            if !same_target
                || matches!(
                    self.trigger_runtime.phase,
                    UniversalTriggerPhase::Idle | UniversalTriggerPhase::Armed
                )
            {
                self.trigger_acquisition = self.trigger_acquisition.wrapping_add(1).max(1);
                let delay_ms = trigger_delay_ms(
                    trigger,
                    evaluation.candidate.key,
                    frame.settings_revision,
                    self.trigger_acquisition,
                );
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Dwelling,
                    key: Some(evaluation.candidate.key),
                    part: Some(evaluation.candidate.part),
                    settings_revision: frame.settings_revision,
                    started_at: frame.timestamp_qpc,
                    delay_ms,
                    visibility: evaluation.candidate.visible,
                    shape_signature: shape.signature,
                    roll: deterministic_roll(
                        evaluation.candidate.key,
                        frame.settings_revision ^ self.trigger_acquisition.rotate_left(23),
                        0xA7_0C,
                    ),
                    ..Default::default()
                };
            }
            if frame
                .timestamp_qpc
                .saturating_sub(self.trigger_runtime.started_at)
                < Duration::from_millis(self.trigger_runtime.delay_ms.into())
                || frame.physical_mouse_down
                || silent_active
            {
                return None;
            }
            if self.trigger_runtime.roll > trigger.fire_chance {
                self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
                self.trigger_runtime.cooldown_until =
                    frame.timestamp_qpc + Duration::from_millis(trigger.cooldown_ms.into());
                return None;
            }
            self.trigger_runtime.phase = UniversalTriggerPhase::Ready;
            self.trigger_runtime.pressed_at = frame.timestamp_qpc;
            Some(TriggerDecision {
                action: TriggerAction::Press,
                key: evaluation.candidate.key,
                part: evaluation.candidate.part,
                character_generation: evaluation.candidate.key.generation,
                settings_revision: frame.settings_revision,
                world_point: evaluation.predicted_world,
                roll: self.trigger_runtime.roll,
                approximate_shape: shape.approximate,
            })
        }

        pub(super) fn pending_trigger_release(
            &mut self,
            frame: &CombatFrame,
            settings: &crate::settings::UniversalTriggerSettings,
        ) -> Option<TriggerDecision> {
            if self.trigger_runtime.phase != UniversalTriggerPhase::Fired
                || frame
                    .timestamp_qpc
                    .saturating_sub(self.trigger_runtime.pressed_at)
                    < Duration::from_millis(settings.release_ms.into())
            {
                return None;
            }
            let key = self.trigger_runtime.key?;
            let part = self.trigger_runtime.part?;
            self.trigger_runtime.cooldown_until =
                frame.timestamp_qpc + Duration::from_millis(settings.cooldown_ms.into());
            Some(TriggerDecision {
                action: TriggerAction::Release,
                key,
                part,
                character_generation: key.generation,
                settings_revision: self.trigger_runtime.settings_revision,
                world_point: Vec3::default(),
                roll: self.trigger_runtime.roll,
                approximate_shape: false,
            })
        }

        pub(crate) fn reset(&mut self, _reason: ResetReason) {
            self.histories.clear();
            self.air_states.clear();
            self.aim_state = TargetState::default();
            self.silent_state = TargetState::default();
            self.trigger_state = TargetState::default();
            self.trigger_runtime = TriggerRuntime::default();
            self.trigger_acquisition = 0;
            self.last_process = None;
            self.last_settings_revision = None;
            self.last_activation_epoch = None;
            self.dispatch_latency_ms = 0.0;
            self.motion_target = None;
        }

        pub(crate) fn locked_target(&self) -> Option<(PlayerKey, UniversalAimPart)> {
            self.aim_state
                .target_lock
                .or(self.silent_state.target_lock)
                .or(self.trigger_state.target_lock)
                .map(|locked| (locked.key, locked.part))
                .or(self.motion_target)
        }

        pub(crate) fn trigger_phase(&self) -> UniversalTriggerPhase {
            self.trigger_runtime.phase
        }

        pub(crate) fn record_dispatch(
            &mut self,
            decision: &CombatDecision,
            dispatched_owner: Option<CombatInputOwner>,
            applied: bool,
            dispatch_ms: f32,
        ) {
            if dispatch_ms.is_finite() && dispatch_ms >= 0.0 {
                let sample = dispatch_ms.min(50.0);
                self.dispatch_latency_ms = if self.dispatch_latency_ms <= f32::EPSILON {
                    sample
                } else {
                    self.dispatch_latency_ms * 0.8 + sample * 0.2
                };
            }
            let Some(trigger) = decision.trigger.filter(|_| {
                decision.owner == Some(CombatInputOwner::Trigger)
                    && dispatched_owner == Some(CombatInputOwner::Trigger)
            }) else {
                return;
            };
            match (trigger.action, applied) {
                (TriggerAction::Press, true) => {
                    self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
                }
                (TriggerAction::Press, false) => {
                    self.trigger_runtime = TriggerRuntime {
                        phase: UniversalTriggerPhase::Armed,
                        ..Default::default()
                    };
                }
                (TriggerAction::Release, true) => {
                    self.trigger_runtime.phase = UniversalTriggerPhase::Cooldown;
                }
                (TriggerAction::Release, false) => {
                    self.trigger_runtime.phase = UniversalTriggerPhase::Fired;
                }
            }
        }
    }
}
mod combat_math {
    use super::*;

    pub(in super::super) fn smooth_scalar(
        error: f32,
        elapsed: Duration,
        method: UniversalSmoothingMethod,
        response_ms: f32,
        max_rate_degrees_per_second: f32,
    ) -> f32 {
        if !error.is_finite()
            || !response_ms.is_finite()
            || !max_rate_degrees_per_second.is_finite()
        {
            return 0.0;
        }
        let seconds = elapsed.as_secs_f32().clamp(0.0, 0.05);
        match method {
            UniversalSmoothingMethod::Snap => error,
            UniversalSmoothingMethod::Exponential => {
                let tau = (response_ms / 1_000.0).max(0.001);
                error * (1.0 - (-seconds / tau).exp())
            }
            UniversalSmoothingMethod::ConstantRate => {
                error.signum()
                    * error
                        .abs()
                        .min(max_rate_degrees_per_second.max(0.0) * seconds)
            }
            UniversalSmoothingMethod::CriticalSpring => {
                let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
                error * (1.0 - (1.0 + omega * seconds) * (-omega * seconds).exp())
            }
        }
    }

    pub(in super::super) fn critical_spring_step(
        error: f32,
        velocity: &mut f32,
        interval: Duration,
        response_ms: f32,
    ) -> f32 {
        if !error.is_finite() || !velocity.is_finite() || !response_ms.is_finite() {
            *velocity = 0.0;
            return 0.0;
        }
        let seconds = interval.as_secs_f32().clamp(0.0, 0.05);
        if seconds <= f32::EPSILON || error.abs() <= f32::EPSILON {
            return 0.0;
        }
        let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
        let decay = (-omega * seconds).exp();
        let coefficient = *velocity + omega * error;
        let mut next_error = (error + coefficient * seconds) * decay;
        let mut next_velocity = (*velocity - omega * coefficient * seconds) * decay;
        if !next_error.is_finite()
            || !next_velocity.is_finite()
            || next_error.signum() != error.signum()
        {
            next_error = 0.0;
            next_velocity = 0.0;
        }
        *velocity = next_velocity;
        error - next_error
    }

    pub(in super::super) fn root_position(player: &PlayerData) -> Option<Vec3> {
        player
            .parts
            .get("HumanoidRootPart")
            .copied()
            .or(player.position)
    }

    pub(in super::super) fn recent_vertical_displacement(history: &MotionHistory) -> f32 {
        let Some(last) = history.samples.back() else {
            return 0.0;
        };
        let cutoff = last.timestamp.saturating_sub(Duration::from_millis(100));
        let (minimum, maximum) = history
            .samples
            .iter()
            .filter(|sample| sample.timestamp >= cutoff)
            .map(|sample| sample.position.y)
            .filter(|value| value.is_finite())
            .fold(
                (f32::INFINITY, f32::NEG_INFINITY),
                |(minimum, maximum), value| (minimum.min(value), maximum.max(value)),
            );
        if minimum.is_finite() && maximum.is_finite() {
            maximum - minimum
        } else {
            0.0
        }
    }

    pub(in super::super) fn finite_vec2(value: Vec2) -> bool {
        value.x.is_finite() && value.y.is_finite()
    }

    pub(in super::super) fn finite_vec3(value: Vec3) -> bool {
        value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
    }

    pub(crate) fn has_precise_parts(players: &[PlayerData]) -> bool {
        players.iter().any(|player| {
            player.parts.keys().any(|name| {
                player.part_sizes.get(name).is_some_and(|size| {
                    finite_vec3(*size) && size.x > 0.0 && size.y > 0.0 && size.z > 0.0
                }) && player
                    .part_rotations
                    .get(name)
                    .is_some_and(|rotation| valid_rotation(*rotation))
            })
        })
    }

    pub(in super::super) fn valid_rotation(rotation: Mat3) -> bool {
        if !rotation.data.iter().all(|value| value.is_finite()) {
            return false;
        }
        let axes = [
            Vec3 {
                x: rotation.data[0],
                y: rotation.data[3],
                z: rotation.data[6],
            },
            Vec3 {
                x: rotation.data[1],
                y: rotation.data[4],
                z: rotation.data[7],
            },
            Vec3 {
                x: rotation.data[2],
                y: rotation.data[5],
                z: rotation.data[8],
            },
        ];
        axes.iter()
            .all(|axis| (0.85..=1.15).contains(&vec3_length(*axis)))
            && dot_vec3(axes[0], axes[1]).abs() <= 0.15
            && dot_vec3(axes[0], axes[2]).abs() <= 0.15
            && dot_vec3(axes[1], axes[2]).abs() <= 0.15
    }

    pub(in super::super) fn rotate_offset(rotation: Option<Mat3>, offset: Vec3) -> Vec3 {
        let Some(rotation) = rotation else {
            return offset;
        };
        Vec3 {
            x: rotation.data[0] * offset.x
                + rotation.data[1] * offset.y
                + rotation.data[2] * offset.z,
            y: rotation.data[3] * offset.x
                + rotation.data[4] * offset.y
                + rotation.data[5] * offset.z,
            z: rotation.data[6] * offset.x
                + rotation.data[7] * offset.y
                + rotation.data[8] * offset.z,
        }
    }

    pub(in super::super) fn add_vec3(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x + right.x,
            y: left.y + right.y,
            z: left.z + right.z,
        }
    }

    pub(in super::super) fn sub_vec3(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x - right.x,
            y: left.y - right.y,
            z: left.z - right.z,
        }
    }

    pub(in super::super) fn scale_vec3(value: Vec3, scale: f32) -> Vec3 {
        Vec3 {
            x: value.x * scale,
            y: value.y * scale,
            z: value.z * scale,
        }
    }

    pub(in super::super) fn dot_vec3(left: Vec3, right: Vec3) -> f32 {
        left.x * right.x + left.y * right.y + left.z * right.z
    }

    pub(in super::super) fn vec3_length(value: Vec3) -> f32 {
        dot_vec3(value, value).sqrt()
    }

    pub(in super::super) fn normalize_vec3(value: Vec3) -> Option<Vec3> {
        let length = vec3_length(value);
        (length.is_finite() && length > f32::EPSILON).then(|| scale_vec3(value, length.recip()))
    }

    pub(in super::super) fn duration_ms(value: Duration) -> f32 {
        value.as_secs_f32() * 1_000.0
    }

    pub(in super::super) fn duration_abs_diff(left: Duration, right: Duration) -> Duration {
        left.abs_diff(right)
    }
}
mod evaluate {
    use super::*;

    impl TargetingEngine {
        pub(crate) fn evaluate(
            &mut self,
            frame: &CombatFrame,
            settings: &UniversalCombatSettingsV2,
            activation: ActivationState,
        ) -> CombatDecision {
            if let Some(reason) = validate_frame(frame, settings, activation) {
                match reason {
                    CombatDropReason::Inactive => self.reset(ResetReason::ActivationReleased),
                    CombatDropReason::FocusLost
                    | CombatDropReason::AuthenticationLost
                    | CombatDropReason::InputBlocked
                    | CombatDropReason::MenuOpen
                    | CombatDropReason::InvalidProcess
                    | CombatDropReason::InvalidViewport => self.reset(ResetReason::InputLost),
                    _ => {}
                }
                return CombatDecision::dropped(frame.frame_id, reason);
            }
            self.sync_generation(frame, activation);
            self.update_histories(frame, &settings.aimbot.targeting.motion);
            self.update_air_states(frame);
            let mut first_error = None;
            let aim_evaluation = if activation.aimbot_active
                && output_capability(frame, settings.aimbot.output.mode)
            {
                if frame.aim_mouse.is_some_and(|mouse| mouse.moved)
                    && !settings.aimbot.targeting.sticky
                {
                    self.aim_state = TargetState::default();
                    None
                } else {
                    match self.evaluate_channel(
                        TargetChannel::Aim,
                        frame,
                        &settings.aimbot.targeting,
                        activation.activation_epoch,
                        true,
                    ) {
                        Ok(value) => value,
                        Err(reason) => {
                            first_error = Some(reason);
                            None
                        }
                    }
                }
            } else {
                self.aim_state = TargetState::default();
                None
            };
            let silent_evaluation = if activation.silent_active
                && frame.capabilities.primitive_read
                && frame.capabilities.primitive_write
                && frame.capabilities.camera_read
                && frame.capabilities.camera_write
            {
                match self.evaluate_channel(
                    TargetChannel::Silent,
                    frame,
                    &settings.silent.targeting,
                    activation.activation_epoch,
                    false,
                ) {
                    Ok(value) => value,
                    Err(reason) => {
                        first_error.get_or_insert(reason);
                        None
                    }
                }
            } else {
                self.silent_state = TargetState::default();
                None
            };
            let mut trigger_targeting = settings.trigger.targeting.clone();
            if settings.trigger.hit_test == UniversalTriggerHitTest::ClosestPart {
                trigger_targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
            }
            let trigger_precision_ready = settings.trigger.precision
                == UniversalTriggerPrecision::AllowApproximate
                || frame.capabilities.precise_parts;
            let trigger_evaluation = if activation.trigger_active
                && frame.capabilities.relative_mouse
                && trigger_precision_ready
            {
                match self.evaluate_channel(
                    TargetChannel::Trigger,
                    frame,
                    &trigger_targeting,
                    activation.activation_epoch,
                    false,
                ) {
                    Ok(value) => value,
                    Err(reason) => {
                        first_error.get_or_insert(reason);
                        None
                    }
                }
            } else {
                self.trigger_state = TargetState::default();
                self.trigger_runtime = TriggerRuntime::default();
                None
            };
            if activation.trigger_active
                && trigger_evaluation.is_none()
                && !matches!(
                    self.trigger_runtime.phase,
                    UniversalTriggerPhase::Fired | UniversalTriggerPhase::Cooldown
                )
            {
                self.trigger_runtime = TriggerRuntime {
                    phase: UniversalTriggerPhase::Armed,
                    ..Default::default()
                };
            }

            let aim = aim_evaluation.map(|evaluation| AimDecision {
                key: evaluation.candidate.key,
                part: evaluation.candidate.part,
                current_world_point: evaluation.candidate.current_world,
                world_point: evaluation.predicted_world,
                screen_point: evaluation.predicted_screen,
                output: settings.aimbot.output.mode,
            });
            let silent = silent_evaluation.and_then(|evaluation| {
                build_silent_decision(frame, evaluation, frame.settings_revision)
            });
            let trigger = self
                .pending_trigger_release(frame, &settings.trigger)
                .or_else(|| {
                    trigger_evaluation.and_then(|evaluation| {
                        self.update_trigger(
                            frame,
                            settings,
                            evaluation,
                            activation.silent_active && !frame.physical_events.is_empty(),
                        )
                    })
                });
            let owner = if silent.is_some() && !frame.physical_events.is_empty() {
                Some(CombatInputOwner::Silent)
            } else if trigger.is_some() {
                Some(CombatInputOwner::Trigger)
            } else {
                aim.map(|intent| match intent.output {
                    UniversalCombatOutputMode::MouseRelative
                    | UniversalCombatOutputMode::CameraSmooth => CombatInputOwner::RelativeMouse,
                    UniversalCombatOutputMode::CameraSnap => CombatInputOwner::Camera,
                })
            };
            let (selected_telemetry, selected_channel) = match owner {
                Some(CombatInputOwner::Silent) => {
                    (silent_evaluation, Some(CombatTargetChannel::Silent))
                }
                Some(CombatInputOwner::Trigger) => {
                    (trigger_evaluation, Some(CombatTargetChannel::Trigger))
                }
                _ if aim_evaluation.is_some() => {
                    (aim_evaluation, Some(CombatTargetChannel::Aimbot))
                }
                _ if silent_evaluation.is_some() => {
                    (silent_evaluation, Some(CombatTargetChannel::Silent))
                }
                _ => (trigger_evaluation, Some(CombatTargetChannel::Trigger)),
            };
            if owner.is_none() && selected_telemetry.is_none() {
                return CombatDecision::dropped(
                    frame.frame_id,
                    first_error.unwrap_or(CombatDropReason::NoTarget),
                );
            }
            self.motion_target = selected_telemetry
                .map(|evaluation| (evaluation.candidate.key, evaluation.candidate.part));
            let mut telemetry = selected_telemetry
                .map(|evaluation| {
                    evaluation.telemetry(
                        frame,
                        owner.and_then(|owner| {
                            matches!(
                                owner,
                                CombatInputOwner::Camera | CombatInputOwner::RelativeMouse
                            )
                            .then_some(settings.aimbot.output.mode)
                        }),
                    )
                })
                .unwrap_or_else(|| TargetingTelemetryDto {
                    frame_id: frame.frame_id,
                    ..Default::default()
                });
            telemetry.approximate_shape |= trigger.is_some_and(|value| value.approximate_shape);
            telemetry.channel = selected_channel;
            telemetry.trigger_phase = activation
                .trigger_active
                .then_some(self.trigger_runtime.phase);
            CombatDecision {
                aim,
                trigger,
                silent,
                owner,
                drop_reason: None,
                telemetry,
            }
        }
    }
}
mod fov {
    use super::*;

    pub(crate) fn resolve_fov_anchor(frame: &CombatFrame, anchor: UniversalFovAnchor) -> Vec2 {
        match anchor {
            UniversalFovAnchor::Auto => frame.anchor,
            UniversalFovAnchor::Crosshair => frame.crosshair_anchor,
            UniversalFovAnchor::Cursor => frame
                .cursor_anchor
                .filter(|value| finite_vec2(*value))
                .unwrap_or(frame.crosshair_anchor),
        }
    }

    pub(crate) fn combat_fov_radius_pixels(
        frame: &CombatFrame,
        settings: &UniversalFovSettings,
    ) -> Option<f32> {
        if !settings.radius.is_finite() || settings.radius <= 0.0 {
            return None;
        }
        if settings.unit == UniversalFovUnit::Pixels {
            return Some(settings.radius);
        }
        let forward = normalize_vec3(frame.camera_forward)?;
        let right = normalize_vec3(Vec3 {
            x: frame.camera_rotation.data[0],
            y: frame.camera_rotation.data[3],
            z: frame.camera_rotation.data[6],
        })?;
        let radians = settings.radius.clamp(0.01, 89.0).to_radians();
        let distance = 100.0;
        let center_world = add_vec3(frame.camera_position, scale_vec3(forward, distance));
        let edge_direction = normalize_vec3(add_vec3(
            scale_vec3(forward, radians.cos()),
            scale_vec3(right, radians.sin()),
        ))?;
        let edge_world = add_vec3(frame.camera_position, scale_vec3(edge_direction, distance));
        let center = world_to_screen(
            center_world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        )?;
        let edge = world_to_screen(
            edge_world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        )?;
        screen_distance(center, edge)
            .is_finite()
            .then(|| screen_distance(center, edge))
    }

    pub(in super::super) fn aim_part_rank(part: UniversalAimPart) -> usize {
        __aim_parts
            .iter()
            .position(|candidate| *candidate == part)
            .unwrap_or(usize::MAX)
    }

    pub(in super::super) fn debounce_ready(
        debounce: &mut Debounce,
        now: Duration,
        sequence: u64,
        dwell: Duration,
        samples: u8,
    ) -> bool {
        let started_at = debounce.started_at.get_or_insert(now);
        if debounce.last_sequence != sequence {
            debounce.samples = debounce.samples.saturating_add(1);
            debounce.last_sequence = sequence;
        }
        now.saturating_sub(*started_at) >= dwell || debounce.samples >= samples
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub(in super::super) struct PredictionTiming {
        pub(in super::super) capture_age_ms: f32,
        pub(in super::super) dispatch_ms: f32,
        pub(in super::super) network_ms: f32,
        pub(in super::super) effective_lead_ms: f32,
    }

    #[derive(Clone, Copy, Debug)]
    pub(in super::super) enum TargetChannel {
        Aim,
        Silent,
        Trigger,
    }

    #[derive(Clone, Copy, Debug)]
    pub(in super::super) struct FeatureEvaluation {
        pub(in super::super) candidate: Candidate,
        pub(in super::super) predicted_world: Vec3,
        pub(in super::super) predicted_screen: Vec2,
        pub(in super::super) estimate: MotionEstimate,
        pub(in super::super) timing: PredictionTiming,
        pub(in super::super) trajectory_screen: [Option<Vec2>; 17],
        pub(in super::super) lock_age_ms: Option<f32>,
        pub(in super::super) challenger_margin: Option<f32>,
        pub(in super::super) challenger_dwell_ms: Option<f32>,
        pub(in super::super) lock_event: Option<CombatLockEvent>,
        pub(in super::super) fov_unit: UniversalFovUnit,
        pub(in super::super) fov_anchor: UniversalFovAnchor,
    }

    impl FeatureEvaluation {
        pub(in super::super) fn telemetry(
            self,
            frame: &CombatFrame,
            output: Option<UniversalCombatOutputMode>,
        ) -> TargetingTelemetryDto {
            let selected_shape =
                frame
                    .players
                    .get(self.candidate.player_index)
                    .and_then(|player| {
                        let (name, _) = logical_part_entry(player, self.candidate.part)?;
                        projected_part_bounds(
                            player,
                            &name,
                            self.predicted_world,
                            frame,
                            1.0,
                            UniversalTriggerPrecision::AllowApproximate,
                        )
                    });
            TargetingTelemetryDto {
                frame_id: frame.frame_id,
                target_player_address: Some(self.candidate.key.player_address),
                target_generation: Some(self.candidate.key.generation),
                target_part: Some(self.candidate.part),
                current_world_point: Some(self.candidate.current_world),
                predicted_world_point: Some(self.predicted_world),
                current_screen_point: Some(self.candidate.current_screen),
                predicted_screen_point: Some(self.predicted_screen),
                trajectory_screen_points: self.trajectory_screen.into_iter().flatten().collect(),
                selected_shape_min: selected_shape.map(|bounds| bounds.minimum),
                selected_shape_max: selected_shape.map(|bounds| bounds.maximum),
                selected_shape_points: selected_shape
                    .map(|bounds| bounds.hull[..bounds.hull_len as usize].to_vec())
                    .unwrap_or_default(),
                score: Some(self.candidate.score),
                fov_metric: Some(self.candidate.fov_metric),
                fov_unit: Some(self.fov_unit),
                fov_anchor: Some(self.fov_anchor),
                anchor_point: Some(self.candidate.anchor),
                capture_age_ms: Some(self.timing.capture_age_ms),
                dispatch_ms: Some(self.timing.dispatch_ms),
                network_ms: Some(self.timing.network_ms),
                effective_lead_ms: Some(self.timing.effective_lead_ms),
                raw_velocity: self.estimate.raw_velocity,
                history_velocity: self.estimate.history_velocity,
                acceleration: self.estimate.acceleration,
                motion_confidence: Some(self.estimate.confidence),
                raw_velocity_rejected: self.estimate.raw_velocity_rejected,
                lock_age_ms: self.lock_age_ms,
                challenger_margin: self.challenger_margin,
                challenger_dwell_ms: self.challenger_dwell_ms,
                lock_event: self.lock_event,
                visibility: self.candidate.visible,
                requested_output: output,
                approximate_shape: selected_shape.is_some_and(|bounds| bounds.approximate),
                ..Default::default()
            }
        }
    }
}
mod motion_fit {
    use super::*;

    #[derive(Clone, Copy, Debug, Default)]
    pub(super) struct FittedMotion {
        pub(super) velocity: Vec3,
        pub(super) acceleration: Vec3,
        pub(super) acceleration_ready: bool,
        pub(super) confidence: f32,
        pub(super) valid: bool,
    }

    pub(super) fn fit_motion(
        history: &MotionHistory,
        frame: &CombatFrame,
        settings: &UniversalMotionSettings,
    ) -> FittedMotion {
        if history.samples.len() < 4 {
            return FittedMotion::default();
        }
        let first = history.samples.front().copied().unwrap();
        let last = history.samples.back().copied().unwrap();
        let span = last.timestamp.saturating_sub(first.timestamp);
        if span < Duration::from_millis(24) {
            return FittedMotion::default();
        }
        let times = history
            .samples
            .iter()
            .map(|sample| {
                -(last
                    .timestamp
                    .saturating_sub(sample.timestamp)
                    .as_secs_f32())
            })
            .collect::<Vec<_>>();
        let points = history
            .samples
            .iter()
            .map(|sample| sample.position)
            .collect::<Vec<_>>();
        let mut weights = times
            .iter()
            .map(|time| 0.5_f32.powf((-*time * 1_000.0) / settings.recent_half_life_ms.max(1.0)))
            .collect::<Vec<_>>();
        let mut linear = LinearFit::default();
        for _ in 0..2 {
            let Some(next) = weighted_linear_fit(&times, &points, &weights) else {
                return FittedMotion::default();
            };
            linear = next;
            for (index, point) in points.iter().enumerate() {
                let expected = add_vec3(linear.position, scale_vec3(linear.velocity, times[index]));
                let residual = point.distance(expected);
                let huber = if residual <= settings.residual_threshold_studs {
                    1.0
                } else {
                    settings.residual_threshold_studs / residual.max(f32::EPSILON)
                };
                let recency =
                    0.5_f32.powf((-times[index] * 1_000.0) / settings.recent_half_life_ms.max(1.0));
                weights[index] = recency * huber;
            }
        }
        let residual_rms = weighted_residual_rms(&times, &points, &weights, linear);
        let sample_factor = (history.samples.len() as f32 / 8.0).min(1.0);
        let span_factor = (duration_ms(span) / 80.0).min(1.0);
        let freshness_ms = duration_ms(frame.timestamp_qpc.saturating_sub(last.timestamp));
        let freshness_factor = (1.0 - freshness_ms / 50.0).clamp(0.0, 1.0);
        let residual_factor =
            (1.0 - residual_rms / settings.residual_threshold_studs.max(0.01)).clamp(0.0, 1.0);
        let confidence = sample_factor
            .min(span_factor)
            .min(freshness_factor)
            .min(residual_factor);
        let acceleration = (history.samples.len() >= 8 && span >= Duration::from_millis(80))
            .then(|| weighted_quadratic_acceleration(&times, &points, &weights))
            .flatten();
        FittedMotion {
            velocity: linear.velocity,
            acceleration: acceleration.unwrap_or_default(),
            acceleration_ready: acceleration.is_some(),
            confidence,
            valid: true,
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    struct LinearFit {
        position: Vec3,
        velocity: Vec3,
    }

    fn weighted_linear_fit(times: &[f32], points: &[Vec3], weights: &[f32]) -> Option<LinearFit> {
        if times.len() != points.len() || points.len() != weights.len() || times.len() < 2 {
            return None;
        }
        let sum_w = weights.iter().sum::<f32>();
        if !sum_w.is_finite() || sum_w <= f32::EPSILON {
            return None;
        }
        let mean_t = times
            .iter()
            .zip(weights)
            .map(|(time, weight)| time * weight)
            .sum::<f32>()
            / sum_w;
        let mean = points
            .iter()
            .zip(weights)
            .fold(Vec3::default(), |total, (point, weight)| {
                add_vec3(total, scale_vec3(*point, *weight))
            });
        let mean = scale_vec3(mean, sum_w.recip());
        let denominator = times
            .iter()
            .zip(weights)
            .map(|(time, weight)| weight * (*time - mean_t).powi(2))
            .sum::<f32>();
        if !denominator.is_finite() || denominator <= f32::EPSILON {
            return None;
        }
        let numerator = times.iter().zip(points).zip(weights).fold(
            Vec3::default(),
            |total, ((time, point), weight)| {
                add_vec3(
                    total,
                    scale_vec3(sub_vec3(*point, mean), weight * (*time - mean_t)),
                )
            },
        );
        let velocity = scale_vec3(numerator, denominator.recip());
        let position = sub_vec3(mean, scale_vec3(velocity, mean_t));
        (finite_vec3(position) && finite_vec3(velocity)).then_some(LinearFit { position, velocity })
    }

    fn weighted_residual_rms(
        times: &[f32],
        points: &[Vec3],
        weights: &[f32],
        fit: LinearFit,
    ) -> f32 {
        let sum_w = weights.iter().sum::<f32>();
        if sum_w <= f32::EPSILON {
            return f32::INFINITY;
        }
        let squared = times
            .iter()
            .zip(points)
            .zip(weights)
            .map(|((time, point), weight)| {
                let expected = add_vec3(fit.position, scale_vec3(fit.velocity, *time));
                let residual = point.distance(expected);
                weight * residual * residual
            })
            .sum::<f32>();
        (squared / sum_w).sqrt()
    }

    fn weighted_quadratic_acceleration(
        times: &[f32],
        points: &[Vec3],
        weights: &[f32],
    ) -> Option<Vec3> {
        let mut matrix = [[0.0_f32; 3]; 3];
        for (time, weight) in times.iter().zip(weights) {
            let basis = [1.0, *time, time * time];
            for row in 0..3 {
                for column in 0..3 {
                    matrix[row][column] += weight * basis[row] * basis[column];
                }
            }
        }
        let solve_axis = |axis: fn(Vec3) -> f32| {
            let mut right = [0.0_f32; 3];
            for ((time, point), weight) in times.iter().zip(points).zip(weights) {
                let basis = [1.0, *time, time * time];
                for row in 0..3 {
                    right[row] += weight * basis[row] * axis(*point);
                }
            }
            solve_three(matrix, right).map(|value| value[2] * 2.0)
        };
        let result = Vec3 {
            x: solve_axis(|value| value.x)?,
            y: solve_axis(|value| value.y)?,
            z: solve_axis(|value| value.z)?,
        };
        finite_vec3(result).then_some(result)
    }

    fn solve_three(mut matrix: [[f32; 3]; 3], mut right: [f32; 3]) -> Option<[f32; 3]> {
        for pivot in 0..3 {
            let best = (pivot..3).max_by(|left, right_row| {
                matrix[*left][pivot]
                    .abs()
                    .total_cmp(&matrix[*right_row][pivot].abs())
            })?;
            if matrix[best][pivot].abs() <= 1.0e-8 {
                return None;
            }
            if best != pivot {
                matrix.swap(best, pivot);
                right.swap(best, pivot);
            }
            let divisor = matrix[pivot][pivot];
            for value in matrix[pivot].iter_mut().skip(pivot) {
                *value /= divisor;
            }
            right[pivot] /= divisor;
            let pivot_row = matrix[pivot];
            for row in 0..3 {
                if row == pivot {
                    continue;
                }
                let factor = matrix[row][pivot];
                for (column, pivot_value) in pivot_row.iter().enumerate().skip(pivot) {
                    matrix[row][column] -= factor * pivot_value;
                }
                right[row] -= factor * right[pivot];
            }
        }
        right.iter().all(|value| value.is_finite()).then_some(right)
    }
}
mod prediction {
    use super::*;

    pub(super) fn predict_target(
        base: Vec3,
        estimate: MotionEstimate,
        frame: &CombatFrame,
        targeting: &UniversalTargetingSettings,
        dispatch_latency_ms: f32,
    ) -> Result<(Vec3, PredictionTiming, [Option<Vec2>; 17]), CombatDropReason> {
        let settings = &targeting.prediction;
        let capture_age_ms = duration_ms(
            frame
                .timestamp_qpc
                .saturating_sub(frame.world_timestamp_qpc),
        );
        let dispatch_ms = dispatch_latency_ms.max(0.0);
        if !settings.enabled || settings.motion_model == UniversalMotionModel::Current {
            return Ok((
                base,
                PredictionTiming {
                    capture_age_ms,
                    dispatch_ms,
                    ..Default::default()
                },
                [None; 17],
            ));
        }
        if estimate.resolved_velocity.is_none() {
            return Ok((
                base,
                PredictionTiming {
                    capture_age_ms,
                    dispatch_ms,
                    ..Default::default()
                },
                [None; 17],
            ));
        }
        let ping_available = frame
            .ping_timestamp_qpc
            .filter(|timestamp| {
                frame.timestamp_qpc.saturating_sub(*timestamp) <= Duration::from_secs(1)
            })
            .and(frame.ping_ms)
            .filter(|value| value.is_finite() && *value >= 0.0);
        let network_ratio = match settings.network_model {
            UniversalNetworkModel::Unknown | UniversalNetworkModel::ServerRewind => 0.0,
            UniversalNetworkModel::ClientEvaluated => 0.5,
            UniversalNetworkModel::Manual => settings.network_ratio.clamp(0.0, 0.5),
        };
        let network_ms = ping_available.unwrap_or_default() * network_ratio;
        let (horizontal_ms, vertical_ms, effective_lead_ms) = match settings.lead_mode {
            UniversalLeadMode::SnapshotOnly => (0.0, 0.0, 0.0),
            UniversalLeadMode::ManualTime => {
                let horizontal = (capture_age_ms + dispatch_ms + settings.manual_horizontal_ms)
                    .clamp(0.0, settings.max_effective_ms);
                let vertical = (capture_age_ms + dispatch_ms + settings.manual_vertical_ms)
                    .clamp(0.0, settings.max_effective_ms);
                (horizontal, vertical, horizontal.max(vertical))
            }
            UniversalLeadMode::AutoLatency => {
                let effective = (capture_age_ms + dispatch_ms + network_ms + settings.user_bias_ms)
                    .clamp(0.0, settings.max_effective_ms);
                let capped = if estimate.confidence < targeting.motion.history_confidence
                    && targeting.motion.source == UniversalMotionSource::AutoResolver
                {
                    effective.min(50.0)
                } else {
                    effective
                };
                (capped, capped, capped)
            }
        };
        let velocity = estimate.resolved_velocity.unwrap_or_default();
        let horizontal_seconds = horizontal_ms / 1_000.0;
        let vertical_seconds = vertical_ms / 1_000.0;
        let mut predicted = Vec3 {
            x: base.x + velocity.x * horizontal_seconds,
            y: base.y + velocity.y * vertical_seconds,
            z: base.z + velocity.z * horizontal_seconds,
        };
        let mut trajectory_screen = [None; 17];
        match settings.motion_model {
            UniversalMotionModel::Current | UniversalMotionModel::ConstantVelocity => {}
            UniversalMotionModel::ConstantAcceleration => {
                if estimate.confidence >= targeting.motion.acceleration_confidence
                    && let Some(acceleration) = estimate.acceleration
                {
                    predicted.x += 0.5 * acceleration.x * horizontal_seconds.powi(2);
                    predicted.y += 0.5 * acceleration.y * vertical_seconds.powi(2);
                    predicted.z += 0.5 * acceleration.z * horizontal_seconds.powi(2);
                }
            }
            UniversalMotionModel::Projectile => {
                if !settings.projectile.available || settings.projectile.launch_speed <= 0.0 {
                    return Err(CombatDropReason::ProjectileUnavailable);
                }
                if targeting.wallcheck && !frame.capabilities.trajectory {
                    return Err(CombatDropReason::TrajectoryUnverified);
                }
                let dispatch_target = Vec3 {
                    x: base.x + velocity.x * horizontal_seconds,
                    y: base.y + velocity.y * vertical_seconds,
                    z: base.z + velocity.z * horizontal_seconds,
                };
                let (aim_point, flight_time) =
                    solve_projectile(frame.camera_position, dispatch_target, velocity, settings)
                        .ok_or(CombatDropReason::ProjectileNoSolution)?;
                predicted = aim_point;
                trajectory_screen = projectile_path_screen(
                    frame.camera_position,
                    aim_point,
                    flight_time,
                    settings,
                    frame,
                );
            }
        }
        if !finite_vec3(predicted) {
            return Err(CombatDropReason::InvalidPrediction);
        }
        Ok((
            predicted,
            PredictionTiming {
                capture_age_ms,
                dispatch_ms,
                network_ms,
                effective_lead_ms,
            },
            trajectory_screen,
        ))
    }

    pub(super) fn solve_projectile(
        origin: Vec3,
        target: Vec3,
        velocity: Vec3,
        settings: &UniversalPredictionSettings,
    ) -> Option<(Vec3, f32)> {
        let projectile = settings.projectile;
        let minimum = 0.010_f32.max(projectile.launch_delay_ms / 1_000.0);
        let maximum = (projectile.max_flight_ms / 1_000.0).clamp(minimum, 2.0);
        let gravity = Vec3 {
            x: 0.0,
            y: -projectile.gravity,
            z: 0.0,
        };
        let error = |time: f32| {
            let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
            let future = add_vec3(target, scale_vec3(velocity, time));
            let displacement = sub_vec3(
                sub_vec3(future, origin),
                scale_vec3(gravity, 0.5 * flight * flight),
            );
            vec3_length(displacement)
                - projectile.launch_speed * flight
                - projectile.radius.max(0.0)
        };
        let aim_point = |time: f32| {
            let flight = (time - projectile.launch_delay_ms / 1_000.0).max(0.0);
            let future = add_vec3(target, scale_vec3(velocity, time));
            sub_vec3(future, scale_vec3(gravity, 0.5 * flight * flight))
        };
        let mut left = minimum;
        let mut left_error = error(left);
        if left_error.is_finite() && left_error <= 0.0 {
            return Some((aim_point(left), left));
        }
        let mut time = minimum + 0.005;
        while time <= maximum + f32::EPSILON {
            let right_error = error(time);
            if left_error.is_finite()
                && right_error.is_finite()
                && left_error.signum() != right_error.signum()
            {
                let mut right = time;
                for _ in 0..24 {
                    let middle = (left + right) * 0.5;
                    let middle_error = error(middle);
                    if middle_error.signum() == left_error.signum() {
                        left = middle;
                        left_error = middle_error;
                    } else {
                        right = middle;
                    }
                }
                let intercept = (left + right) * 0.5;
                return Some((aim_point(intercept), intercept));
            }
            left = time;
            left_error = right_error;
            time += 0.005;
        }
        None
    }

    pub(super) fn projectile_path_screen(
        origin: Vec3,
        aim_point: Vec3,
        total_time: f32,
        settings: &UniversalPredictionSettings,
        frame: &CombatFrame,
    ) -> [Option<Vec2>; 17] {
        let mut points = [None; 17];
        let flight_time = (total_time - settings.projectile.launch_delay_ms / 1_000.0).max(0.0);
        let Some(direction) = normalize(sub_vec3(aim_point, origin)) else {
            return points;
        };
        let launch_velocity = scale_vec3(direction, settings.projectile.launch_speed);
        let gravity = Vec3 {
            x: 0.0,
            y: -settings.projectile.gravity,
            z: 0.0,
        };
        for (index, point) in points.iter_mut().enumerate() {
            let elapsed = flight_time * index as f32 / 16.0;
            let world = add_vec3(
                add_vec3(origin, scale_vec3(launch_velocity, elapsed)),
                scale_vec3(gravity, 0.5 * elapsed * elapsed),
            );
            *point = world_to_screen(
                world,
                frame.matrix,
                frame.bounds.width as f32,
                frame.bounds.height as f32,
            );
        }
        points
    }
}
mod shape {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    pub(super) struct TriggerShapeTest {
        pub(super) contains: bool,
        pub(super) approximate: bool,
        pub(super) signature: u64,
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) struct ProjectedPartBounds {
        pub(super) minimum: Vec2,
        pub(super) maximum: Vec2,
        pub(super) hull: [Vec2; 8],
        pub(super) hull_len: u8,
        pub(super) approximate: bool,
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn predicted_shape_test(
        player: &PlayerData,
        selected_part: UniversalAimPart,
        predicted_world: Vec3,
        frame: &CombatFrame,
        hit_test: UniversalTriggerHitTest,
        precision: UniversalTriggerPrecision,
        anchor: Vec2,
        world_scale: f32,
        screen_padding_px: f32,
    ) -> Option<TriggerShapeTest> {
        let translation = logical_part_entry(player, selected_part)
            .map(|(_, current)| sub_vec3(predicted_world, current))
            .unwrap_or_default();
        let mut parts = match hit_test {
            UniversalTriggerHitTest::SelectedPart | UniversalTriggerHitTest::ClosestPart => {
                logical_part_entry(player, selected_part)
                    .into_iter()
                    .collect::<Vec<_>>()
            }
            UniversalTriggerHitTest::WholeAvatar => player
                .parts
                .iter()
                .filter(|(name, position)| {
                    finite_vec3(**position) && player.part_sizes.contains_key(*name)
                })
                .map(|(name, position)| (name.clone(), *position))
                .collect::<Vec<_>>(),
        };
        parts.sort_by(|left, right| left.0.cmp(&right.0));
        let mut tested = false;
        let mut contains = false;
        let mut approximate = false;
        let mut signature = 0xCBF2_9CE4_8422_2325;
        for (name, current) in parts {
            let center = add_vec3(current, translation);
            let bounds =
                projected_part_bounds(player, &name, center, frame, world_scale, precision)?;
            tested = true;
            approximate |= bounds.approximate;
            for byte in name.bytes() {
                signature = shape_hash(signature, u64::from(byte));
            }
            signature = shape_hash(signature, u64::from(bounds.hull_len));
            for point in bounds.hull.iter().take(bounds.hull_len as usize) {
                signature = shape_hash(signature, u64::from(point.x.to_bits()));
                signature = shape_hash(signature, u64::from(point.y.to_bits()));
            }
            signature = shape_hash(signature, u64::from(bounds.approximate));
            let closest = closest_point_on_projected_shape(anchor, &bounds)?;
            contains |= screen_distance(anchor, closest) <= screen_padding_px.max(0.0);
        }
        tested.then_some(TriggerShapeTest {
            contains,
            approximate,
            signature,
        })
    }

    pub(super) fn shape_hash(hash: u64, value: u64) -> u64 {
        (hash ^ value).wrapping_mul(0x0000_0100_0000_01B3)
    }

    pub(super) fn projected_part_bounds(
        player: &PlayerData,
        name: &str,
        center: Vec3,
        frame: &CombatFrame,
        world_scale: f32,
        precision: UniversalTriggerPrecision,
    ) -> Option<ProjectedPartBounds> {
        let size = player.part_sizes.get(name).copied()?;
        if !finite_vec3(size) || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
            return None;
        }
        let rotation = player
            .part_rotations
            .get(name)
            .copied()
            .filter(|value| valid_rotation(*value));
        let approximate = rotation.is_none();
        if approximate && precision == UniversalTriggerPrecision::PreciseOnly {
            return None;
        }
        let half = Vec3 {
            x: size.x * world_scale * 0.5,
            y: size.y * world_scale * 0.5,
            z: size.z * world_scale * 0.5,
        };
        let mut minimum = Vec2 {
            x: f32::INFINITY,
            y: f32::INFINITY,
        };
        let mut maximum = Vec2 {
            x: f32::NEG_INFINITY,
            y: f32::NEG_INFINITY,
        };
        let mut projected = [Vec2::default(); 8];
        let mut projected_len = 0usize;
        for x in [-half.x, half.x] {
            for y in [-half.y, half.y] {
                for z in [-half.z, half.z] {
                    let offset = rotate_offset(rotation, Vec3 { x, y, z });
                    let point = world_to_screen(
                        Vec3 {
                            x: center.x + offset.x,
                            y: center.y + offset.y,
                            z: center.z + offset.z,
                        },
                        frame.matrix,
                        frame.bounds.width as f32,
                        frame.bounds.height as f32,
                    )?;
                    minimum.x = minimum.x.min(point.x);
                    minimum.y = minimum.y.min(point.y);
                    maximum.x = maximum.x.max(point.x);
                    maximum.y = maximum.y.max(point.y);
                    projected[projected_len] = point;
                    projected_len += 1;
                }
            }
        }
        let (hull, hull_len) = convex_hull(projected);
        if hull_len < 3 {
            return None;
        }
        Some(ProjectedPartBounds {
            minimum,
            maximum,
            hull,
            hull_len: hull_len as u8,
            approximate,
        })
    }

    pub(super) fn convex_hull(mut points: [Vec2; 8]) -> ([Vec2; 8], usize) {
        points.sort_by(|left, right| {
            left.x
                .total_cmp(&right.x)
                .then_with(|| left.y.total_cmp(&right.y))
        });
        let mut unique = [Vec2::default(); 8];
        let mut unique_len = 0usize;
        for point in points {
            if unique_len == 0 || screen_distance(unique[unique_len - 1], point) > 0.0001 {
                unique[unique_len] = point;
                unique_len += 1;
            }
        }
        if unique_len < 3 {
            return ([Vec2::default(); 8], 0);
        }
        let mut work = [Vec2::default(); 16];
        let mut len = 0usize;
        for point in unique.iter().take(unique_len).copied() {
            while len >= 2 && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
                len -= 1;
            }
            work[len] = point;
            len += 1;
        }
        let lower_len = len;
        for point in unique.iter().take(unique_len - 1).skip(1).rev().copied() {
            while len > lower_len && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
                len -= 1;
            }
            work[len] = point;
            len += 1;
        }
        let mut hull = [Vec2::default(); 8];
        let hull_len = len.min(8);
        hull[..hull_len].copy_from_slice(&work[..hull_len]);
        (hull, hull_len)
    }

    pub(super) fn cross_2d(origin: Vec2, left: Vec2, right: Vec2) -> f32 {
        (left.x - origin.x) * (right.y - origin.y) - (left.y - origin.y) * (right.x - origin.x)
    }

    pub(super) fn closest_point_on_projected_shape(
        point: Vec2,
        shape: &ProjectedPartBounds,
    ) -> Option<Vec2> {
        let hull = &shape.hull[..shape.hull_len as usize];
        if hull.len() < 3 {
            return None;
        }
        if hull
            .iter()
            .copied()
            .zip(hull.iter().copied().cycle().skip(1))
            .take(hull.len())
            .all(|(left, right)| cross_2d(left, right, point) >= -0.0001)
        {
            return Some(point);
        }
        hull.iter()
            .copied()
            .zip(hull.iter().copied().cycle().skip(1))
            .take(hull.len())
            .map(|(left, right)| closest_point_on_segment(point, left, right))
            .min_by(|left, right| {
                screen_distance(point, *left).total_cmp(&screen_distance(point, *right))
            })
    }

    pub(super) fn closest_point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> Vec2 {
        let x = end.x - start.x;
        let y = end.y - start.y;
        let length_squared = x * x + y * y;
        if length_squared <= f32::EPSILON {
            return start;
        }
        let amount =
            (((point.x - start.x) * x + (point.y - start.y) * y) / length_squared).clamp(0.0, 1.0);
        Vec2 {
            x: start.x + x * amount,
            y: start.y + y * amount,
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) struct PartSelection {
        pub(super) part: UniversalAimPart,
        pub(super) world: Vec3,
        pub(super) screen: Vec2,
        pub(super) visible: Option<bool>,
    }

    pub(super) fn select_current_part(
        player: &PlayerData,
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        mut locked_part: Option<UniversalAimPart>,
        airborne: bool,
        anchor: Vec2,
    ) -> Option<PartSelection> {
        if settings.air_part_enabled && airborne {
            return select_fixed_part(player, frame, settings.air_part, false, anchor);
        }
        if settings.air_part_enabled && locked_part == Some(settings.air_part) {
            locked_part = None;
        }
        if let Some(part) = locked_part {
            return select_fixed_part(player, frame, part, false, anchor);
        }
        match settings.hit_part_mode {
            UniversalHitPartMode::Fixed => {
                select_fixed_part(player, frame, settings.fixed_part, false, anchor)
            }
            UniversalHitPartMode::ClosestPart => closest_part(player, frame, false, anchor),
            UniversalHitPartMode::ClosestVisiblePart => closest_part(player, frame, true, anchor),
            UniversalHitPartMode::RandomLocked => {
                let available = __aim_parts
                    .iter()
                    .copied()
                    .filter(|part| logical_part_entry(player, *part).is_some())
                    .collect::<Vec<_>>();
                let seed = activation_epoch
                    ^ player.key.generation.rotate_left(17)
                    ^ player.key.player_address as u64;
                let index = random_part_index(seed, player.character_address, available.len())?;
                select_fixed_part(player, frame, available[index], false, anchor)
            }
        }
    }

    pub(super) fn closest_part(
        player: &PlayerData,
        frame: &CombatFrame,
        visible_only: bool,
        anchor: Vec2,
    ) -> Option<PartSelection> {
        __aim_parts
            .iter()
            .copied()
            .filter_map(|part| select_fixed_part(player, frame, part, true, anchor))
            .filter(|selected| !visible_only || selected.visible == Some(true))
            .min_by(|left, right| {
                screen_distance(anchor, left.screen)
                    .total_cmp(&screen_distance(anchor, right.screen))
                    .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
            })
    }

    pub(super) fn select_fixed_part(
        player: &PlayerData,
        frame: &CombatFrame,
        part: UniversalAimPart,
        closest_shape_point: bool,
        anchor: Vec2,
    ) -> Option<PartSelection> {
        let (name, world) = logical_part_entry(player, part)?;
        let center = world_to_screen(
            world,
            frame.matrix,
            frame.bounds.width as f32,
            frame.bounds.height as f32,
        )?;
        let screen = if closest_shape_point {
            projected_shape_point(player, &name, world, frame, anchor).unwrap_or(center)
        } else {
            center
        };
        let visible = player
            .part_visibility
            .get(&name)
            .copied()
            .or(player.visible);
        Some(PartSelection {
            part,
            world,
            screen,
            visible,
        })
    }

    pub(super) fn logical_part_entry(
        player: &PlayerData,
        part: UniversalAimPart,
    ) -> Option<(String, Vec3)> {
        part_names(part)?.iter().find_map(|name| {
            player
                .parts
                .get(*name)
                .copied()
                .filter(|value| finite_vec3(*value))
                .map(|position| ((*name).to_string(), position))
        })
    }

    pub(super) fn projected_shape_point(
        player: &PlayerData,
        name: &str,
        center: Vec3,
        frame: &CombatFrame,
        anchor: Vec2,
    ) -> Option<Vec2> {
        let bounds = projected_part_bounds(
            player,
            name,
            center,
            frame,
            1.0,
            UniversalTriggerPrecision::AllowApproximate,
        )?;
        closest_point_on_projected_shape(anchor, &bounds)
    }

    pub(super) fn fov_metric(
        frame: &CombatFrame,
        world: Vec3,
        screen: Vec2,
        unit: UniversalFovUnit,
        anchor: Vec2,
    ) -> Option<f32> {
        match unit {
            UniversalFovUnit::Pixels => Some(screen_distance(anchor, screen)),
            UniversalFovUnit::Degrees => {
                let forward = normalize_vec3(frame.camera_forward)?;
                let direction = normalize_vec3(sub_vec3(world, frame.camera_position))?;
                Some(
                    dot_vec3(forward, direction)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees(),
                )
            }
        }
        .filter(|value| value.is_finite())
    }
}
mod state_update {
    use super::*;

    impl TargetingEngine {
        pub(super) fn sync_generation(&mut self, frame: &CombatFrame, activation: ActivationState) {
            if self
                .last_process
                .is_some_and(|value| value != frame.process)
            {
                self.reset(ResetReason::ProcessChanged);
            } else if self
                .last_settings_revision
                .is_some_and(|value| value != frame.settings_revision)
            {
                self.aim_state = TargetState::default();
                self.silent_state = TargetState::default();
                self.trigger_state = TargetState::default();
                self.trigger_runtime = TriggerRuntime::default();
            }
            if self
                .last_activation_epoch
                .is_some_and(|value| value != activation.activation_epoch)
            {
                self.aim_state = TargetState::default();
                self.silent_state = TargetState::default();
                self.trigger_state = TargetState::default();
                self.trigger_runtime = TriggerRuntime::default();
            }
            self.last_process = Some(frame.process);
            self.last_settings_revision = Some(frame.settings_revision);
            self.last_activation_epoch = Some(activation.activation_epoch);
        }

        pub(super) fn select_sticky(
            state: &mut TargetState,
            frame: &CombatFrame,
            settings: &UniversalTargetingSettings,
            activation_epoch: u64,
            air_states: &HashMap<PlayerKey, AirFallbackState>,
            closest_shape_point: bool,
            screen_only: bool,
        ) -> Option<Candidate> {
            let provisional = settings.wallcheck
                && state
                    .target_lock
                    .is_some_and(|locked| !locked.visibility_verified);
            let current = state.target_lock.and_then(|locked| {
                candidate_for_key(
                    frame,
                    settings,
                    activation_epoch,
                    locked.key,
                    Some(locked.part),
                    false,
                    false,
                    air_states,
                    closest_shape_point,
                    screen_only,
                )
            });
            let Some(current) = current else {
                let invalidated = state.target_lock.take().is_some();
                if invalidated {
                    state.lock_event = Some(CombatLockEvent::BreakInvalid);
                    state.challenge = None;
                    state.outside_fov = Debounce::default();
                    state.occluded = Debounce::default();
                    if settings.dont_reacquire {
                        state.reacquire_blocked = true;
                    }
                }
                if state.reacquire_blocked {
                    state.lock_event = Some(CombatLockEvent::ReacquireBlocked);
                    return None;
                }
                let selected = best_candidate(
                    frame,
                    settings,
                    activation_epoch,
                    true,
                    true,
                    air_states,
                    closest_shape_point,
                    screen_only,
                )
                .or_else(|| {
                    settings.wallcheck.then(|| {
                        best_candidate(
                            frame,
                            settings,
                            activation_epoch,
                            true,
                            false,
                            air_states,
                            closest_shape_point,
                            screen_only,
                        )
                    })?
                })?;
                Self::set_lock(
                    state,
                    selected,
                    frame.timestamp_qpc,
                    if invalidated {
                        CombatLockEvent::Switched
                    } else {
                        CombatLockEvent::Acquired
                    },
                );
                return Some(selected);
            };

            if provisional {
                if current.visible == Some(true) {
                    if let Some(locked) = state.target_lock.as_mut() {
                        locked.visibility_verified = true;
                    }
                    state.occluded = Debounce::default();
                    return Some(current);
                }
                if let Some(visible) = best_candidate(
                    frame,
                    settings,
                    activation_epoch,
                    true,
                    true,
                    air_states,
                    closest_shape_point,
                    screen_only,
                ) {
                    Self::set_lock(
                        state,
                        visible,
                        frame.timestamp_qpc,
                        CombatLockEvent::Switched,
                    );
                    return Some(visible);
                }
                return None;
            }

            if settings.wallcheck && current.visible != Some(true) {
                if debounce_ready(
                    &mut state.occluded,
                    frame.timestamp_qpc,
                    frame.visibility_generation,
                    Duration::from_millis(settings.occlusion_break_ms.into()),
                    2,
                ) {
                    Self::break_lock(state, settings, CombatLockEvent::BreakOcclusion);
                    return None;
                }
                return None;
            }
            state.occluded = Debounce::default();

            let break_radius = settings.fov.radius * settings.fov.break_scale;
            if settings.fov.gate_enabled && current.fov_metric > break_radius {
                if debounce_ready(
                    &mut state.outside_fov,
                    frame.timestamp_qpc,
                    frame.world_sequence,
                    Duration::from_millis(settings.break_dwell_ms.into()),
                    u8::MAX,
                ) {
                    Self::break_lock(state, settings, CombatLockEvent::BreakFov);
                    return None;
                }
            } else {
                state.outside_fov = Debounce::default();
            }

            if frame.screen_targets_only {
                state.challenge = None;
                state.challenger_margin = None;
                return Some(current);
            }

            let Some(best) = best_candidate(
                frame,
                settings,
                activation_epoch,
                true,
                true,
                air_states,
                closest_shape_point,
                screen_only,
            ) else {
                state.challenge = None;
                state.challenger_margin = None;
                return Some(current);
            };
            if best.key == current.key && best.part == current.part {
                state.challenge = None;
                state.challenger_margin = None;
                return Some(current);
            }
            if best.priority != current.priority {
                state.challenge = None;
                state.challenger_margin = None;
                return Some(if best.priority { best } else { current });
            }
            let required = current.score.total * (1.0 - settings.switch_margin);
            if best.score.total > required {
                state.challenge = None;
                state.challenger_margin = None;
                return Some(current);
            }
            state.challenger_margin = Some(
                ((current.score.total - best.score.total) / current.score.total.abs().max(0.0001))
                    .max(0.0),
            );

            let challenge = state.challenge.get_or_insert(Challenge {
                key: best.key,
                part: best.part,
                started_at: frame.timestamp_qpc,
            });
            if challenge.key != best.key || challenge.part != best.part {
                *challenge = Challenge {
                    key: best.key,
                    part: best.part,
                    started_at: frame.timestamp_qpc,
                };
                return Some(current);
            }
            let dwell = frame.timestamp_qpc.saturating_sub(challenge.started_at);
            if dwell < Duration::from_millis(settings.switch_dwell_ms.into()) {
                return Some(current);
            }
            Self::set_lock(state, best, frame.timestamp_qpc, CombatLockEvent::Switched);
            Some(best)
        }

        pub(super) fn set_lock(
            state: &mut TargetState,
            selected: Candidate,
            now: Duration,
            event: CombatLockEvent,
        ) {
            state.target_lock = Some(TargetLock {
                key: selected.key,
                part: selected.part,
                acquired_at: now,
                visibility_verified: selected.visible == Some(true),
            });
            state.challenge = None;
            state.challenger_margin = None;
            state.lock_event = Some(event);
            state.outside_fov = Debounce::default();
            state.occluded = Debounce::default();
        }

        pub(super) fn break_lock(
            state: &mut TargetState,
            settings: &UniversalTargetingSettings,
            event: CombatLockEvent,
        ) {
            state.target_lock = None;
            state.challenge = None;
            state.challenger_margin = None;
            state.lock_event = Some(event);
            state.outside_fov = Debounce::default();
            state.occluded = Debounce::default();
            if settings.dont_reacquire {
                state.reacquire_blocked = true;
            }
        }

        pub(super) fn update_histories(
            &mut self,
            frame: &CombatFrame,
            settings: &UniversalMotionSettings,
        ) {
            let active = frame
                .players
                .iter()
                .map(|player| player.key)
                .collect::<Vec<_>>();
            self.histories.retain(|key, _| active.contains(key));
            for player in frame.players.iter() {
                let Some(position) = root_position(player).filter(|value| finite_vec3(*value))
                else {
                    continue;
                };
                let history = self.histories.entry(player.key).or_default();
                if history
                    .samples
                    .back()
                    .is_some_and(|sample| sample.sequence == player.sequence)
                {
                    continue;
                }
                if let Some(previous) = history.samples.back().copied() {
                    let elapsed = frame
                        .world_timestamp_qpc
                        .saturating_sub(previous.timestamp)
                        .as_secs_f32();
                    let distance = position.distance(previous.position);
                    let speed = if elapsed > f32::EPSILON {
                        distance / elapsed
                    } else {
                        f32::INFINITY
                    };
                    if distance > settings.teleport_distance_studs
                        || speed > settings.teleport_speed_studs_per_second
                    {
                        history.samples.clear();
                    }
                }
                history.samples.push_back(MotionSample {
                    sequence: player.sequence,
                    timestamp: frame.world_timestamp_qpc,
                    position,
                });
                while history.samples.len() > settings.history_samples as usize {
                    history.samples.pop_front();
                }
                let cutoff = frame
                    .world_timestamp_qpc
                    .saturating_sub(Duration::from_millis(settings.history_window_ms.into()));
                while history
                    .samples
                    .front()
                    .is_some_and(|sample| sample.timestamp < cutoff)
                {
                    history.samples.pop_front();
                }
            }
        }

        pub(super) fn update_air_states(&mut self, frame: &CombatFrame) {
            self.air_states
                .retain(|key, _| frame.players.iter().any(|player| player.key == *key));
            for player in frame.players.iter() {
                let state = self.air_states.entry(player.key).or_default();
                if let Some(grounded) = player.grounded {
                    state.airborne = !grounded;
                    state.stable_since = None;
                    continue;
                }
                let Some(position) = root_position(player).filter(|value| finite_vec3(*value))
                else {
                    *state = AirFallbackState::default();
                    continue;
                };
                let velocity_y = player
                    .root_velocity
                    .filter(|value| finite_vec3(*value))
                    .map(|value| value.y);
                let displacement = self
                    .histories
                    .get(&player.key)
                    .map(recent_vertical_displacement)
                    .unwrap_or_default();
                if !state.airborne {
                    state.airborne =
                        velocity_y.is_some_and(|value| value.abs() > 6.0) || displacement > 0.15;
                    if state.airborne {
                        state.stable_since = None;
                    }
                    continue;
                }
                let exit_velocity = velocity_y.is_none_or(|value| value.abs() < 2.0);
                if !exit_velocity {
                    state.stable_since = None;
                    continue;
                }
                let Some(stable_since) = state.stable_since else {
                    state.stable_since = Some(frame.world_timestamp_qpc);
                    state.stable_y = position.y;
                    continue;
                };
                if (position.y - state.stable_y).abs() >= 0.15 {
                    state.stable_since = Some(frame.world_timestamp_qpc);
                    state.stable_y = position.y;
                    continue;
                }
                if frame.world_timestamp_qpc.saturating_sub(stable_since)
                    >= Duration::from_millis(100)
                {
                    state.airborne = false;
                    state.stable_since = None;
                }
            }
        }

        pub(super) fn motion_estimate(
            &self,
            player: &PlayerData,
            frame: &CombatFrame,
            settings: &UniversalMotionSettings,
        ) -> MotionEstimate {
            let raw = player.root_velocity.filter(|value| finite_vec3(*value));
            if settings.source == UniversalMotionSource::ReportedVelocity {
                return MotionEstimate {
                    raw_velocity: raw,
                    resolved_velocity: raw,
                    confidence: raw.map(|_| 1.0).unwrap_or_default(),
                    ..Default::default()
                };
            }
            let fitted = self
                .histories
                .get(&player.key)
                .map(|history| fit_motion(history, frame, settings))
                .unwrap_or_default();
            if settings.source == UniversalMotionSource::History {
                return MotionEstimate {
                    raw_velocity: raw,
                    resolved_velocity: (fitted.valid
                        && fitted.confidence >= settings.history_confidence)
                        .then_some(fitted.velocity)
                        .filter(|value| finite_vec3(*value)),
                    history_velocity: (fitted.valid && finite_vec3(fitted.velocity))
                        .then_some(fitted.velocity),
                    acceleration: (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
                        .then_some(fitted.acceleration),
                    confidence: fitted.confidence,
                    ..Default::default()
                };
            }

            let history_velocity =
                (fitted.valid && finite_vec3(fitted.velocity)).then_some(fitted.velocity);
            let acceleration = (fitted.acceleration_ready && finite_vec3(fitted.acceleration))
                .then_some(fitted.acceleration);
            let discrepancy = raw.zip(history_velocity).map(|(reported, history)| {
                let difference = reported.distance(history);
                let maximum_speed = vec3_length(reported).max(vec3_length(history));
                difference > 6.0_f32.max(0.35 * maximum_speed)
            });
            let history_ready = fitted.confidence >= settings.history_confidence;
            let mut raw_velocity_rejected = false;
            let resolved = if history_ready {
                if discrepancy == Some(true) {
                    raw_velocity_rejected = true;
                }
                history_velocity
            } else if fitted.confidence >= settings.raw_fallback_confidence {
                raw
            } else {
                None
            };
            MotionEstimate {
                raw_velocity: raw,
                history_velocity,
                acceleration,
                resolved_velocity: resolved,
                confidence: fitted.confidence,
                raw_velocity_rejected,
            }
        }
    }
}
mod targeting {
    use super::*;

    pub(super) fn validate_frame(
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        activation: ActivationState,
    ) -> Option<CombatDropReason> {
        if !activation.focused {
            return Some(CombatDropReason::FocusLost);
        }
        if !activation.authenticated {
            return Some(CombatDropReason::AuthenticationLost);
        }
        if !activation.input_allowed {
            return Some(CombatDropReason::InputBlocked);
        }
        if activation.menu_open {
            return Some(CombatDropReason::MenuOpen);
        }
        if !activation.aimbot_active && !activation.trigger_active && !activation.silent_active {
            return Some(CombatDropReason::Inactive);
        }
        if frame.process.pid == 0
            || frame.process.generation == 0
            || frame.process.image_identity == 0
        {
            return Some(CombatDropReason::InvalidProcess);
        }
        if frame.viewport_generation == 0
            || frame.bounds.width == 0
            || frame.bounds.height == 0
            || !frame.matrix.data.iter().all(|value| value.is_finite())
            || !finite_vec2(frame.anchor)
            || !finite_vec2(frame.crosshair_anchor)
            || frame.cursor_anchor.is_some_and(|value| !finite_vec2(value))
            || !finite_vec3(frame.camera_position)
            || !finite_vec3(frame.camera_forward)
            || !frame
                .camera_rotation
                .data
                .iter()
                .all(|value| value.is_finite())
        {
            return Some(CombatDropReason::InvalidViewport);
        }
        let viewport_limit = frame
            .render_interval
            .saturating_mul(2)
            .max(Duration::from_millis(8))
            .min(Duration::from_millis(50));
        if frame
            .timestamp_qpc
            .saturating_sub(frame.viewport_timestamp_qpc)
            > viewport_limit
        {
            return Some(CombatDropReason::ViewportStale);
        }
        let world_limit = frame
            .control_interval
            .saturating_mul(2)
            .max(Duration::from_millis(75))
            .min(Duration::from_millis(100));
        if frame
            .timestamp_qpc
            .saturating_sub(frame.world_timestamp_qpc)
            > world_limit
        {
            return Some(CombatDropReason::WorldStale);
        }
        if duration_abs_diff(frame.world_timestamp_qpc, frame.viewport_timestamp_qpc) > world_limit
        {
            return Some(CombatDropReason::FrameSkew);
        }
        let aim_available =
            activation.aimbot_active && output_capability(frame, settings.aimbot.output.mode);
        let trigger_available = activation.trigger_active
            && frame.capabilities.relative_mouse
            && (settings.trigger.precision == UniversalTriggerPrecision::AllowApproximate
                || frame.capabilities.precise_parts);
        let silent_available = activation.silent_active
            && frame.capabilities.camera_read
            && frame.capabilities.primitive_read
            && frame.capabilities.primitive_write;
        (!(aim_available || trigger_available || silent_available))
            .then_some(CombatDropReason::MissingCapability)
    }

    pub(super) fn best_candidate(
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        enforce_fov: bool,
        enforce_visibility: bool,
        air_states: &HashMap<PlayerKey, AirFallbackState>,
        closest_shape_point: bool,
        screen_only: bool,
    ) -> Option<Candidate> {
        frame
            .players
            .iter()
            .enumerate()
            .filter_map(|(index, player)| {
                build_candidate(
                    frame,
                    settings,
                    activation_epoch,
                    index,
                    player,
                    None,
                    enforce_fov,
                    enforce_visibility,
                    air_states,
                    closest_shape_point,
                    screen_only,
                )
            })
            .min_by(compare_candidates)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn candidate_for_key(
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        key: PlayerKey,
        locked_part: Option<UniversalAimPart>,
        enforce_fov: bool,
        enforce_visibility: bool,
        air_states: &HashMap<PlayerKey, AirFallbackState>,
        closest_shape_point: bool,
        screen_only: bool,
    ) -> Option<Candidate> {
        frame
            .players
            .iter()
            .enumerate()
            .find(|(_, player)| player.key == key)
            .and_then(|(index, player)| {
                build_candidate(
                    frame,
                    settings,
                    activation_epoch,
                    index,
                    player,
                    locked_part,
                    enforce_fov,
                    enforce_visibility,
                    air_states,
                    closest_shape_point,
                    screen_only,
                )
            })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_candidate(
        frame: &CombatFrame,
        settings: &UniversalTargetingSettings,
        activation_epoch: u64,
        player_index: usize,
        player: &PlayerData,
        locked_part: Option<UniversalAimPart>,
        enforce_fov: bool,
        enforce_visibility: bool,
        air_states: &HashMap<PlayerKey, AirFallbackState>,
        closest_shape_point: bool,
        screen_only: bool,
    ) -> Option<Candidate> {
        if player.address == 0
            || player.control.in_lobby == Some(true)
            || player.character_address == 0
            || player.key.player_address == 0
            || player.key.generation == 0
            || player.control.ignored
            || !player.health.is_finite()
            || !player.max_health.is_finite()
            || player.health <= 0.0
            || frame.target_allowed.is_some_and(|allowed| !allowed(player))
            || (settings.team_check && player.filtered_teammate())
            || (settings.ignore_friends && player.control.friend)
            || (!settings.render_bots && player.filtered_bot())
            || (settings.forcefield_check && player.forcefield)
        {
            return None;
        }
        let root = root_position(player).filter(|value| finite_vec3(*value))?;
        let world_distance = root.distance(frame.local_position);
        if !world_distance.is_finite() || world_distance > settings.range {
            return None;
        }
        let airborne = air_states
            .get(&player.key)
            .is_some_and(|state| state.airborne);
        let anchor = resolve_fov_anchor(frame, settings.fov.anchor);
        let mut selected = select_current_part(
            player,
            frame,
            settings,
            activation_epoch,
            locked_part,
            airborne,
            anchor,
        )?;
        if closest_shape_point && settings.fov.unit == UniversalFovUnit::Pixels {
            let (name, _) = logical_part_entry(player, selected.part)?;
            selected.screen = projected_shape_point(player, &name, selected.world, frame, anchor)
                .unwrap_or(selected.screen);
        }
        let direction = sub_vec3(selected.world, frame.camera_position);
        if (frame.screen_targets_only || screen_only)
            && (selected.screen.x < 0.0
                || selected.screen.y < 0.0
                || selected.screen.x > frame.bounds.width as f32
                || selected.screen.y > frame.bounds.height as f32)
        {
            return None;
        }
        if dot_vec3(frame.camera_forward, direction) <= 0.0 {
            return None;
        }
        if enforce_visibility && settings.wallcheck && selected.visible != Some(true) {
            return None;
        }
        let fov_metric = fov_metric(
            frame,
            selected.world,
            selected.screen,
            settings.fov.unit,
            anchor,
        )?;
        if enforce_fov && settings.fov.gate_enabled && fov_metric > settings.fov.radius {
            return None;
        }
        let health_ratio = if player.max_health > f32::EPSILON {
            (player.health / player.max_health).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let fov_normalized = if settings.fov.radius > f32::EPSILON {
            (fov_metric / settings.fov.radius).max(0.0)
        } else {
            f32::MAX
        };
        let distance_normalized = if settings.range > f32::EPSILON {
            (world_distance / settings.range).max(0.0)
        } else {
            f32::MAX
        };
        let score = match settings.priority {
            UniversalTargetPriority::ClosestToCrosshair => TargetScoreDto {
                total: fov_metric,
                fov: fov_normalized,
                distance: distance_normalized,
                health: health_ratio,
            },
            UniversalTargetPriority::ClosestDistance => TargetScoreDto {
                total: world_distance,
                fov: fov_normalized,
                distance: distance_normalized,
                health: health_ratio,
            },
            UniversalTargetPriority::LowestHealth => TargetScoreDto {
                total: health_ratio,
                fov: fov_normalized,
                distance: distance_normalized,
                health: health_ratio,
            },
            UniversalTargetPriority::Composite => TargetScoreDto {
                total: settings.weights.fov * fov_normalized
                    + settings.weights.distance * distance_normalized
                    + settings.weights.health * health_ratio,
                fov: fov_normalized,
                distance: distance_normalized,
                health: health_ratio,
            },
        };
        score.total.is_finite().then_some(Candidate {
            player_index,
            key: player.key,
            priority: player.control.priority,
            part: selected.part,
            current_world: selected.world,
            current_screen: selected.screen,
            anchor,
            fov_metric,
            visible: selected.visible,
            score,
        })
    }

    pub(super) fn compare_candidates(left: &Candidate, right: &Candidate) -> std::cmp::Ordering {
        right
            .priority
            .cmp(&left.priority)
            .then_with(|| left.score.total.total_cmp(&right.score.total))
            .then_with(|| left.key.player_address.cmp(&right.key.player_address))
            .then_with(|| left.key.generation.cmp(&right.key.generation))
            .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
    }

    pub(super) fn output_capability(frame: &CombatFrame, mode: UniversalCombatOutputMode) -> bool {
        match mode {
            UniversalCombatOutputMode::MouseRelative | UniversalCombatOutputMode::CameraSmooth => {
                frame.capabilities.relative_mouse
            }
            UniversalCombatOutputMode::CameraSnap => {
                frame.capabilities.camera_read && frame.capabilities.camera_write
            }
        }
    }

    pub(super) fn build_silent_decision(
        frame: &CombatFrame,
        evaluation: FeatureEvaluation,
        settings_revision: u64,
    ) -> Option<SilentDecision> {
        let player = &frame.players[evaluation.candidate.player_index];
        let (_, _, part_address) = fixed_part_entry(player, evaluation.candidate.part)?;
        (player.character_address != 0 && part_address != 0).then_some(SilentDecision {
            key: evaluation.candidate.key,
            part: evaluation.candidate.part,
            character_address: player.character_address,
            part_address,
            settings_revision,
            world_point: evaluation.predicted_world,
        })
    }

    pub(super) fn trigger_delay_ms(
        settings: &crate::settings::UniversalTriggerSettings,
        key: PlayerKey,
        settings_revision: u64,
        acquisition: u64,
    ) -> u16 {
        if settings.delay_mode == UniversalTriggerDelayMode::Fixed
            || settings.delay_min_ms >= settings.delay_max_ms
        {
            return settings.delay_min_ms;
        }
        let span = u64::from(settings.delay_max_ms - settings.delay_min_ms) + 1;
        settings.delay_min_ms
            + (deterministic_hash(
                key,
                settings_revision ^ acquisition.rotate_left(23),
                0xD3_1A,
            ) % span) as u16
    }

    pub(super) fn deterministic_roll(key: PlayerKey, revision: u64, salt: u64) -> u8 {
        (deterministic_hash(key, revision, salt) % 100 + 1) as u8
    }

    pub(super) fn deterministic_hash(key: PlayerKey, revision: u64, salt: u64) -> u64 {
        let mut value = key.player_address as u64
            ^ key.generation.rotate_left(17)
            ^ revision.rotate_left(31)
            ^ salt;
        value ^= value >> 30;
        value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value ^= value >> 27;
        value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }
}
pub(crate) use combat_math::has_precise_parts;
use combat_math::{
    add_vec3, dot_vec3, duration_abs_diff, duration_ms, finite_vec2, finite_vec3, normalize_vec3,
    recent_vertical_displacement, root_position, rotate_offset, scale_vec3, sub_vec3,
    valid_rotation, vec3_length,
};
pub(super) use combat_math::{critical_spring_step, smooth_scalar};
use fov::{FeatureEvaluation, PredictionTiming, TargetChannel, aim_part_rank, debounce_ready};
pub(crate) use fov::{combat_fov_radius_pixels, resolve_fov_anchor};
use motion_fit::*;
use prediction::*;
use shape::*;
use targeting::*;

#[cfg(test)]
mod cases {
    use super::*;

    #[cfg(test)]
    mod tests {
        use std::sync::Arc;

        use super::*;

        fn matrix() -> Mat4 {
            let mut matrix = Mat4::default();
            matrix.data[0] = 1.0;
            matrix.data[5] = 1.0;
            matrix.data[14] = 1.0;
            matrix
        }

        fn identity_rotation() -> Mat3 {
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            }
        }

        fn player(address: usize, generation: u64, position: Vec3, velocity: Vec3) -> PlayerData {
            let mut player = PlayerData {
                key: PlayerKey {
                    player_address: address,
                    generation,
                },
                address,
                character_address: address + 1_000,
                health: 100.0,
                max_health: 100.0,
                visible: Some(true),
                distance: position.distance(Vec3::default()),
                position: Some(position),
                root_velocity: Some(velocity),
                updated_at_ms: 1_000,
                sequence: generation,
                ..Default::default()
            };
            player
                .parts
                .insert("HumanoidRootPart".to_string(), position);
            player.parts.insert("Head".to_string(), position);
            player
                .part_addresses
                .insert("Head".to_string(), address + 100);
            player.part_sizes.insert(
                "Head".to_string(),
                Vec3 {
                    x: 2.0,
                    y: 1.0,
                    z: 1.0,
                },
            );
            player
                .part_rotations
                .insert("Head".to_string(), identity_rotation());
            player.part_visibility.insert("Head".to_string(), true);
            player
        }

        fn frame(at_ms: u64, players: Vec<PlayerData>) -> CombatFrame {
            let now = Duration::from_millis(at_ms);
            CombatFrame {
                frame_id: at_ms,
                timestamp_qpc: now,
                process: CombatProcessIdentity {
                    pid: 77,
                    generation: 4,
                    image_identity: 9,
                },
                settings_revision: 3,
                world_sequence: at_ms,
                world_timestamp_qpc: now,
                viewport_generation: 2,
                viewport_anchor_mode: ViewportAnchorMode::Free,
                viewport_timestamp_qpc: now,
                visibility_generation: 4,
                visibility_timestamp_qpc: now,
                render_interval: Duration::from_micros(2_088),
                control_interval: Duration::from_micros(2_088),
                matrix: matrix(),
                bounds: WindowBounds {
                    width: 1_000,
                    height: 1_000,
                    ..Default::default()
                },
                anchor: Vec2 { x: 500.0, y: 500.0 },
                crosshair_anchor: Vec2 { x: 500.0, y: 500.0 },
                cursor_anchor: Some(Vec2 { x: 500.0, y: 500.0 }),
                camera_position: Vec3::default(),
                camera_forward: Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
                camera_address: 500,
                camera_rotation: look_at_rotation(
                    Vec3::default(),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                )
                .unwrap(),
                local_position: Vec3::default(),
                ping_ms: Some(40.0),
                ping_timestamp_qpc: Some(now),
                physical_mouse_down: false,
                capabilities: CombatCapabilities::all(),
                physical_events: Arc::from([]),
                players: Arc::from(players),
                target_allowed: None,
                screen_targets_only: false,
                aim_mouse: None,
            }
        }

        fn active() -> ActivationState {
            ActivationState {
                focused: true,
                authenticated: true,
                input_allowed: true,
                menu_open: false,
                aimbot_active: true,
                trigger_active: false,
                silent_active: false,
                activation_epoch: 1,
            }
        }

        #[test]
        fn hypershot_aim_and_silent_skip_lobby_players_in_ffa() {
            let mut lobby = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            lobby.control.in_lobby = Some(true);
            let mut enemy = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            enemy.control.in_lobby = Some(false);
            let sample = frame(1_000, vec![lobby, enemy]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.team_check = true;
            settings.silent.targeting.team_check = false;
            let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
            assert_eq!(aim.aim.unwrap().key.player_address, 20);
            let silent = TargetingEngine::default().evaluate(
                &sample,
                &settings,
                ActivationState {
                    aimbot_active: false,
                    silent_active: true,
                    ..active()
                },
            );
            assert_eq!(silent.silent.unwrap().key.player_address, 20);
        }

        #[test]
        fn friend_filter_reaches_every_combat_channel() {
            let mut friend = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            friend.control.friend = true;
            let enemy = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let sample = frame(1_000, vec![friend, enemy]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.ignore_friends = true;
            settings.silent.targeting.ignore_friends = true;
            settings.trigger.targeting.ignore_friends = true;

            let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
            assert_eq!(aim.aim.unwrap().key.player_address, 20);

            let silent = TargetingEngine::default().evaluate(
                &sample,
                &settings,
                ActivationState {
                    aimbot_active: false,
                    silent_active: true,
                    ..active()
                },
            );
            assert_eq!(silent.silent.unwrap().key.player_address, 20);

            let trigger = TargetingEngine::default().evaluate(
                &sample,
                &settings,
                ActivationState {
                    aimbot_active: false,
                    trigger_active: true,
                    ..active()
                },
            );
            assert_eq!(trigger.trigger.unwrap().key.player_address, 20);

            settings.aimbot.targeting.ignore_friends = false;
            let unfiltered = TargetingEngine::default().evaluate(&sample, &settings, active());
            assert_eq!(unfiltered.aim.unwrap().key.player_address, 10);
        }

        #[test]
        fn hypershot_profile_actor_reaches_every_combat_channel() {
            let mut actor = player(
                20,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            actor.bot = true;
            actor.teammate = true;
            actor.control.profile_actor = true;
            let sample = frame(1_000, vec![actor]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.render_bots = false;
            settings.aimbot.targeting.team_check = true;
            settings.silent.targeting.render_bots = false;
            settings.silent.targeting.team_check = true;
            settings.trigger.targeting.render_bots = false;
            settings.trigger.targeting.team_check = true;

            let aim = TargetingEngine::default().evaluate(&sample, &settings, active());
            assert_eq!(aim.aim.unwrap().key.player_address, 20);

            let silent = TargetingEngine::default().evaluate(
                &sample,
                &settings,
                ActivationState {
                    aimbot_active: false,
                    silent_active: true,
                    ..active()
                },
            );
            assert_eq!(silent.silent.unwrap().key.player_address, 20);

            let trigger = TargetingEngine::default().evaluate(
                &sample,
                &settings,
                ActivationState {
                    aimbot_active: false,
                    trigger_active: true,
                    ..active()
                },
            );
            assert_eq!(trigger.trigger.unwrap().key.player_address, 20);
        }

        #[test]
        fn district_silent_target_skips_a_closer_spectator() {
            let mut spectator = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            spectator.team_name = Some("Spectator".to_string());
            let mut killer = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            killer.team_name = Some("Killer".to_string());
            let mut sample = frame(1_000, vec![spectator, killer]);
            sample.target_allowed = Some(crate::games::violence_district::player_role::can_act);
            let activation = ActivationState {
                aimbot_active: false,
                silent_active: true,
                ..active()
            };
            let settings = UniversalCombatSettingsV2::default();

            let decision = TargetingEngine::default().evaluate(&sample, &settings, activation);

            assert_eq!(decision.silent.unwrap().key.player_address, 20);
            sample.target_allowed = None;
            let generic = TargetingEngine::default().evaluate(&sample, &settings, activation);
            assert_eq!(generic.silent.unwrap().key.player_address, 10);
        }

        #[test]
        fn vd_aim_keeps_a_valid_target_then_replaces_it_when_it_leaves_the_screen() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.gate_enabled = false;
            let mut engine = TargetingEngine::default();
            for (at, first_x, second_x, expected) in [
                (1000, 1.0, 2.0, 10),
                (1200, 2.0, 0.0, 10),
                (1210, 20.0, 0.0, 20),
            ] {
                let mut sample = frame(
                    at,
                    vec![
                        player(
                            10,
                            1,
                            Vec3 {
                                x: first_x,
                                y: 0.0,
                                z: 10.0,
                            },
                            Vec3::default(),
                        ),
                        player(
                            20,
                            1,
                            Vec3 {
                                x: second_x,
                                y: 0.0,
                                z: 10.0,
                            },
                            Vec3::default(),
                        ),
                    ],
                );
                sample.screen_targets_only = true;
                assert_eq!(
                    engine
                        .evaluate(&sample, &settings, active())
                        .aim
                        .unwrap()
                        .key
                        .player_address,
                    expected
                );
            }
        }

        #[test]
        fn district_silent_target_rechecks_a_locked_survivor() {
            use crate::services::players::PlayerLifeState;

            for state in [
                PlayerLifeState::Downed,
                PlayerLifeState::Carried,
                PlayerLifeState::Hooked,
                PlayerLifeState::Unknown,
            ] {
                let mut survivor = player(
                    10,
                    1,
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                    Vec3::default(),
                );
                survivor.team_name = Some("Survivors".to_string());
                survivor.life_state = PlayerLifeState::Alive;
                let mut sample = frame(1_000, vec![survivor.clone()]);
                sample.target_allowed = Some(crate::games::violence_district::player_role::can_act);
                let activation = ActivationState {
                    aimbot_active: false,
                    silent_active: true,
                    ..active()
                };
                let settings = UniversalCombatSettingsV2::default();
                let mut engine = TargetingEngine::default();
                assert!(
                    engine
                        .evaluate(&sample, &settings, activation)
                        .silent
                        .is_some()
                );

                survivor.life_state = state;
                let mut next = frame(1_010, vec![survivor]);
                next.target_allowed = sample.target_allowed;
                let decision = engine.evaluate(&next, &settings, activation);

                assert!(
                    decision.silent.is_none(),
                    "retained invalid survivor: {state:?}"
                );
                assert_eq!(decision.drop_reason, Some(CombatDropReason::NoTarget));
            }
        }

        #[test]
        fn prediction_never_changes_current_pose_acquisition() {
            let moving = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 2.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            let still = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let frame = frame(1_000, vec![still, moving]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 300.0;
            settings.aimbot.targeting.wallcheck = false;
            settings.aimbot.targeting.prediction.enabled = false;
            let mut engine = TargetingEngine::default();

            let base = engine.evaluate(&frame, &settings, active());
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
            settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
            settings.aimbot.targeting.prediction.manual_vertical_ms = 200.0;
            let predicted = engine.evaluate(&frame, &settings, active());

            assert_eq!(base.target_key(), predicted.target_key());
            assert_eq!(base.target_key().unwrap().player_address, 10);
            assert_ne!(
                base.aim.unwrap().world_point,
                predicted.aim.unwrap().world_point
            );
        }

        #[test]
        fn wallcheck_does_not_aim_past_the_verified_current_point() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 20.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.wallcheck = true;
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
            settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target]),
                &settings,
                active(),
            );
            let aim = decision.aim.unwrap();

            assert_eq!(aim.world_point, aim.current_world_point);
            assert_eq!(decision.telemetry.effective_lead_ms, Some(0.0));
        }

        #[test]
        fn mouse_aim_does_not_follow_prediction_offscreen() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 100.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.wallcheck = false;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
            settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target]),
                &settings,
                active(),
            );
            let aim = decision.aim.unwrap();

            assert_eq!(aim.world_point, aim.current_world_point);
            assert_eq!(decision.telemetry.effective_lead_ms, Some(0.0));
        }

        #[test]
        fn manual_prediction_uses_milliseconds_exactly() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 16.0,
                    y: 4.0,
                    z: 0.0,
                },
            );
            let base_frame = frame(1_000, vec![target]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;
            settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
            settings.aimbot.targeting.prediction.manual_vertical_ms = 100.0;

            let decision = TargetingEngine::default().evaluate(&base_frame, &settings, active());
            let aim = decision.aim.unwrap();

            assert!((aim.world_point.x - 3.2).abs() < 0.0001);
            assert!((aim.world_point.y - 0.4).abs() < 0.0001);
            assert_eq!(decision.telemetry.effective_lead_ms, Some(200.0));

            settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Current;
            let current = TargetingEngine::default().evaluate(&base_frame, &settings, active());
            assert_eq!(
                current.aim.unwrap().world_point,
                base_frame.players[0].parts["Head"]
            );
        }

        #[test]
        fn resolver_requires_history_span_ignores_duplicates_and_resets_teleports() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
            let mut engine = TargetingEngine::default();
            let mut last = None;

            for index in 0..8u64 {
                let at_ms = 1_000 + index * 12;
                let mut target = player(
                    10,
                    1,
                    Vec3 {
                        x: 16.0 * index as f32 * 0.012,
                        y: 0.0,
                        z: 10.0,
                    },
                    Vec3 {
                        x: 16.0,
                        y: 0.0,
                        z: 0.0,
                    },
                );
                target.sequence = index + 1;
                last = Some(engine.evaluate(&frame(at_ms, vec![target]), &settings, active()));
                if index == 0 {
                    assert!(last.as_ref().unwrap().telemetry.history_velocity.is_none());
                    assert!(last.as_ref().unwrap().telemetry.acceleration.is_none());
                }
                if index == 3 {
                    assert!(last.as_ref().unwrap().telemetry.motion_confidence.unwrap() < 0.5);
                }
            }
            let resolved = last.unwrap();
            assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
            assert!(
                (resolved.telemetry.history_velocity.unwrap().x - 16.0).abs() < 0.01,
                "history fit must recover the timestamped velocity"
            );
            assert!(resolved.telemetry.acceleration.is_some());

            let key = resolved.target_key().unwrap();
            let before_duplicate = engine.histories[&key].samples.len();
            let mut duplicate = player(
                10,
                1,
                Vec3 {
                    x: 500.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            duplicate.sequence = 8;
            engine.evaluate(&frame(1_090, vec![duplicate]), &settings, active());
            assert_eq!(engine.histories[&key].samples.len(), before_duplicate);

            let mut teleported = player(
                10,
                1,
                Vec3 {
                    x: 100.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            teleported.sequence = 9;
            engine.evaluate(&frame(1_100, vec![teleported]), &settings, active());
            assert_eq!(engine.histories[&key].samples.len(), 1);
        }

        #[test]
        fn resolver_recovers_acceleration_rejects_bad_raw_velocity_and_resets_on_respawn() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.motion_model =
                UniversalMotionModel::ConstantAcceleration;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
            let mut engine = TargetingEngine::default();
            let mut resolved = CombatDecision::default();

            for index in 0..9u64 {
                let seconds = index as f32 * 0.012;
                let mut target = player(
                    10,
                    1,
                    Vec3 {
                        x: 0.5 * 200.0 * seconds * seconds,
                        y: 0.0,
                        z: 10.0,
                    },
                    Vec3 {
                        x: -20.0,
                        y: 0.0,
                        z: 0.0,
                    },
                );
                target.sequence = index + 1;
                resolved = engine.evaluate(
                    &frame(1_000 + index * 12, vec![target]),
                    &settings,
                    active(),
                );
            }

            assert!(resolved.telemetry.motion_confidence.unwrap() >= 0.85);
            assert!(resolved.telemetry.raw_velocity_rejected);
            assert!(resolved.telemetry.history_velocity.unwrap().x > 0.0);
            assert!(
                (resolved.telemetry.acceleration.unwrap().x - 200.0).abs() < 1.0,
                "quadratic history fit must recover acceleration"
            );

            let old_key = resolved.target_key().unwrap();
            let mut respawned = player(
                10,
                2,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            respawned.sequence = 1;
            let fresh = engine.evaluate(&frame(1_120, vec![respawned]), &settings, active());

            assert!(!engine.histories.contains_key(&old_key));
            assert!(fresh.telemetry.history_velocity.is_none());
            assert_eq!(fresh.target_key().unwrap().generation, 2);
        }

        #[test]
        fn projectile_prediction_returns_gravity_compensated_aim_point_or_no_solution() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                Vec3::default(),
            );
            let base_frame = frame(1_000, vec![target]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.gate_enabled = false;
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.motion_model = UniversalMotionModel::Projectile;
            settings.aimbot.targeting.prediction.projectile.available = true;
            settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
            settings.aimbot.targeting.prediction.projectile.gravity = 50.0;
            settings
                .aimbot
                .targeting
                .prediction
                .projectile
                .max_flight_ms = 2_000.0;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

            let solved = TargetingEngine::default().evaluate(&base_frame, &settings, active());
            assert!(solved.aim.unwrap().world_point.y > 0.0);
            assert!(solved.telemetry.trajectory_screen_points.len() >= 2);

            settings.aimbot.targeting.prediction.projectile.launch_speed = 1.0;
            let impossible = TargetingEngine::default().evaluate(&base_frame, &settings, active());
            assert_eq!(
                impossible.drop_reason,
                Some(CombatDropReason::ProjectileNoSolution)
            );
            assert!(impossible.aim.is_none());

            settings.aimbot.targeting.prediction.projectile.radius = 101.0;
            let radius_intercept =
                TargetingEngine::default().evaluate(&base_frame, &settings, active());
            assert!(radius_intercept.aim.is_some());

            let moving = player(
                20,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 100.0,
                },
                Vec3 {
                    x: 16.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            let moving_frame = frame(1_000, vec![moving]);
            settings.aimbot.targeting.prediction.projectile.launch_speed = 200.0;
            settings.aimbot.targeting.prediction.projectile.radius = 0.0;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::SnapshotOnly;
            let snapshot = TargetingEngine::default()
                .evaluate(&moving_frame, &settings, active())
                .aim
                .unwrap()
                .world_point;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::ManualTime;
            settings.aimbot.targeting.prediction.manual_horizontal_ms = 200.0;
            let preled = TargetingEngine::default()
                .evaluate(&moving_frame, &settings, active())
                .aim
                .unwrap()
                .world_point;
            assert!(preled.x - snapshot.x > 3.0);

            settings.aimbot.targeting.prediction.projectile.launch_speed = 100.0;
            settings.aimbot.targeting.prediction.projectile.radius = 0.0;
            settings.aimbot.targeting.wallcheck = true;
            let mut unverified_frame = base_frame.clone();
            unverified_frame.capabilities.trajectory = false;
            let unverified =
                TargetingEngine::default().evaluate(&unverified_frame, &settings, active());
            assert_eq!(
                unverified.drop_reason,
                Some(CombatDropReason::TrajectoryUnverified)
            );
        }

        #[test]
        fn auto_latency_uses_only_verified_network_model_and_fresh_ping() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 16.0,
                    y: 0.0,
                    z: 0.0,
                },
            );
            let frame = frame(2_000, vec![target]);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
            settings.aimbot.targeting.prediction.network_model =
                UniversalNetworkModel::ClientEvaluated;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::ReportedVelocity;

            let client = TargetingEngine::default().evaluate(&frame, &settings, active());
            assert!((client.aim.unwrap().world_point.x - 0.32).abs() < 0.0001);
            assert_eq!(client.telemetry.network_ms, Some(20.0));

            settings.aimbot.targeting.prediction.network_model =
                UniversalNetworkModel::ServerRewind;
            let rewind = TargetingEngine::default().evaluate(&frame, &settings, active());
            assert_eq!(rewind.aim.unwrap().world_point.x, 0.0);
            assert_eq!(rewind.telemetry.network_ms, Some(0.0));

            settings.aimbot.targeting.prediction.network_model =
                UniversalNetworkModel::ClientEvaluated;
            let mut stale = frame.clone();
            stale.ping_timestamp_qpc = Some(Duration::from_millis(999));
            let stale_ping = TargetingEngine::default().evaluate(&stale, &settings, active());
            assert_eq!(stale_ping.aim.unwrap().world_point.x, 0.0);
            assert_eq!(stale_ping.telemetry.network_ms, Some(0.0));
        }

        #[test]
        fn degree_fov_is_resolution_independent() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut low = frame(1_000, vec![target.clone()]);
            low.bounds.width = 800;
            low.bounds.height = 600;
            low.anchor = Vec2 { x: 400.0, y: 300.0 };
            let mut high = frame(1_000, vec![target]);
            high.bounds.width = 3_840;
            high.bounds.height = 2_160;
            high.anchor = Vec2 {
                x: 1_920.0,
                y: 1_080.0,
            };
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.unit = UniversalFovUnit::Degrees;
            settings.aimbot.targeting.fov.radius = 6.0;

            let low_decision = TargetingEngine::default().evaluate(&low, &settings, active());
            let high_decision = TargetingEngine::default().evaluate(&high, &settings, active());

            assert_eq!(low_decision.target_key(), high_decision.target_key());
            assert_eq!(
                low_decision.telemetry.fov_metric,
                high_decision.telemetry.fov_metric
            );
        }

        #[test]
        fn each_fov_anchor_selects_from_its_own_screen_origin() {
            let near_crosshair = player(
                10,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let near_cursor = player(
                20,
                1,
                Vec3 {
                    x: 3.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut frame = frame(1_000, vec![near_cursor, near_crosshair]);
            frame.crosshair_anchor = Vec2 { x: 500.0, y: 500.0 };
            frame.cursor_anchor = Some(Vec2 { x: 650.0, y: 500.0 });
            frame.anchor = frame.cursor_anchor.unwrap();
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.radius = 500.0;

            settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Crosshair;
            let crosshair = TargetingEngine::default().evaluate(&frame, &settings, active());
            settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Cursor;
            let cursor = TargetingEngine::default().evaluate(&frame, &settings, active());
            settings.aimbot.targeting.fov.anchor = UniversalFovAnchor::Auto;
            let automatic = TargetingEngine::default().evaluate(&frame, &settings, active());

            assert_eq!(crosshair.target_key().unwrap().player_address, 10);
            assert_eq!(cursor.target_key().unwrap().player_address, 20);
            assert_eq!(automatic.target_key(), cursor.target_key());
            assert_eq!(cursor.telemetry.anchor_point, frame.cursor_anchor);
        }

        #[test]
        fn sticky_challenger_uses_margin_and_time_not_frame_count() {
            let first = player(
                10,
                1,
                Vec3 {
                    x: 0.5,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let challenger = player(
                20,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 500.0;
            let mut engine = TargetingEngine::default();
            let acquired = engine.evaluate(&frame(1_000, vec![first.clone()]), &settings, active());
            assert_eq!(acquired.target_key().unwrap().player_address, 10);

            for at_ms in [1_001, 1_004, 1_008, 1_016, 1_032, 1_064, 1_074] {
                let decision = engine.evaluate(
                    &frame(at_ms, vec![first.clone(), challenger.clone()]),
                    &settings,
                    active(),
                );
                assert_eq!(decision.target_key().unwrap().player_address, 10);
            }
            let switched =
                engine.evaluate(&frame(1_076, vec![first, challenger]), &settings, active());
            assert_eq!(switched.target_key().unwrap().player_address, 20);
        }

        #[test]
        fn non_sticky_physical_mouse_motion_hands_aim_to_the_new_crosshair_target() {
            let near_crosshair = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let away_from_crosshair = player(
                20,
                1,
                Vec3 {
                    x: 5.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 500.0;
            settings.aimbot.targeting.sticky = false;
            let mut engine = TargetingEngine::default();

            let acquired = engine.evaluate(
                &frame(
                    1_000,
                    vec![near_crosshair.clone(), away_from_crosshair.clone()],
                ),
                &settings,
                active(),
            );
            assert_eq!(acquired.target_key().unwrap().player_address, 10);

            let mut moving = frame(
                1_004,
                vec![near_crosshair.clone(), away_from_crosshair.clone()],
            );
            moving.aim_mouse = Some(AimMouse {
                sequence: 4,
                moved: true,
                count_limit: None,
            });
            let handed_off = engine.evaluate(&moving, &settings, active());
            assert!(handed_off.aim.is_none());
            assert!(engine.aim_state.target_lock.is_none());

            let moved_away = player(
                10,
                1,
                Vec3 {
                    x: 5.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let moved_to = player(
                20,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let reacquired = engine.evaluate(
                &frame(1_008, vec![moved_away, moved_to]),
                &settings,
                active(),
            );
            assert_eq!(reacquired.target_key().unwrap().player_address, 20);
        }

        #[test]
        fn sticky_aim_keeps_its_target_through_physical_mouse_motion() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 500.0;
            settings.aimbot.targeting.sticky = true;
            let mut engine = TargetingEngine::default();

            let acquired =
                engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, active());
            assert_eq!(acquired.target_key().unwrap().player_address, 10);

            let mut moving = frame(1_004, vec![target]);
            moving.aim_mouse = Some(AimMouse {
                sequence: 4,
                moved: true,
                count_limit: None,
            });
            let retained = engine.evaluate(&moving, &settings, active());

            assert_eq!(retained.target_key().unwrap().player_address, 10);
            assert_eq!(engine.locked_target().unwrap().0.player_address, 10);
        }

        #[test]
        fn stale_snapshot_does_not_forget_the_sticky_target() {
            let locked = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let challenger = player(
                20,
                1,
                Vec3 {
                    x: 0.01,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 500.0;
            let mut engine = TargetingEngine::default();

            let acquired =
                engine.evaluate(&frame(1_000, vec![locked.clone()]), &settings, active());
            assert_eq!(acquired.target_key().unwrap().player_address, 10);

            let mut stale = frame(1_100, vec![locked.clone(), challenger.clone()]);
            stale.world_timestamp_qpc = Duration::from_millis(1_000);
            assert_eq!(
                engine.evaluate(&stale, &settings, active()).drop_reason,
                Some(CombatDropReason::WorldStale)
            );

            let resumed =
                engine.evaluate(&frame(1_104, vec![locked, challenger]), &settings, active());
            assert_eq!(resumed.target_key().unwrap().player_address, 10);
        }

        #[test]
        fn stale_wallcheck_blocks_only_the_channel_that_requires_it() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut stale = frame(1_100, vec![target]);
            stale.visibility_timestamp_qpc = Duration::from_millis(1_000);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.wallcheck = true;
            settings.silent.targeting.wallcheck = false;
            let mut engine = TargetingEngine::default();

            assert!(matches!(
                engine.evaluate_channel(
                    TargetChannel::Aim,
                    &stale,
                    &settings.aimbot.targeting,
                    1,
                    true,
                ),
                Err(CombatDropReason::VisibilityStale)
            ));
            assert!(
                engine
                    .evaluate_channel(
                        TargetChannel::Silent,
                        &stale,
                        &settings.silent.targeting,
                        1,
                        false,
                    )
                    .unwrap()
                    .is_some()
            );
        }

        #[test]
        fn wallcheck_acquires_a_visibility_probe_before_aiming() {
            let mut unknown = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            unknown.visible = None;
            unknown.part_visibility.clear();
            let mut first_frame = frame(1_000, vec![unknown.clone()]);
            first_frame.visibility_generation = 0;
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.wallcheck = true;
            let mut engine = TargetingEngine::default();

            let first = engine.evaluate(&first_frame, &settings, active());

            assert!(first.aim.is_none());
            assert_eq!(
                engine.locked_target().map(|(key, _)| key.player_address),
                Some(10)
            );

            let mut hidden = unknown;
            hidden.visible = Some(false);
            hidden.part_visibility.insert("Head".to_string(), false);
            let visible = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut second_frame = frame(1_004, vec![hidden, visible]);
            second_frame.visibility_generation = 1;
            let second = engine.evaluate(&second_frame, &settings, active());

            assert_eq!(second.aim.unwrap().key.player_address, 20);
        }

        #[test]
        fn mouse_aim_does_not_acquire_an_offscreen_target_without_a_fov_gate() {
            let offscreen = player(
                10,
                1,
                Vec3 {
                    x: 20.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.gate_enabled = false;

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![offscreen]),
                &settings,
                active(),
            );

            assert!(decision.aim.is_none());
        }

        #[test]
        fn sticky_occlusion_counts_unique_visibility_samples() {
            let visible = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut hidden = visible.clone();
            hidden.visible = Some(false);
            hidden.part_visibility.insert("Head".to_string(), false);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.wallcheck = true;
            settings.aimbot.targeting.occlusion_break_ms = 50;
            let mut engine = TargetingEngine::default();

            engine.evaluate(&frame(1_000, vec![visible]), &settings, active());
            assert!(engine.aim_state.target_lock.is_some());

            let mut first_hidden = frame(1_004, vec![hidden.clone()]);
            first_hidden.visibility_generation = 5;
            engine.evaluate(&first_hidden, &settings, active());
            assert!(engine.aim_state.target_lock.is_some());

            let mut repeated_sample = frame(1_008, vec![hidden.clone()]);
            repeated_sample.visibility_generation = 5;
            engine.evaluate(&repeated_sample, &settings, active());
            assert!(engine.aim_state.target_lock.is_some());

            let mut second_sample = frame(1_012, vec![hidden]);
            second_sample.visibility_generation = 6;
            engine.evaluate(&second_sample, &settings, active());
            assert!(engine.aim_state.target_lock.is_none());
        }

        #[test]
        fn sticky_fov_break_timing_is_stable_across_refresh_rates() {
            let inside = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let outside = player(
                10,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fov.radius = 20.0;
            settings.aimbot.targeting.fov.break_scale = 1.25;
            settings.aimbot.targeting.break_dwell_ms = 100;
            let mut observed = Vec::new();

            for rate in [60_u64, 144, 240, 479, 1_000] {
                let mut engine = TargetingEngine::default();
                engine.evaluate(&frame(1_000, vec![inside.clone()]), &settings, active());
                let step_ms = (1_000.0 / rate as f64).ceil() as u64;
                let mut elapsed = 0;
                loop {
                    let mut current = frame(1_000 + elapsed, vec![outside.clone()]);
                    current.render_interval = Duration::from_secs_f64(1.0 / rate as f64);
                    current.control_interval = current.render_interval;
                    engine.evaluate(&current, &settings, active());
                    if engine.aim_state.target_lock.is_none() {
                        observed.push(elapsed);
                        break;
                    }
                    elapsed += step_ms;
                    assert!(elapsed < 200);
                }
            }
            let minimum = observed.iter().copied().min().unwrap();
            let maximum = observed.iter().copied().max().unwrap();
            assert!(maximum - minimum <= 8, "break timing drift: {observed:?}");
        }

        #[test]
        fn dont_reacquire_waits_for_a_new_activation_epoch() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.dont_reacquire = true;
            let mut engine = TargetingEngine::default();
            let activation = active();

            engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
            engine.evaluate(&frame(1_004, Vec::new()), &settings, activation);
            let blocked =
                engine.evaluate(&frame(1_008, vec![target.clone()]), &settings, activation);
            assert!(blocked.aim.is_none());
            assert_eq!(
                engine.aim_state.lock_event,
                Some(CombatLockEvent::ReacquireBlocked)
            );

            let reacquired = engine.evaluate(
                &frame(1_012, vec![target]),
                &settings,
                ActivationState {
                    activation_epoch: 2,
                    ..activation
                },
            );
            assert!(reacquired.aim.is_some());
        }

        #[test]
        fn stale_or_skewed_frame_fails_closed() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut stale = frame(1_000, vec![target]);
            stale.world_timestamp_qpc = Duration::from_millis(900);

            let decision = TargetingEngine::default().evaluate(
                &stale,
                &UniversalCombatSettingsV2::default(),
                active(),
            );

            assert!(decision.aim.is_none());
            assert_eq!(decision.drop_reason, Some(CombatDropReason::WorldStale));
        }

        #[test]
        fn completed_world_snapshot_remains_usable_between_roster_scans() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut latest = frame(1_000, vec![target]);
            latest.world_timestamp_qpc = Duration::from_millis(940);

            let decision = TargetingEngine::default().evaluate(
                &latest,
                &UniversalCombatSettingsV2::default(),
                active(),
            );

            assert!(decision.aim.is_some());
            assert_eq!(decision.drop_reason, None);
        }

        #[test]
        fn deterministic_tie_break_uses_player_key() {
            let high = player(
                20,
                2,
                Vec3 {
                    x: 0.5,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let low = player(
                10,
                1,
                Vec3 {
                    x: -0.5,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let frame = frame(1_000, vec![high, low]);

            let decision = TargetingEngine::default().evaluate(
                &frame,
                &UniversalCombatSettingsV2::default(),
                active(),
            );

            assert_eq!(decision.target_key().unwrap().player_address, 10);
        }

        #[test]
        fn alive_is_a_hard_gate_even_for_a_legacy_disabled_health_setting() {
            let mut dead = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            dead.health = 0.0;
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.health_check = false;

            let decision =
                TargetingEngine::default().evaluate(&frame(1_000, vec![dead]), &settings, active());

            assert!(decision.aim.is_none());
            assert_eq!(decision.drop_reason, Some(CombatDropReason::NoTarget));
        }

        #[test]
        fn every_target_priority_uses_its_declared_score() {
            let crosshair = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 20.0,
                },
                Vec3::default(),
            );
            let close = player(
                20,
                1,
                Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 5.0,
                },
                Vec3::default(),
            );
            let mut low_health = player(
                30,
                1,
                Vec3 {
                    x: 2.0,
                    y: 0.0,
                    z: 15.0,
                },
                Vec3::default(),
            );
            low_health.health = 10.0;
            let players = vec![crosshair, close, low_health];
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.gate_enabled = false;
            settings.aimbot.targeting.weights = crate::settings::UniversalScoreWeights {
                fov: 0.0,
                distance: 1.0,
                health: 0.0,
            };

            for (priority, expected) in [
                (UniversalTargetPriority::ClosestToCrosshair, 10),
                (UniversalTargetPriority::ClosestDistance, 20),
                (UniversalTargetPriority::LowestHealth, 30),
                (UniversalTargetPriority::Composite, 20),
            ] {
                settings.aimbot.targeting.priority = priority;
                let decision = TargetingEngine::default().evaluate(
                    &frame(1_000, players.clone()),
                    &settings,
                    active(),
                );
                assert_eq!(decision.target_key().unwrap().player_address, expected);
            }
        }

        #[test]
        fn manual_priority_wins_and_manual_ignore_is_a_hard_gate() {
            let close = player(
                10,
                1,
                Vec3 {
                    x: 0.1,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut marked = player(
                20,
                1,
                Vec3 {
                    x: 3.0,
                    y: 0.0,
                    z: 20.0,
                },
                Vec3::default(),
            );
            marked.control.priority = true;
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.gate_enabled = false;

            let priority = TargetingEngine::default().evaluate(
                &frame(1_000, vec![close.clone(), marked.clone()]),
                &settings,
                active(),
            );
            assert_eq!(priority.target_key().unwrap().player_address, 20);

            marked.control.priority = false;
            marked.control.ignored = true;
            let ignored = TargetingEngine::default().evaluate(
                &frame(1_000, vec![close, marked]),
                &settings,
                active(),
            );
            assert_eq!(ignored.target_key().unwrap().player_address, 10);
        }

        #[test]
        fn hit_part_methods_are_exact_visible_and_activation_locked() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.5,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            target.parts.insert(
                "Head".to_string(),
                Vec3 {
                    x: 2.0,
                    y: 0.0,
                    z: 10.0,
                },
            );

            let mut missing = target.clone();
            missing.parts.remove("Head");
            let rejected = TargetingEngine::default().evaluate(
                &frame(1_000, vec![missing]),
                &settings,
                active(),
            );
            assert!(rejected.aim.is_none());

            settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestPart;
            let closest = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target.clone()]),
                &settings,
                active(),
            );
            assert_eq!(
                closest.aim.unwrap().part,
                UniversalAimPart::HumanoidRootPart
            );

            settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::ClosestVisiblePart;
            target
                .part_visibility
                .insert("HumanoidRootPart".to_string(), false);
            target.part_visibility.insert("Head".to_string(), true);
            let visible = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target.clone()]),
                &settings,
                active(),
            );
            assert_eq!(visible.aim.unwrap().part, UniversalAimPart::Head);

            settings.aimbot.targeting.hit_part_mode = UniversalHitPartMode::RandomLocked;
            let mut engine = TargetingEngine::default();
            let first = engine
                .evaluate(&frame(1_000, vec![target.clone()]), &settings, active())
                .aim
                .unwrap()
                .part;
            let second = engine
                .evaluate(&frame(1_004, vec![target]), &settings, active())
                .aim
                .unwrap()
                .part;
            assert_eq!(first, second);
        }

        #[test]
        fn fixed_parts_accept_r6_aliases_without_changing_the_logical_part() {
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            target.parts.insert(
                "Torso".to_string(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fixed_part = UniversalAimPart::UpperTorso;

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target]),
                &settings,
                active(),
            );

            assert_eq!(decision.aim.unwrap().part, UniversalAimPart::UpperTorso);
        }

        #[test]
        fn exponential_smoothing_is_refresh_rate_invariant() {
            let error = 20.0;
            let once = smooth_scalar(
                error,
                Duration::from_millis(16),
                UniversalSmoothingMethod::Exponential,
                90.0,
                720.0,
            );
            let mut remaining = error;
            for _ in 0..4 {
                remaining -= smooth_scalar(
                    remaining,
                    Duration::from_millis(4),
                    UniversalSmoothingMethod::Exponential,
                    90.0,
                    720.0,
                );
            }

            assert!((once - (error - remaining)).abs() < 0.0001);
        }

        #[test]
        fn every_smoothing_contract_is_stable_from_sixty_to_one_thousand_hertz() {
            let rates = [60u32, 144, 240, 479, 1_000];
            let mut exponential_results = Vec::new();
            let mut spring_results = Vec::new();
            let mut constant_results = Vec::new();
            for rate in rates {
                let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
                assert_eq!(
                    smooth_scalar(20.0, interval, UniversalSmoothingMethod::Snap, 90.0, 720.0,),
                    20.0
                );

                let mut exponential_error = 20.0;
                let mut spring_error = 20.0;
                let mut spring_velocity = 0.0;
                let mut constant_error = 1_000.0;
                for _ in 0..rate {
                    exponential_error -= smooth_scalar(
                        exponential_error,
                        interval,
                        UniversalSmoothingMethod::Exponential,
                        90.0,
                        720.0,
                    );
                    let spring_step =
                        critical_spring_step(spring_error, &mut spring_velocity, interval, 90.0);
                    assert!(spring_step.signum() == spring_error.signum() || spring_step == 0.0);
                    assert!(spring_step.abs() <= spring_error.abs());
                    spring_error -= spring_step;
                    constant_error -= smooth_scalar(
                        constant_error,
                        interval,
                        UniversalSmoothingMethod::ConstantRate,
                        90.0,
                        720.0,
                    );
                }
                exponential_results.push(20.0 - exponential_error);
                spring_results.push(20.0 - spring_error);
                constant_results.push(1_000.0 - constant_error);
            }
            for results in [exponential_results, spring_results, constant_results] {
                let minimum = results.iter().copied().fold(f32::INFINITY, f32::min);
                let maximum = results.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                assert!(maximum - minimum < 0.05, "refresh-rate drift: {results:?}");
            }
        }

        #[test]
        fn precise_trigger_shape_uses_part_rotation() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut straight = frame(1_000, vec![target.clone()]);
            straight.anchor = Vec2 { x: 540.0, y: 500.0 };
            let straight_hit = predicted_shape_test(
                &straight.players[0],
                UniversalAimPart::Head,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                &straight,
                UniversalTriggerHitTest::SelectedPart,
                UniversalTriggerPrecision::PreciseOnly,
                straight.anchor,
                1.0,
                0.0,
            )
            .unwrap();
            assert!(straight_hit.contains);
            assert!(!straight_hit.approximate);

            let mut rotated_target = target;
            rotated_target.part_rotations.insert(
                "Head".to_string(),
                Mat3 {
                    data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                },
            );
            let mut rotated = frame(1_000, vec![rotated_target]);
            rotated.anchor = straight.anchor;
            let rotated_hit = predicted_shape_test(
                &rotated.players[0],
                UniversalAimPart::Head,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                &rotated,
                UniversalTriggerHitTest::SelectedPart,
                UniversalTriggerPrecision::PreciseOnly,
                rotated.anchor,
                1.0,
                0.0,
            )
            .unwrap();
            assert!(!rotated_hit.contains);
            assert!(!rotated_hit.approximate);
        }

        #[test]
        fn projected_obb_rejects_empty_corners_of_its_screen_aabb() {
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let diagonal = std::f32::consts::FRAC_1_SQRT_2;
            target.part_rotations.insert(
                "Head".to_string(),
                Mat3 {
                    data: [
                        diagonal, -diagonal, 0.0, diagonal, diagonal, 0.0, 0.0, 0.0, 1.0,
                    ],
                },
            );
            let mut frame = frame(1_000, vec![target]);
            let shape = projected_part_bounds(
                &frame.players[0],
                "Head",
                frame.players[0].parts["Head"],
                &frame,
                1.0,
                UniversalTriggerPrecision::PreciseOnly,
            )
            .unwrap();
            frame.anchor = shape.minimum;

            let tested = predicted_shape_test(
                &frame.players[0],
                UniversalAimPart::Head,
                frame.players[0].parts["Head"],
                &frame,
                UniversalTriggerHitTest::SelectedPart,
                UniversalTriggerPrecision::PreciseOnly,
                frame.anchor,
                1.0,
                0.0,
            )
            .unwrap();

            assert!(shape.hull_len >= 4);
            assert!(!tested.contains);
            assert!(
                screen_distance(
                    frame.anchor,
                    closest_point_on_projected_shape(frame.anchor, &shape).unwrap()
                ) > 1.0
            );
        }

        #[test]
        fn trigger_precision_fails_closed_or_marks_fallback() {
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            target.part_rotations.clear();
            let frame = frame(1_000, vec![target]);
            let strict = predicted_shape_test(
                &frame.players[0],
                UniversalAimPart::Head,
                frame.players[0].parts["Head"],
                &frame,
                UniversalTriggerHitTest::SelectedPart,
                UniversalTriggerPrecision::PreciseOnly,
                frame.anchor,
                1.0,
                0.0,
            );
            let fallback = predicted_shape_test(
                &frame.players[0],
                UniversalAimPart::Head,
                frame.players[0].parts["Head"],
                &frame,
                UniversalTriggerHitTest::SelectedPart,
                UniversalTriggerPrecision::AllowApproximate,
                frame.anchor,
                1.0,
                0.0,
            )
            .unwrap();

            assert!(strict.is_none());
            assert!(fallback.contains);
            assert!(fallback.approximate);
            assert!(!has_precise_parts(&frame.players));
        }

        #[test]
        fn telemetry_exposes_the_predicted_selected_shape() {
            let frame = frame(
                1_000,
                vec![player(
                    10,
                    1,
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                    Vec3::default(),
                )],
            );

            let decision = TargetingEngine::default().evaluate(
                &frame,
                &UniversalCombatSettingsV2::default(),
                active(),
            );

            let minimum = decision.telemetry.selected_shape_min.unwrap();
            let maximum = decision.telemetry.selected_shape_max.unwrap();
            assert!(minimum.x < maximum.x);
            assert!(minimum.y < maximum.y);
            assert!(decision.telemetry.selected_shape_points.len() >= 4);
            assert!(!decision.telemetry.approximate_shape);
        }

        #[test]
        fn trigger_fov_uses_the_closest_point_on_the_current_shape() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 1.2,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let mut settings = UniversalCombatSettingsV2::default();
            settings.trigger.targeting.fov.radius = 20.0;
            let mut activation = active();
            activation.aimbot_active = false;
            activation.trigger_active = true;

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target]),
                &settings,
                activation,
            );

            assert_eq!(decision.telemetry.target_player_address, Some(10));
            assert!(decision.telemetry.fov_metric.unwrap() <= 20.0);
        }

        #[test]
        fn air_override_survives_apex_and_exits_after_stable_landing() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
            settings.aimbot.targeting.air_part_enabled = true;
            settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
            let mut engine = TargetingEngine::default();

            let jumping = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 0.0,
                    y: 7.0,
                    z: 0.0,
                },
            );
            let airborne = engine.evaluate(&frame(1_000, vec![jumping]), &settings, active());
            assert_eq!(
                airborne.aim.unwrap().part,
                UniversalAimPart::HumanoidRootPart
            );

            let apex = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let apex_decision = engine.evaluate(&frame(1_050, vec![apex]), &settings, active());
            assert_eq!(
                apex_decision.aim.unwrap().part,
                UniversalAimPart::HumanoidRootPart
            );

            for at_ms in [1_100, 1_199] {
                let landing = player(
                    10,
                    1,
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    },
                    Vec3::default(),
                );
                let decision = engine.evaluate(&frame(at_ms, vec![landing]), &settings, active());
                assert_eq!(
                    decision.aim.unwrap().part,
                    UniversalAimPart::HumanoidRootPart
                );
            }
            let landed = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let grounded = engine.evaluate(&frame(1_200, vec![landed]), &settings, active());
            assert_eq!(grounded.aim.unwrap().part, UniversalAimPart::Head);
        }

        #[test]
        fn adapter_grounded_state_overrides_velocity_fallback() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.fixed_part = UniversalAimPart::Head;
            settings.aimbot.targeting.air_part_enabled = true;
            settings.aimbot.targeting.air_part = UniversalAimPart::HumanoidRootPart;
            let mut target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 0.0,
                    y: 100.0,
                    z: 0.0,
                },
            );
            target.grounded = Some(true);

            let decision = TargetingEngine::default().evaluate(
                &frame(1_000, vec![target]),
                &settings,
                active(),
            );

            assert_eq!(decision.aim.unwrap().part, UniversalAimPart::Head);
        }

        #[test]
        fn trigger_phase_advances_only_after_trigger_dispatch_receipt() {
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );
            let frame = frame(1_000, vec![target]);
            let settings = UniversalCombatSettingsV2::default();
            let activation = ActivationState {
                focused: true,
                authenticated: true,
                input_allowed: true,
                trigger_active: true,
                activation_epoch: 1,
                ..Default::default()
            };
            let mut engine = TargetingEngine::default();

            let ready = engine.evaluate(&frame, &settings, activation);
            assert_eq!(
                ready.telemetry.trigger_phase,
                Some(UniversalTriggerPhase::Ready)
            );
            assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);
            engine.record_dispatch(&ready, Some(CombatInputOwner::PhysicalReplay), true, 0.1);
            assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Ready);
            engine.record_dispatch(&ready, Some(CombatInputOwner::Trigger), true, 0.1);
            assert_eq!(engine.trigger_runtime.phase, UniversalTriggerPhase::Fired);

            let mut release_frame = frame.clone();
            release_frame.frame_id = 2;
            release_frame.world_sequence = 2;
            release_frame.timestamp_qpc = Duration::from_millis(1_004);
            release_frame.world_timestamp_qpc = release_frame.timestamp_qpc;
            release_frame.viewport_timestamp_qpc = release_frame.timestamp_qpc;
            release_frame.visibility_timestamp_qpc = release_frame.timestamp_qpc;
            let release = engine.evaluate(&release_frame, &settings, activation);
            assert_eq!(release.trigger.unwrap().action, TriggerAction::Release);
            engine.record_dispatch(&release, Some(CombatInputOwner::Trigger), true, 0.1);
            assert_eq!(
                engine.trigger_runtime.phase,
                UniversalTriggerPhase::Cooldown
            );
        }

        #[test]
        fn trigger_dwell_restarts_when_the_projected_shape_changes() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.trigger.delay_min_ms = 100;
            settings.trigger.delay_max_ms = 100;
            let activation = ActivationState {
                focused: true,
                authenticated: true,
                input_allowed: true,
                trigger_active: true,
                activation_epoch: 1,
                ..Default::default()
            };
            let mut engine = TargetingEngine::default();
            let target = player(
                10,
                1,
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3::default(),
            );

            let first = engine.evaluate(&frame(1_000, vec![target.clone()]), &settings, activation);
            assert!(first.trigger.is_none());
            assert_eq!(engine.trigger_phase(), UniversalTriggerPhase::Dwelling);

            let mut changed = target;
            changed.part_sizes.insert(
                "Head".to_string(),
                Vec3 {
                    x: 2.5,
                    y: 1.0,
                    z: 1.0,
                },
            );
            let changed_frame =
                engine.evaluate(&frame(1_050, vec![changed.clone()]), &settings, activation);
            assert!(changed_frame.trigger.is_none());

            let too_soon =
                engine.evaluate(&frame(1_101, vec![changed.clone()]), &settings, activation);
            assert!(too_soon.trigger.is_none());
            let ready = engine.evaluate(&frame(1_151, vec![changed]), &settings, activation);
            assert_eq!(ready.trigger.unwrap().action, TriggerAction::Press);
        }

        #[test]
        fn random_trigger_delay_is_bounded_and_seeded_per_acquisition() {
            let settings = crate::settings::UniversalTriggerSettings {
                delay_mode: UniversalTriggerDelayMode::RandomRange,
                delay_min_ms: 20,
                delay_max_ms: 80,
                ..Default::default()
            };
            let key = PlayerKey {
                player_address: 10,
                generation: 3,
            };
            let first = trigger_delay_ms(&settings, key, 9, 1);
            let repeated = trigger_delay_ms(&settings, key, 9, 1);
            let second = trigger_delay_ms(&settings, key, 9, 2);

            assert_eq!(first, repeated);
            assert!((20..=80).contains(&first));
            assert!((20..=80).contains(&second));
            assert_ne!(first, second);
        }

        #[test]
        fn hot_path_budget_for_thirty_two_players_and_eighteen_parts() {
            const __parts: [&str; 18] = [
                "Head",
                "HumanoidRootPart",
                "UpperTorso",
                "LowerTorso",
                "LeftUpperArm",
                "LeftLowerArm",
                "LeftHand",
                "RightUpperArm",
                "RightLowerArm",
                "RightHand",
                "LeftUpperLeg",
                "LeftLowerLeg",
                "LeftFoot",
                "RightUpperLeg",
                "RightLowerLeg",
                "RightFoot",
                "Torso",
                "Left Arm",
            ];

            let players = (0..32usize)
                .map(|index| {
                    let position = Vec3 {
                        x: (index as f32 - 15.5) * 0.12,
                        y: 0.0,
                        z: 30.0 + index as f32 * 0.05,
                    };
                    let mut target = player(10_000 + index * 1_000, 1, position, Vec3::default());
                    for (part_index, name) in __parts.iter().enumerate() {
                        let part_position = Vec3 {
                            x: position.x + (part_index % 3) as f32 * 0.04,
                            y: position.y + part_index as f32 * 0.07,
                            z: position.z,
                        };
                        target.parts.insert((*name).to_string(), part_position);
                        target
                            .part_addresses
                            .insert((*name).to_string(), target.address + 100 + part_index);
                        target.part_sizes.insert(
                            (*name).to_string(),
                            Vec3 {
                                x: 1.0,
                                y: 1.0,
                                z: 1.0,
                            },
                        );
                        target
                            .part_rotations
                            .insert((*name).to_string(), identity_rotation());
                        target.part_visibility.insert((*name).to_string(), true);
                    }
                    target
                })
                .collect::<Vec<_>>();
            let mut frame = frame(1_000, players);
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.gate_enabled = false;
            settings.aimbot.targeting.wallcheck = false;
            settings.silent.targeting.sticky = false;
            settings.silent.targeting.fov.gate_enabled = false;
            settings.silent.targeting.wallcheck = false;
            settings.trigger.targeting.sticky = false;
            settings.trigger.targeting.fov.gate_enabled = false;
            settings.trigger.targeting.wallcheck = false;
            settings.trigger.hit_test = UniversalTriggerHitTest::WholeAvatar;
            settings.trigger.precision = UniversalTriggerPrecision::PreciseOnly;
            settings.trigger.delay_min_ms = 1_000;
            settings.trigger.delay_max_ms = 1_000;
            let activation = ActivationState {
                focused: true,
                authenticated: true,
                input_allowed: true,
                aimbot_active: true,
                trigger_active: true,
                silent_active: true,
                activation_epoch: 1,
                ..Default::default()
            };
            let mut engine = TargetingEngine::default();

            let mut samples = Vec::with_capacity(2_000);
            for index in 0..2_128u64 {
                let now = Duration::from_micros(1_000_000 + index * 2_088);
                frame.frame_id = index + 1;
                frame.world_sequence = index + 1;
                frame.timestamp_qpc = now;
                frame.world_timestamp_qpc = now;
                frame.viewport_timestamp_qpc = now;
                frame.visibility_timestamp_qpc = now;
                frame.visibility_generation = index + 1;
                let started = std::time::Instant::now();
                let decision = engine.evaluate(&frame, &settings, activation);
                std::hint::black_box(decision);
                if index >= 128 {
                    samples.push(started.elapsed().as_secs_f64() * 1_000.0);
                }
            }
            samples.sort_by(f64::total_cmp);
            let p95 = samples[samples.len() * 95 / 100];
            let p99 = samples[samples.len() * 99 / 100];
            let maximum = *samples.last().unwrap();
            let p95_budget = 0.5;
            let p99_budget = 1.0;

            eprintln!("combat hot path: p95={p95:.3}ms p99={p99:.3}ms max={maximum:.3}ms");
            assert!(
                p95 <= p95_budget,
                "p95 {p95:.3} ms exceeded {p95_budget} ms"
            );
            assert!(
                p99 <= p99_budget,
                "p99 {p99:.3} ms exceeded {p99_budget} ms"
            );
            assert!(p99 < 16.0, "p99 {p99:.3} ms exposed a cadence plateau");
        }

        #[test]
        fn one_hundred_thousand_extreme_frames_never_emit_non_finite_output() {
            let mut settings = UniversalCombatSettingsV2::default();
            settings.aimbot.targeting.sticky = false;
            settings.aimbot.targeting.fov.gate_enabled = false;
            settings.aimbot.targeting.range = 2_000_000.0;
            settings.aimbot.targeting.prediction.enabled = true;
            settings.aimbot.targeting.prediction.lead_mode = UniversalLeadMode::AutoLatency;
            settings.aimbot.targeting.motion.source = UniversalMotionSource::AutoResolver;
            let mut engine = TargetingEngine::default();
            let mut seed = 0xA70C_1C5E_D15C_A11Eu64;

            for index in 0..100_000u64 {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let signed = |bits: u64, scale: f32| {
                    let unit = ((bits >> 16) as u32) as f32 / u32::MAX as f32;
                    (unit * 2.0 - 1.0) * scale
                };
                let position = Vec3 {
                    x: signed(seed, 1_000_000.0),
                    y: signed(seed.rotate_left(21), 1_000_000.0),
                    z: 1.0 + signed(seed.rotate_left(42), 999_999.0).abs(),
                };
                let velocity = Vec3 {
                    x: signed(seed.rotate_left(7), 300.0),
                    y: signed(seed.rotate_left(29), 300.0),
                    z: signed(seed.rotate_left(51), 300.0),
                };
                let at_ms = 1_000 + index.saturating_mul(2);
                let mut generated = frame(at_ms, vec![player(10, 1, position, velocity)]);
                generated.world_sequence = index + 1;
                generated.frame_id = index + 1;
                let decision = engine.evaluate(&generated, &settings, active());
                if let Some(aim) = decision.aim {
                    assert!(finite_vec3(aim.world_point));
                    assert!(finite_vec2(aim.screen_point));
                }
                for value in [
                    decision.telemetry.fov_metric,
                    decision.telemetry.capture_age_ms,
                    decision.telemetry.dispatch_ms,
                    decision.telemetry.network_ms,
                    decision.telemetry.effective_lead_ms,
                    decision.telemetry.motion_confidence,
                ]
                .into_iter()
                .flatten()
                {
                    assert!(value.is_finite());
                }
            }
        }
    }
}
