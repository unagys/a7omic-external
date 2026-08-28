use super::combat_v2::{
    AimDecision, CombatInputOwner, PhysicalButtonEvent, SilentDecision, TriggerAction,
    TriggerDecision, critical_spring_step, smooth_scalar,
};
use super::target::part_names;
use super::*;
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
    fn read_mat3(&self, address: usize) -> Result<Mat3, String>;
    fn write_mat3(&mut self, address: usize, value: Mat3) -> Result<(), String>;
}

pub(crate) struct RuntimeDispatchBackend<'a> {
    pub(crate) process: &'a TargetProcess,
    pub(crate) input: &'a mut WindowsInput,
    pub(crate) settings_revision: u64,
    pub(crate) now_qpc: Duration,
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
        self.now_qpc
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
    pub(crate) fn physical_mouse_down(&self) -> bool {
        self.physical_down
    }

    #[cfg(test)]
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
                    receipt.applied = true;
                    receipt.silent_restored = true;
                    receipt.silent_phase = SilentDispatchPhase::Restored;
                    self.silent_phase = SilentDispatchPhase::Restored;
                } else {
                    self.silent_blocked = true;
                    self.silent_phase = SilentDispatchPhase::Blocked;
                    receipt.blocked = true;
                    receipt.silent_phase = SilentDispatchPhase::Blocked;
                    receipt.error = Some("silent emergency restore failed".to_string());
                }
            } else {
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                receipt.blocked = true;
                receipt.silent_phase = SilentDispatchPhase::Blocked;
                receipt.error =
                    Some("silent emergency restore skipped for stale generation".to_string());
            }
        }
        if self.trigger_down || self.physical_down {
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
                    receipt.error = Some(error);
                }
            }
        }
        self.pending_events.clear();
        self.finish_receipt(receipt, started, backend)
    }

    pub(crate) fn dispatch(
        &mut self,
        decision: &CombatDecision,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
    ) -> DispatchReceipt {
        let started = backend.now_qpc();
        let process_changed = self.sync_context(frame, settings);
        if matches!(
            decision.drop_reason,
            Some(
                CombatDropReason::FocusLost
                    | CombatDropReason::AuthenticationLost
                    | CombatDropReason::InputBlocked
                    | CombatDropReason::MenuOpen
                    | CombatDropReason::InvalidProcess
            )
        ) {
            self.reset_output_tracking(self.sensitivity);
        }
        self.update_mouse_calibration(frame);
        self.queue_events(frame);
        let mut receipt = DispatchReceipt {
            silent_phase: self.silent_phase,
            blocked: self.silent_blocked,
            ..Default::default()
        };

        if process_changed {
            let lost_silent = self.silent.take().is_some();
            let needed_release = self.trigger_down || self.physical_down;
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
            if needed_release {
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
                        receipt.error = Some(error);
                    }
                }
            }
            self.pending_events.clear();
            if lost_silent {
                self.silent_blocked = true;
                self.silent_phase = SilentDispatchPhase::Blocked;
                receipt.blocked = true;
                receipt.silent_phase = SilentDispatchPhase::Blocked;
                receipt.error =
                    Some("silent restore blocked because process identity changed".to_string());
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

        if let Some(transaction) = self.silent {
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
            }
        }

        if receipt.blocked && self.silent.is_some() {
            return self.finish_receipt(receipt, started, backend);
        }

        if self.release_pending
            || (decision.drop_reason.is_some() && (self.trigger_down || self.physical_down))
        {
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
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
                    receipt.error = Some(error);
                }
            }
            return self.finish_receipt(receipt, started, backend);
        }

        if self.trigger_down
            && (!matches!(decision.owner, Some(CombatInputOwner::Trigger))
                || !dispatch_frame_matches(frame, backend))
        {
            receipt.owner = Some(CombatInputOwner::EmergencyRestore);
            match backend.send_mouse_button(false) {
                Ok(()) => {
                    self.trigger_down = false;
                    self.release_pending = false;
                    receipt.applied = true;
                    receipt.mouse_pressed = false;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(error);
                }
            }
            return self.finish_receipt(receipt, started, backend);
        }

        let wants_silent = decision.silent.is_some()
            && self.pending_events.front() == Some(&PhysicalButtonEvent::Down);
        if wants_silent {
            receipt.owner = Some(CombatInputOwner::Silent);
            let silent = decision.silent.expect("checked above");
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
                    let replayed = self.replay_next_event(backend, &mut receipt);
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
            if (pressed && (self.trigger_down || self.physical_down || self.silent.is_some()))
                || (!pressed && !self.trigger_down)
            {
                return self.finish_receipt(receipt, started, backend);
            }
            match backend.send_mouse_button(pressed) {
                Ok(()) => {
                    self.trigger_down = pressed;
                    if !pressed {
                        self.release_pending = false;
                    }
                    receipt.applied = true;
                    receipt.mouse_pressed = pressed;
                }
                Err(error) => {
                    self.release_pending = true;
                    receipt.error = Some(error);
                }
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
            UniversalCombatOutputMode::MouseRelative => {
                receipt.owner = Some(CombatInputOwner::RelativeMouse);
                match self.dispatch_mouse(frame, settings, backend, aim) {
                    Ok(applied) => receipt.applied = applied,
                    Err(error) => receipt.error = Some(error),
                }
            }
            UniversalCombatOutputMode::CameraSmooth | UniversalCombatOutputMode::CameraSnap => {
                receipt.owner = Some(CombatInputOwner::Camera);
                match self.dispatch_camera(frame, settings, backend, aim) {
                    Ok(applied) => receipt.applied = applied,
                    Err(error) => receipt.error = Some(error),
                }
            }
        }
        self.finish_receipt(receipt, started, backend)
    }

    fn sync_context(&mut self, frame: &CombatFrame, settings: &UniversalCombatSettingsV2) -> bool {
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

    fn reset_output_tracking(&mut self, sensitivity: f32) {
        self.calibration = None;
        self.calibration_ready = false;
        self.mouse_remainder = Vec2::default();
        self.mouse_spring_velocity = Vec2::default();
        self.last_mouse_rate = Vec2::default();
        self.camera_spring_velocity = 0.0;
        self.degrees_per_count = Vec2 {
            x: __INITIAL_DEGREES_PER_COUNT / sensitivity.max(0.01),
            y: __INITIAL_DEGREES_PER_COUNT / sensitivity.max(0.01),
        };
        self.last_camera_rate = 0.0;
        self.last_camera_at = None;
    }

    fn queue_events(&mut self, frame: &CombatFrame) {
        if self.last_event_frame == Some(frame.frame_id) {
            return;
        }
        self.last_event_frame = Some(frame.frame_id);
        self.pending_events
            .extend(frame.physical_events.iter().copied());
    }

    fn replay_next_event(
        &mut self,
        backend: &mut impl CombatDispatchBackend,
        receipt: &mut DispatchReceipt,
    ) -> bool {
        let Some(event) = self.pending_events.front().copied() else {
            return false;
        };
        let pressed = event == PhysicalButtonEvent::Down;
        match backend.send_mouse_button(pressed) {
            Ok(()) => {
                self.pending_events.pop_front();
                self.physical_down = pressed;
                if !pressed {
                    self.release_pending = false;
                }
                receipt.mouse_pressed = pressed;
                true
            }
            Err(error) => {
                self.release_pending = true;
                receipt.error = Some(error);
                false
            }
        }
    }

    fn start_silent(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
        silent: SilentDecision,
    ) -> Result<(), String> {
        if self.silent_blocked {
            return Err("silent redirect is blocked until reconnect or safe reset".to_string());
        }
        validate_silent(frame, backend, silent)?;
        let primitive_address = backend.read_usize(
            silent
                .part_address
                .checked_add(offsets::base_part::PRIMITIVE)
                .ok_or_else(|| "part primitive address overflowed".to_string())?,
        )?;
        if primitive_address == 0 {
            return Err("selected part primitive is unavailable".to_string());
        }
        let position_address = primitive_address
            .checked_add(offsets::primitive::POSITION)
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
            .checked_add(offsets::camera::ROTATION)
            .ok_or_else(|| "camera rotation address overflowed".to_string())?;
        let rotation = backend.read_mat3(rotation_address)?;
        let redirect_position =
            redirect_target(frame.camera_position, rotation, silent.world_point)
                .ok_or_else(|| "camera forward ray is invalid".to_string())?;
        validate_silent(frame, backend, silent)?;
        let current_primitive = backend.read_usize(
            silent
                .part_address
                .checked_add(offsets::base_part::PRIMITIVE)
                .ok_or_else(|| "part primitive address overflowed".to_string())?,
        )?;
        if current_primitive != primitive_address {
            return Err("selected part primitive changed before redirect".to_string());
        }
        if let Err(error) = backend.write_vec3(position_address, redirect_position) {
            let restore =
                self.restore_after_failed_redirect(backend, position_address, original_position);
            return Err(match restore {
                Ok(()) => format!("part redirect write failed: {error}"),
                Err(restore_error) => format!("{error}; {restore_error}"),
            });
        }
        let redirected = match backend.read_vec3(position_address) {
            Ok(value) => value,
            Err(error) => {
                let restore = self.restore_after_failed_redirect(
                    backend,
                    position_address,
                    original_position,
                );
                return Err(match restore {
                    Ok(()) => format!("part redirect readback failed: {error}"),
                    Err(restore_error) => format!("{error}; {restore_error}"),
                });
            }
        };
        if redirected.distance(redirect_position) > __READBACK_EPSILON {
            self.restore_after_failed_redirect(backend, position_address, original_position)?;
            return Err("part redirect readback did not match".to_string());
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
        self.silent = Some(SilentDispatchTransaction {
            process: frame.process,
            key: silent.key,
            character_address: silent.character_address,
            part_address: silent.part_address,
            primitive_address,
            original_position,
            settings_revision: frame.settings_revision,
            restore_at: now.saturating_add(hold),
            retry_until: now.saturating_add(__RESTORE_WINDOW),
            retries: 0,
        });
        self.silent_phase = SilentDispatchPhase::Redirected;
        if let Err(error) = backend.send_mouse_button(true) {
            let transaction = self.silent.take().expect("transaction was just stored");
            let restore = self.restore_after_failed_redirect(
                backend,
                position_address,
                transaction.original_position,
            );
            if restore.is_ok() {
                self.silent_phase = SilentDispatchPhase::Restored;
            }
            return Err(match restore {
                Ok(()) => error,
                Err(restore_error) => format!("{error}; {restore_error}"),
            });
        }
        self.physical_down = true;
        self.silent_phase = SilentDispatchPhase::ClickReplayed;
        Ok(())
    }

    fn restore_after_failed_redirect(
        &mut self,
        backend: &mut impl CombatDispatchBackend,
        position_address: usize,
        original_position: Vec3,
    ) -> Result<(), String> {
        for _ in 0..3 {
            if backend
                .write_vec3(position_address, original_position)
                .is_ok()
                && backend
                    .read_vec3(position_address)
                    .is_ok_and(|value| value.distance(original_position) <= __READBACK_EPSILON)
            {
                return Ok(());
            }
        }
        self.silent_blocked = true;
        self.silent_phase = SilentDispatchPhase::Blocked;
        Err("part restore failed after redirect readback mismatch".to_string())
    }

    fn restore_silent(
        &mut self,
        frame: &CombatFrame,
        backend: &mut impl CombatDispatchBackend,
        mut transaction: SilentDispatchTransaction,
    ) -> Result<bool, String> {
        self.silent_phase = SilentDispatchPhase::Restoring;
        if !restore_frame_matches(frame, backend)
            || transaction.process != frame.process
            || !player_identity_matches(
                frame,
                transaction.key,
                transaction.character_address,
                transaction.part_address,
            )
        {
            self.silent = None;
            self.silent_blocked = true;
            self.silent_phase = SilentDispatchPhase::Blocked;
            return Err("silent restore blocked because target generation changed".to_string());
        }
        if self.restore_once(backend, transaction).is_ok() {
            self.silent = None;
            self.silent_phase = SilentDispatchPhase::Restored;
            return Ok(true);
        }
        transaction.retries = transaction.retries.saturating_add(1);
        if transaction.retries >= 3 || backend.now_qpc() > transaction.retry_until {
            self.silent = None;
            self.silent_blocked = true;
            self.silent_phase = SilentDispatchPhase::Blocked;
            return Err("silent restore failed after three attempts or 25 ms".to_string());
        }
        self.silent = Some(transaction);
        Ok(false)
    }

    fn restore_once(
        &self,
        backend: &mut impl CombatDispatchBackend,
        transaction: SilentDispatchTransaction,
    ) -> Result<(), String> {
        let position_address = transaction
            .primitive_address
            .checked_add(offsets::primitive::POSITION)
            .ok_or_else(|| "primitive position address overflowed".to_string())?;
        backend.write_vec3(position_address, transaction.original_position)?;
        let restored = backend.read_vec3(position_address)?;
        if restored.distance(transaction.original_position) > __READBACK_EPSILON {
            return Err("silent restore readback did not match".to_string());
        }
        Ok(())
    }

    fn update_mouse_calibration(&mut self, frame: &CombatFrame) {
        let Some(sample) = self.calibration.take() else {
            return;
        };
        if sample.process != frame.process
            || sample.settings_revision != frame.settings_revision
            || sample.camera_address != frame.camera_address
        {
            return;
        }
        let Some((yaw, pitch)) = camera_angles(frame.camera_rotation) else {
            return;
        };
        if sample.x_counts != 0 {
            let observed = wrap_degrees(yaw - sample.yaw_degrees).abs()
                / sample.x_counts.unsigned_abs() as f32;
            if (0.001..=10.0).contains(&observed) {
                self.degrees_per_count.x = self.degrees_per_count.x * 0.8 + observed * 0.2;
                self.calibration_ready = true;
            }
        }
        if sample.y_counts != 0 {
            let observed =
                (pitch - sample.pitch_degrees).abs() / sample.y_counts.unsigned_abs() as f32;
            if (0.001..=10.0).contains(&observed) {
                self.degrees_per_count.y = self.degrees_per_count.y * 0.8 + observed * 0.2;
                self.calibration_ready = true;
            }
        }
    }

    fn dispatch_mouse(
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
        let smoothing = settings.aimbot.output.smoothing;
        let (requested_x, requested_y) =
            if smoothing.method == UniversalSmoothingMethod::CriticalSpring {
                (
                    critical_spring_step(
                        yaw_error,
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
                        yaw_error,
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
            __MAX_INITIAL_MOUSE_COUNTS
        };
        let raw_x = (x_step / self.degrees_per_count.x.max(0.001) + self.mouse_remainder.x)
            .clamp(-initial_cap, initial_cap);
        let raw_y = (y_step / self.degrees_per_count.y.max(0.001) + self.mouse_remainder.y)
            .clamp(-initial_cap, initial_cap);
        let x = raw_x.round() as i32;
        let y = raw_y.round() as i32;
        self.mouse_remainder = Vec2 {
            x: raw_x - x as f32,
            y: raw_y - y as f32,
        };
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
        self.calibration = Some(MouseCalibrationSample {
            process: frame.process,
            settings_revision: frame.settings_revision,
            camera_address: frame.camera_address,
            yaw_degrees: yaw,
            pitch_degrees: pitch,
            x_counts: x,
            y_counts: y,
        });
        Ok(true)
    }

    fn dispatch_camera(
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
            .checked_add(offsets::camera::ROTATION)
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
        if matrix_distance(written, rotation) > __READBACK_EPSILON {
            return Err("camera write readback did not match".to_string());
        }
        self.last_camera_rate = step / seconds;
        self.last_camera_at = Some(backend.now_qpc());
        Ok(true)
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

fn limit_axis_step(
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

fn dispatch_frame_matches(frame: &CombatFrame, backend: &impl CombatDispatchBackend) -> bool {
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

fn restore_frame_matches(frame: &CombatFrame, backend: &impl CombatDispatchBackend) -> bool {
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

fn validate_aim(frame: &CombatFrame, aim: AimDecision) -> Result<(), String> {
    let player = frame
        .players
        .iter()
        .find(|player| player.key == aim.key)
        .ok_or_else(|| "aim target generation changed before dispatch".to_string())?;
    let parts =
        part_names(aim.part).ok_or_else(|| "aim target part is not dispatchable".to_string())?;
    if !parts.iter().any(|part| player.parts.contains_key(*part)) {
        return Err("aim target part changed before dispatch".to_string());
    }
    Ok(())
}

fn validate_trigger(frame: &CombatFrame, trigger: TriggerDecision) -> Result<(), String> {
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

fn validate_silent(
    frame: &CombatFrame,
    backend: &impl CombatDispatchBackend,
    silent: SilentDecision,
) -> Result<(), String> {
    if !dispatch_frame_matches(frame, backend)
        || silent.settings_revision != frame.settings_revision
        || !frame.capabilities.primitive_read
        || !frame.capabilities.primitive_write
        || !frame.capabilities.camera_read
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

fn player_identity_matches(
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

fn player_slice_identity_matches(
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

fn camera_angles(rotation: Mat3) -> Option<(f32, f32)> {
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

fn angular_error(frame: &CombatFrame, target: Vec3) -> Option<(f32, f32)> {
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

fn angular_error_for_rotation(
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

fn camera_response_ms(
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

fn wrap_degrees(value: f32) -> f32 {
    (value + 180.0).rem_euclid(360.0) - 180.0
}

fn rotation_error_degrees(left: Mat3, right: Mat3) -> Option<f32> {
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

fn matrix_distance(left: Mat3, right: Mat3) -> f32 {
    left.data
        .iter()
        .zip(right.data)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0, f32::max)
}

fn redirect_target(position: Vec3, rotation: Mat3, target: Vec3) -> Option<Vec3> {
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
        fail_write: bool,
        vec3_write_attempts: usize,
        vec3_read_failures_after_write: Cell<usize>,
        fail_button: bool,
        button_failures_remaining: usize,
        button_attempts: usize,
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
                fail_write: false,
                vec3_write_attempts: 0,
                vec3_read_failures_after_write: Cell::new(0),
                fail_button: false,
                button_failures_remaining: 0,
                button_attempts: 0,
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

        fn send_mouse_button(&mut self, pressed: bool) -> Result<(), String> {
            self.button_attempts = self.button_attempts.saturating_add(1);
            if self.button_failures_remaining > 0 {
                self.button_failures_remaining -= 1;
                return Err("button failed".to_string());
            }
            if self.fail_button {
                return Err("button failed".to_string());
            }
            self.operations.push(Operation::Button(pressed));
            Ok(())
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
            if self.fail_write {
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
            if self.fail_write {
                return Err("write failed".to_string());
            }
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
        }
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
            .checked_add(offsets::base_part::PRIMITIVE)
            .unwrap();
        let position_address = primitive_address
            .checked_add(offsets::primitive::POSITION)
            .unwrap();
        let rotation_address = frame
            .camera_address
            .checked_add(offsets::camera::ROTATION)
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

        let receipt =
            CombatDispatcher::default().dispatch(&decision, &frame, &settings, &mut backend);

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
    fn settings_change_restores_before_any_new_output() {
        let first = frame(&[PhysicalButtonEvent::Down]);
        let decision = silent_decision(&first);
        let mut settings = UniversalCombatSettingsV2::default();
        settings.silent.hold_mode = UniversalRedirectHoldMode::Manual;
        settings.silent.redirect_hold_ms = 16;
        let (mut backend, position_address, original) = silent_backend(&first);
        let mut dispatcher = CombatDispatcher::default();
        assert!(
            dispatcher
                .dispatch(&decision, &first, &settings, &mut backend)
                .silent_redirected
        );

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
        assert!(!backend.operations.iter().any(|operation| matches!(
            operation,
            Operation::Move(_, _) | Operation::WriteMat3(_, _)
        )));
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
        backend.fail_write = true;

        for frame_id in 2..4 {
            let mut retry = frame(&[]);
            retry.frame_id = frame_id;
            retry.timestamp_qpc = Duration::from_millis(1_000 + frame_id);
            backend.now = retry.timestamp_qpc;
            let receipt =
                dispatcher.dispatch(&CombatDecision::default(), &retry, &settings, &mut backend);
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
                x: __INITIAL_DEGREES_PER_COUNT,
                y: __INITIAL_DEGREES_PER_COUNT,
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
                x: __INITIAL_DEGREES_PER_COUNT / 2.0,
                y: __INITIAL_DEGREES_PER_COUNT / 2.0,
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
