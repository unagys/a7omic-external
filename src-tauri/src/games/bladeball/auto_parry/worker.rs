use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::platform::platform_input::{
    InputDispatchReceipt, InputRequest, InputSink, WindowsInput, physical_key,
};
use crate::process::TargetProcess;
use crate::settings::{
    BladeBallAutoParrySettings, BladeBallBallStatsSettings, BladeBallParryType,
    BoundFeatureSettings, FeatureMode,
};
use crate::shared::latest_slot::LatestSlot;

use super::ability::{AbilitySignalWorker, AerodynamicDecision, AerodynamicRuntime};
use super::ball_stats::{BallStatsTracker, BallStatsUnavailableCode};
use super::capture::CapturePublisher;
use super::core::{AutoParryCore, BallObservation, CoreDecision, CoreDecisionStatus};
use super::curve::CurveRuntime;
use super::decision::scan_and_dispatch;
use super::reader::{BallGeneration, BallReader, BallSnapshot, ReaderRequest};
use super::{AutoParryDecisionReceipt, AutoParryDecisionStatus, publish_decision};

const __INPUT_HOLD_MS: u16 = 16;

#[derive(Debug)]
enum WorkerCommand {
    Scan {
        reader: ReaderRequest,
        settings: BladeBallAutoParrySettings,
        ball_stats: BladeBallBallStatsSettings,
        capture: Option<CapturePublisher>,
    },
    Suspend {
        capture: Option<CapturePublisher>,
    },
    Stop,
}

#[derive(Debug, Default)]
struct WorkerMailbox {
    command: LatestSlot<WorkerCommand>,
}

pub(super) struct AutoParryWorker {
    mailbox: Arc<WorkerMailbox>,
    armed: Arc<AtomicBool>,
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
        let ability = AbilitySignalWorker::spawn(ability_process)?;
        let thread = thread::Builder::new()
            .name("a7omic-auto-parry".to_string())
            .spawn(move || {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                run_worker(process, ability, worker_mailbox, worker_armed);
            })
            .map_err(|error| format!("Auto Parry worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            armed,
            thread: Some(thread),
        })
    }

    pub(super) fn request(
        &self,
        reader: ReaderRequest,
        settings: BladeBallAutoParrySettings,
        ball_stats: BladeBallBallStatsSettings,
        armed: bool,
        capture: Option<CapturePublisher>,
    ) {
        self.armed.store(armed, Ordering::Release);
        self.mailbox.command.publish(WorkerCommand::Scan {
            reader,
            settings,
            ball_stats,
            capture,
        });
    }

    pub(super) fn suspend(&self, capture: Option<CapturePublisher>) {
        self.armed.store(false, Ordering::Release);
        self.mailbox
            .command
            .publish(WorkerCommand::Suspend { capture });
    }
}

impl Drop for AutoParryWorker {
    fn drop(&mut self) {
        self.armed.store(false, Ordering::Release);
        self.mailbox.command.publish(WorkerCommand::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_worker(
    process: TargetProcess,
    ability: AbilitySignalWorker,
    mailbox: Arc<WorkerMailbox>,
    armed: Arc<AtomicBool>,
) {
    let mut reader = BallReader::default();
    let mut ball_stats = BallStatsTracker::default();
    let mut core = AutoParryCore::default();
    let mut curve = CurveRuntime::default();
    let mut aerodynamic = AerodynamicRuntime::default();
    let mut input = WindowsInput::with_auth(process.auth());
    let mut bindings = BindingSet::default();
    let mut sequence = 0_u64;
    loop {
        match mailbox.command.wait_blocking() {
            WorkerCommand::Suspend { capture } => {
                ability.suspend();
                aerodynamic.reset();
                reader.reset();
                core.reset();
                curve.reset();
                bindings.reset();
                input.release_keyboard();
                input.release_mouse();
                sequence = sequence.wrapping_add(1).max(1);
                let error = input.take_error();
                let receipt = AutoParryDecisionReceipt {
                    sequence,
                    status: if error.is_some() {
                        AutoParryDecisionStatus::InputRejected
                    } else {
                        AutoParryDecisionStatus::Suspended
                    },
                    error,
                    ball_stats: ball_stats
                        .unavailable(sequence, BallStatsUnavailableCode::Suspended),
                    ..Default::default()
                };
                if let Some(capture) = capture.as_ref() {
                    capture.publish(None, &receipt);
                }
                publish_decision(receipt);
            }
            WorkerCommand::Scan {
                reader: request,
                settings,
                ball_stats: ball_stats_settings,
                capture,
            } => {
                sequence = sequence.wrapping_add(1).max(1);
                reader.begin_scan();
                let mut receipt = scan_and_dispatch(
                    &process,
                    &ability,
                    &mut aerodynamic,
                    &mut reader,
                    &mut core,
                    &mut curve,
                    &mut input,
                    &mut bindings,
                    request,
                    &settings,
                    &armed,
                    sequence,
                );
                receipt.ball_stats = if capture.is_some() {
                    ball_stats.unavailable(sequence, BallStatsUnavailableCode::ObserverActive)
                } else {
                    ball_stats.observe(
                        request,
                        reader.completed_generation(),
                        &receipt,
                        &ball_stats_settings,
                    )
                };
                if let Some(capture) = capture.as_ref() {
                    capture.publish(reader.completed_generation(), &receipt);
                }
                publish_decision(receipt);
            }
            WorkerCommand::Stop => {
                curve.reset();
                break;
            }
        }
    }
    input.release_keyboard();
    input.release_mouse();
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
    let request = match settings.parry_type {
        BladeBallParryType::Keyboard => {
            let key = physical_key(settings.parry_key)?;
            InputRequest::TimedKey {
                key,
                release_ms: __INPUT_HOLD_MS,
                target_hwnd: process.hwnd.0 as usize,
            }
        }
        BladeBallParryType::Mouse => InputRequest::TimedClick {
            release_ms: __INPUT_HOLD_MS,
        },
    };
    match input.send_input(request) {
        Ok(InputDispatchReceipt::TimedKey(receipt)) => Ok(receipt.down_sent),
        Ok(InputDispatchReceipt::TimedClick(receipt)) => Ok(receipt.down_sent),
        Ok(_) => Err("unexpected input dispatch receipt".to_string()),
        Err(error) => Err(error),
    }
}

pub(super) fn dispatch_key(
    input: &mut WindowsInput,
    process: &TargetProcess,
    virtual_key: u16,
) -> Result<bool, String> {
    let key = physical_key(virtual_key)?;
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
    last_toggle: Option<Instant>,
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
            self.last_toggle = None;
            return match mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => true,
            };
        }
        let pressed = down && !self.previous_down;
        self.previous_down = down;
        match mode {
            FeatureMode::Hold => down,
            FeatureMode::Toggle => self.update_toggle(pressed, Instant::now()),
        }
    }

    pub(super) fn update_toggle(&mut self, pressed: bool, now: Instant) -> bool {
        if pressed
            && self.last_toggle.is_none_or(|last| {
                now.saturating_duration_since(last) >= Duration::from_millis(150)
            })
        {
            self.toggle_active = !self.toggle_active;
            self.last_toggle = Some(now);
        }
        self.toggle_active
    }
}

fn key_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}
