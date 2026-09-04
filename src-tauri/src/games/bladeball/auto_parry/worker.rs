use parking_lot::Mutex;
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, WindowsInput, physical_key,
};
use crate::process::TargetProcess;
use crate::settings::{
    BladeBallAutoParrySettings, BladeBallParryType, BladeBallSettings, BoundFeatureSettings,
    FeatureMode,
};
use crate::shared::latest_slot::LatestSlot;

use super::ability::{AbilitySignalWorker, AerodynamicDecision, AerodynamicRuntime};
use super::ball_stats::{BallStatsTracker, BallStatsUnavailableCode};
use super::capture::CapturePublisher;
use super::combat::CombatRuntime;
use super::core::{AutoParryCore, BallObservation, CoreDecision, CoreDecisionStatus};
use super::curve::CurveRuntime;
use super::decision::scan_and_dispatch;
use super::input_state::{DispatchGate, InputLifecycleReceipt, InputState};
use super::reader::{BallGeneration, BallReader, BallSnapshot, ReaderRequest};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus, publish_decision};

#[path = "worker/__run.rs"]
mod __run;
use __run::run_worker;

#[derive(Debug)]
enum WorkerCommand {
    Scan {
        reader: ReaderRequest,
        settings: BladeBallSettings,
        input_sequence: u64,
        revision: u64,
        capture: Option<CapturePublisher>,
    },
    Suspend {
        capture: Option<CapturePublisher>,
        input_sequence: u64,
    },
    Stop {
        input_sequence: u64,
    },
}

#[derive(Debug, Default)]
struct WorkerMailbox {
    command: LatestSlot<WorkerCommand>,
}

pub(super) struct AutoParryWorker {
    mailbox: Arc<WorkerMailbox>,
    armed: Arc<AtomicBool>,
    input_state: Arc<InputState>,
    revision: Arc<AtomicU64>,
    last_request: Mutex<Option<(ReaderRequest, BladeBallSettings)>>,
    thread: Option<JoinHandle<()>>,
}

impl AutoParryWorker {
    pub(super) fn spawn(
        process: TargetProcess,
        ability_process: TargetProcess,
    ) -> Result<Self, String> {
        let mailbox = Arc::new(WorkerMailbox::default());
        let worker_mailbox = mailbox.clone();
        let armed = Arc::new(AtomicBool::new(false));
        let worker_armed = armed.clone();
        let input_state = Arc::new(InputState::default());
        let worker_input_state = input_state.clone();
        let revision = Arc::new(AtomicU64::new(0));
        let worker_revision = revision.clone();
        let ability = AbilitySignalWorker::spawn(ability_process)?;
        let thread = thread::Builder::new()
            .name("a7omic-auto-parry".to_string())
            .spawn(move || {
                run_worker(
                    process,
                    ability,
                    worker_mailbox,
                    worker_armed,
                    worker_input_state,
                    worker_revision,
                );
            })
            .map_err(|error| format!("Auto Parry worker could not start: {error}"))?;
        // thread owns this handle; no scan is published before setup succeeds.
        if let Err(error) = unsafe {
            SetThreadPriority(HANDLE(thread.as_raw_handle()), THREAD_PRIORITY_HIGHEST)
        } {
            let (input_sequence, _) = input_state.request(false);
            mailbox
                .command
                .publish(WorkerCommand::Stop { input_sequence });
            return Err(format!("Auto Parry worker priority failed: {error}"));
        }
        Ok(Self {
            mailbox,
            armed,
            input_state,
            revision,
            last_request: Mutex::new(None),
            thread: Some(thread),
        })
    }

    pub(super) fn request(
        &self,
        reader: ReaderRequest,
        settings: BladeBallSettings,
        armed: bool,
        capture: Option<CapturePublisher>,
    ) {
        let mut previous = self.last_request.lock();
        if previous
            .as_ref()
            .is_none_or(|(last_reader, last_settings)| {
                *last_reader != reader || last_settings != &settings
            })
        {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            self.input_state.request(false);
            *previous = Some((reader, settings.clone()));
        }
        drop(previous);
        let revision = self.revision.load(Ordering::Acquire);
        let (input_sequence, armed) = self.input_state.request(armed);
        self.armed.store(armed, Ordering::Release);
        self.mailbox.command.publish(WorkerCommand::Scan {
            reader,
            settings,
            input_sequence,
            revision,
            capture,
        });
    }

    pub(super) fn suspend(&self, capture: Option<CapturePublisher>) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (input_sequence, _) = self.input_state.request(false);
        self.mailbox.command.publish(WorkerCommand::Suspend {
            capture,
            input_sequence,
        });
    }

    pub(super) fn input_receipt(&self) -> InputLifecycleReceipt {
        self.input_state.receipt()
    }
}

impl Drop for AutoParryWorker {
    fn drop(&mut self) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (input_sequence, _) = self.input_state.request(false);
        self.mailbox
            .command
            .publish(WorkerCommand::Stop { input_sequence });
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

pub(super) fn decision_precedes(candidate: &CoreDecision, current: &CoreDecision) -> bool {
    let candidate_ready = candidate.status == CoreDecisionStatus::Ready;
    let current_ready = current.status == CoreDecisionStatus::Ready;
    if candidate_ready != current_ready {
        return candidate_ready;
    }
    candidate.distance.unwrap_or(f32::INFINITY) < current.distance.unwrap_or(f32::INFINITY)
}

pub(super) fn record_decision(
    receipt: &mut AutoParryDecisionReceipt,
    snapshot: &BallSnapshot,
    generation: &BallGeneration,
    decision: CoreDecision,
    aerodynamic: AerodynamicDecision,
) {
    record_candidate(receipt, snapshot, generation);
    record_aerodynamic(receipt, aerodynamic);
    receipt.speed = decision.speed;
    receipt.distance = decision.distance;
    receipt.approach_dot = decision.approach_dot;
    receipt.curve_multiplier = decision.curve_multiplier;
    receipt.trigger_distance = decision.trigger_distance;
    receipt.curve_rejected = decision.curve_rejected;
    receipt.stationary_ball_bypass = decision.stationary_ball_bypass;
    receipt.status = match decision.status {
        CoreDecisionStatus::InvalidObservation => AutoParryDecisionStatus::InvalidObservation,
        CoreDecisionStatus::Latched => AutoParryDecisionStatus::Latched,
        CoreDecisionStatus::Outbound => AutoParryDecisionStatus::Outbound,
        CoreDecisionStatus::CurveHold => AutoParryDecisionStatus::CurveHold,
        CoreDecisionStatus::Tracking => AutoParryDecisionStatus::Tracking,
        CoreDecisionStatus::Ready => AutoParryDecisionStatus::ReadyDisarmed,
    };
}

pub(super) fn record_candidate(
    receipt: &mut AutoParryDecisionReceipt,
    snapshot: &BallSnapshot,
    generation: &BallGeneration,
) {
    receipt.ball = Some(snapshot.ball);
    receipt.ball_source = Some(snapshot.source);
    receipt.ball_container = Some(snapshot.container);
    receipt.real_ball = Some(snapshot.real_ball);
    receipt.raw_target = Some(snapshot.target.clone());
    receipt.local_target = snapshot.target == generation.local_player;
}

pub(super) fn record_aerodynamic(
    receipt: &mut AutoParryDecisionReceipt,
    decision: AerodynamicDecision,
) {
    receipt.aerodynamic_active = decision.active;
    receipt.aerodynamic_protected = decision.protected;
}

pub(super) fn observation<'a>(
    snapshot: &'a BallSnapshot,
    generation: &'a BallGeneration,
) -> BallObservation<'a> {
    BallObservation {
        ball: snapshot.ball,
        real_ball: snapshot.real_ball,
        target: &snapshot.target,
        local_player: &generation.local_player,
        ball_position: snapshot.ball_position,
        ball_velocity: snapshot.ball_velocity,
        player_position: generation.player_position,
        ping_ms: generation.ping_ms,
    }
}

pub(super) fn target_foreground(process: &TargetProcess) -> bool {
    std::ptr::eq(unsafe { GetForegroundWindow() }.0, process.hwnd.0)
}

pub(super) fn dispatch(
    input: &mut WindowsInput,
    process: &TargetProcess,
    settings: &BladeBallAutoParrySettings,
) -> Result<bool, String> {
    dispatch_pulse(input, process, settings.parry_type, settings.parry_key)
}

pub(super) fn dispatch_pulse(
    input: &mut WindowsInput,
    process: &TargetProcess,
    parry_type: BladeBallParryType,
    virtual_key: u16,
) -> Result<bool, String> {
    let request = match parry_type {
        BladeBallParryType::Keyboard => {
            let key = physical_key(virtual_key)
                .map_err(|_| "keyboard scan code could not be mapped".to_string())?;
            InputRequest::KeyPulse {
                key,
                target_hwnd: process.hwnd.0 as usize,
            }
        }
        BladeBallParryType::Mouse => InputRequest::MousePulse {
            target_hwnd: process.hwnd.0 as usize,
        },
    };
    match input.send_input(request) {
        Ok(InputDispatchReceipt::KeyPulse(receipt)) => Ok(receipt.complete),
        Ok(InputDispatchReceipt::MousePulse(receipt)) => Ok(receipt.complete),
        Ok(_) => Err("unexpected input dispatch receipt".to_string()),
        Err(error) => Err(error),
    }
}

pub(super) fn dispatch_key(
    input: &mut WindowsInput,
    process: &TargetProcess,
    virtual_key: u16,
) -> Result<bool, String> {
    let key = physical_key(virtual_key)
        .map_err(|_| "keyboard scan code could not be mapped".to_string())?;
    match input.send_input(InputRequest::KeyPulse {
        key,
        target_hwnd: process.hwnd.0 as usize,
    }) {
        Ok(InputDispatchReceipt::KeyPulse(receipt)) => Ok(receipt.complete),
        Ok(_) => Err("unexpected cooldown input dispatch receipt".to_string()),
        Err(error) => Err(error),
    }
}

#[derive(Debug, Default)]
pub(super) struct BindingSet {
    pub(super) auto_parry: BindingGate,
    pub(super) singularity: BindingGate,
    pub(super) cooldown: BindingGate,
    pub(super) randomized_curve: BindingGate,
    pub(super) auto_curve: BindingGate,
}

impl BindingSet {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Default)]
pub(super) struct BindingGate {
    initialized: bool,
    keybind: u16,
    mode: Option<FeatureMode>,
    previous_down: bool,
    toggle_active: bool,
}

impl BindingGate {
    pub(super) fn active_bound(&mut self, settings: &BoundFeatureSettings) -> bool {
        self.active(settings.enabled, settings.keybind, settings.mode)
    }

    pub(super) fn active(&mut self, enabled: bool, keybind: u16, mode: FeatureMode) -> bool {
        if !enabled {
            *self = Self::default();
            return false;
        }
        if keybind == 0 {
            *self = Self::default();
            return true;
        }

        let down = key_down(keybind);
        if !self.initialized || self.keybind != keybind || self.mode != Some(mode) {
            self.initialized = true;
            self.keybind = keybind;
            self.mode = Some(mode);
            self.previous_down = down;
            self.toggle_active = true;
            return match mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => true,
            };
        }
        let pressed = down && !self.previous_down;
        self.previous_down = down;
        match mode {
            FeatureMode::Hold => down,
            FeatureMode::Toggle => {
                if pressed {
                    self.toggle_active = !self.toggle_active;
                }
                self.toggle_active
            }
        }
    }
}

fn key_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}
