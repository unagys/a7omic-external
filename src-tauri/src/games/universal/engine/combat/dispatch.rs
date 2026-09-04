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

const __READBACK_EPSILON: f32 = 0.001;
const __RESTORE_WINDOW: Duration = Duration::from_millis(25);
const __INITIAL_DEGREES_PER_COUNT: f32 = 0.15;
const __MAX_INITIAL_MOUSE_COUNTS: f32 = 96.0;

pub(crate) trait CombatDispatchBackend {
    fn process_identity(&self) -> CombatProcessIdentity;
    fn settings_revision(&self) -> u64;
    fn now_qpc(&self) -> Duration;
    fn send_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String>;
    fn send_mouse_button(&mut self, pressed: bool) -> Result<(), String>;
    fn read_usize(&self, address: usize) -> Result<usize, String>;
    fn read_vec3(&self, address: usize) -> Result<Vec3, String>;
    fn write_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String>;
    fn restore_vec3(&mut self, address: usize, value: Vec3) -> Result<(), String> {
        self.write_vec3(address, value)
    }
    fn read_mat3(&self, address: usize) -> Result<Mat3, String>;
    fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String>;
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

    fn send_mouse_button(&mut self, pressed: bool) -> Result<(), String> {
        match self
            .input
            .send_input(InputRequest::MouseButton { pressed })?
        {
            InputDispatchReceipt::MouseButton(value) if value == pressed => Ok(()),
            _ => Err("input dispatcher returned the wrong mouse-button receipt".to_string()),
        }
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
        crate::process::write_value(&self.process.cleanup(), address, &value).map_err(string_error)
    }

    fn read_mat3(&self, address: usize) -> Result<Mat3, String> {
        self.process.read(address).map_err(string_error)
    }

    fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String> {
        self.process.write(address, &value).map_err(string_error)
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
}

#[derive(Clone, Copy, Debug)]
struct SilentDispatchTransaction {
    process: CombatProcessIdentity,
    key: PlayerKey,
    character_address: usize,
    part_address: usize,
    primitive_address: usize,
    original_position: Vec3,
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
                x: __INITIAL_DEGREES_PER_COUNT,
                y: __INITIAL_DEGREES_PER_COUNT,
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
        if let Some(transaction) = self.silent.take() {
            let valid = backend.process_identity() == transaction.process
                && player_slice_identity_matches(
                    players,
                    transaction.key,
                    transaction.character_address,
                    transaction.part_address,
                );
            if valid {
                let mut restored = false;
                for _ in 0..3 {
                    if self.restore_once(backend, transaction).is_ok() {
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
                self.silent = Some(transaction);
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                receipt.blocked = true;
                receipt.silent_phase = SilentDispatchPhase::Blocked;
                receipt.error =
                    Some("silent emergency restore skipped for stale generation".to_string());
            }
        }
        if self.trigger_down || self.physical_down || self.release_pending {
            match backend.send_mouse_button(false) {
                Ok(()) => {
                    self.trigger_down = false;
                    self.physical_down = false;
                    self.release_pending = false;
                    receipt.applied = true;
                    receipt.mouse_pressed = false;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(match receipt.error.take() {
                        Some(previous) => format!("{previous}; {error}"),
                        None => error,
                    });
                }
            }
        }
        self.pending_events.clear();
        self.finish_receipt(receipt, started, backend)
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

mod combat_dispatch_apply;
mod combat_dispatch_helpers;
mod mouse;
mod silent;
use combat_dispatch_helpers::*;

#[cfg(test)]
#[path = "dispatch/combat_dispatch_tests.rs"]
mod cases;
