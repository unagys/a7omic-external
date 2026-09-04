use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::platform::platform_input::WindowsInput;
use crate::process::TargetProcess;
use crate::settings::{BladeBallAntiPhantomProtection, BladeBallAntiPhantomSettings};
use crate::shared::latest_slot::LatestSlot;

use super::anti_phantom_action::{ActionFailure, execute};
use super::anti_phantom_reader::detect;
use super::input_state::{DispatchGate, InputLifecycleReceipt, InputState};
use super::publish_anti_phantom;
use super::reader::{BallReader, ReaderRequest, blade_ball_loaded};
use super::worker::{BindingGate, target_foreground};

const __SCAN_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum AntiPhantomStatus {
    #[default]
    Disabled,
    Suspended,
    Scanning,
    BindingInactive,
    NotForeground,
    Inactive,
    Unavailable,
    NoValidBall,
    InputRejected,
    WriteRejected,
    ReadbackRejected,
    TeleportApplied,
    KeyPulseSubmitted,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct AntiPhantomReceipt {
    pub(super) input_lifecycle: InputLifecycleReceipt,
    pub(super) sequence: u64,
    pub(super) status: AntiPhantomStatus,
    pub(super) enabled: bool,
    pub(super) activation_active: bool,
    pub(super) detector_active: Option<bool>,
    pub(super) marker: Option<usize>,
    pub(super) ball: Option<usize>,
    pub(super) real_ball: Option<bool>,
    pub(super) local_target: bool,
    pub(super) protection_type: Option<BladeBallAntiPhantomProtection>,
    pub(super) teleport_written: bool,
    pub(super) teleport_read_back: bool,
    pub(super) input_submitted: bool,
    pub(super) error: Option<String>,
}

#[derive(Clone, Debug)]
enum DetectorCommand {
    Scan {
        request: ReaderRequest,
        settings: BladeBallAntiPhantomSettings,
        input_sequence: u64,
        revision: u64,
    },
    Suspend(u64, AntiPhantomStatus),
    Stop(u64),
}

#[derive(Debug, Default)]
struct DetectorMailbox {
    command: LatestSlot<DetectorCommand>,
}

pub(super) struct AntiPhantomRuntime {
    mailbox: Arc<DetectorMailbox>,
    armed: Arc<AtomicBool>,
    revision: Arc<AtomicU64>,
    input_state: Arc<InputState>,
    settings: Option<BladeBallAntiPhantomSettings>,
    scope: Option<(usize, usize)>,
    thread: Option<JoinHandle<()>>,
}

impl AntiPhantomRuntime {
    pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(DetectorMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let armed = Arc::new(AtomicBool::new(false));
        let worker_armed = armed.clone();
        let revision = Arc::new(AtomicU64::new(0));
        let worker_revision = revision.clone();
        let input_state = Arc::new(InputState::default());
        let worker_state = input_state.clone();
        let thread = thread::Builder::new()
            .name("a7omic-bladeball-anti-phantom".to_string())
            .spawn(move || {
                run_detector(
                    process,
                    worker_mailbox,
                    worker_armed,
                    worker_revision,
                    worker_state,
                )
            })
            .map_err(|error| format!("Blade Ball Anti Phantom worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            armed,
            revision,
            input_state,
            settings: None,
            scope: None,
            thread: Some(thread),
        })
    }

    pub(super) fn update(
        &mut self,
        request: ReaderRequest,
        settings: &BladeBallAntiPhantomSettings,
    ) {
        let scope = (request.data_model, request.workspace);
        if self.settings.as_ref() != Some(settings) || self.scope != Some(scope) {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            self.input_state.request(false);
            self.settings = Some(settings.clone());
            self.scope = Some(scope);
        }
        let (input_sequence, armed) = self.input_state.request(settings.binding.enabled);
        self.armed.store(armed, Ordering::Release);
        self.mailbox.command.publish(DetectorCommand::Scan {
            request,
            settings: settings.clone(),
            input_sequence,
            revision: self.revision.load(Ordering::Acquire),
        });
    }

    pub(super) fn disable(&mut self) {
        self.stop(AntiPhantomStatus::Disabled);
    }

    pub(super) fn suspend(&mut self) {
        self.stop(AntiPhantomStatus::Suspended);
    }

    pub(super) fn input_receipt(&self) -> InputLifecycleReceipt {
        self.input_state.receipt()
    }

    fn stop(&mut self, status: AntiPhantomStatus) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (sequence, _) = self.input_state.request(false);
        self.mailbox
            .command
            .publish(DetectorCommand::Suspend(sequence, status));
    }
}

impl Drop for AntiPhantomRuntime {
    fn drop(&mut self) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (sequence, _) = self.input_state.request(false);
        self.mailbox
            .command
            .publish(DetectorCommand::Stop(sequence));
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

fn run_detector(
    process: TargetProcess,
    mailbox: Arc<DetectorMailbox>,
    armed: Arc<AtomicBool>,
    revision: Arc<AtomicU64>,
    input_state: Arc<InputState>,
) {
    let mut input = WindowsInput::with_auth(process.auth());
    let mut ball_reader = BallReader::default();
    let mut binding = BindingGate::default();
    let mut scope = None;
    let mut checked_at = None;
    let mut sequence = 0_u64;
    loop {
        let command = mailbox.command.wait_blocking();
        let stopping = matches!(&command, DetectorCommand::Stop(_));
        match command {
            DetectorCommand::Scan {
                request,
                settings,
                input_sequence,
                revision: expected,
            } => {
                let gate = DispatchGate {
                    armed: &armed,
                    revision: &revision,
                    expected,
                };
                let activation_active = binding.active_bound(&settings.binding);
                let mut receipt = AntiPhantomReceipt {
                    sequence: sequence.wrapping_add(1).max(1),
                    enabled: settings.binding.enabled,
                    activation_active,
                    protection_type: Some(settings.protection_type),
                    ..Default::default()
                };
                sequence = receipt.sequence;
                receipt.error = input.quiesce_owned().err();
                if !gate.active() {
                    input_state.complete(input_sequence, receipt.error.clone().map_or(Ok(()), Err));
                    receipt.status = AntiPhantomStatus::Suspended;
                } else if !activation_active {
                    receipt.status = AntiPhantomStatus::BindingInactive;
                } else if !target_foreground(&process) {
                    receipt.status = AntiPhantomStatus::NotForeground;
                } else if !process.is_alive() || !blade_ball_loaded(&process, request.data_model) {
                    receipt.status = AntiPhantomStatus::Unavailable;
                } else {
                    receipt.status = AntiPhantomStatus::Scanning;
                }
                if receipt.error.is_some() {
                    receipt.status = AntiPhantomStatus::InputRejected;
                }
                if receipt.status != AntiPhantomStatus::Scanning {
                    let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                        continue;
                    };
                    receipt.input_lifecycle = lifecycle;
                    publish_anti_phantom(receipt);
                    continue;
                }
                let next_scope = (request.data_model, request.workspace);
                if scope != Some(next_scope) {
                    scope = Some(next_scope);
                    checked_at = None;
                    ball_reader.reset();
                }
                let now = Instant::now();
                if checked_at.is_some_and(|checked: Instant| {
                    now.saturating_duration_since(checked) < __SCAN_INTERVAL
                }) {
                    continue;
                }
                checked_at = Some(now);
                match detect(&process, request) {
                    Ok(marker) => {
                        receipt.detector_active = Some(marker.is_some());
                        receipt.marker = marker;
                        if marker.is_none() {
                            receipt.status = AntiPhantomStatus::Inactive;
                        } else {
                            let outcome = execute(
                                &process,
                                &mut ball_reader,
                                &mut input,
                                request,
                                settings.protection_type,
                                || {
                                    gate.active()
                                        && target_foreground(&process)
                                        && binding.active_bound(&settings.binding)
                                },
                            );
                            receipt.ball = outcome.ball;
                            receipt.real_ball = outcome.real_ball;
                            receipt.local_target = outcome.local_target;
                            receipt.teleport_written = outcome.teleport_written;
                            receipt.teleport_read_back = outcome.teleport_read_back;
                            receipt.input_submitted = outcome.input_submitted;
                            receipt.error = outcome.error;
                            receipt.status = match outcome.failure {
                                Some(ActionFailure::Unavailable) => AntiPhantomStatus::Unavailable,
                                Some(ActionFailure::NoValidBall) => AntiPhantomStatus::NoValidBall,
                                Some(ActionFailure::Input) => AntiPhantomStatus::InputRejected,
                                Some(ActionFailure::Write) => AntiPhantomStatus::WriteRejected,
                                Some(ActionFailure::Readback) => {
                                    AntiPhantomStatus::ReadbackRejected
                                }
                                None if outcome.input_submitted => {
                                    AntiPhantomStatus::KeyPulseSubmitted
                                }
                                None => AntiPhantomStatus::TeleportApplied,
                            };
                        }
                    }
                    Err(error) => {
                        receipt.status = AntiPhantomStatus::Unavailable;
                        receipt.error = Some(error);
                    }
                }
                let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                    continue;
                };
                receipt.input_lifecycle = lifecycle;
                publish_anti_phantom(receipt);
            }
            DetectorCommand::Suspend(input_sequence, _) | DetectorCommand::Stop(input_sequence) => {
                let status = match command {
                    DetectorCommand::Suspend(_, status) => status,
                    _ => AntiPhantomStatus::Suspended,
                };
                scope = None;
                checked_at = None;
                ball_reader.reset();
                binding = BindingGate::default();
                input_state.complete(input_sequence, input.quiesce_owned());
                let Some(lifecycle) = input_state.receipt_for(input_sequence) else {
                    if stopping {
                        break;
                    }
                    continue;
                };
                sequence = sequence.wrapping_add(1).max(1);
                publish_anti_phantom(AntiPhantomReceipt {
                    sequence,
                    status: if lifecycle.error.is_some() {
                        AntiPhantomStatus::InputRejected
                    } else {
                        status
                    },
                    error: lifecycle.error.clone(),
                    input_lifecycle: lifecycle,
                    ..Default::default()
                });
                if stopping {
                    break;
                }
            }
        }
    }
}
