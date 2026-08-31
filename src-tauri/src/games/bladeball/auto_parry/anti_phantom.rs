use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::platform::platform_input::{InputSink, WindowsInput};
use crate::process::{ProcessMemory, TargetProcess};
use crate::settings::{BladeBallAntiPhantomProtection, BladeBallAntiPhantomSettings};
use crate::shared::latest_slot::LatestSlot;

use super::anti_phantom_action::{ActionFailure, execute};
use super::anti_phantom_reader::detect;
use super::binding::BindingGate;
use super::publish_anti_phantom;
use super::reader::BallReader;
use super::reader_types::ReaderRequest;

const __SCAN_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum AntiPhantomStatus {
    #[default]
    Disabled,
    Suspended,
    Scanning,
    BindingInactive,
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
    Scan(ReaderRequest),
    Suspend,
    Stop,
}

#[derive(Clone, Debug)]
struct DetectorScan {
    sequence: u64,
    active: Option<bool>,
    marker: Option<usize>,
    error: Option<String>,
}

#[derive(Debug, Default)]
struct DetectorMailbox {
    command: LatestSlot<DetectorCommand>,
    result: LatestSlot<DetectorScan>,
}

struct DetectorWorker {
    mailbox: Arc<DetectorMailbox>,
    thread: Option<JoinHandle<()>>,
}

impl DetectorWorker {
    fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(DetectorMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let thread = thread::Builder::new()
            .name("a7omic-bladeball-anti-phantom".to_string())
            .spawn(move || run_detector(process, worker_mailbox))
            .map_err(|error| format!("Blade Ball Anti Phantom worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            thread: Some(thread),
        })
    }

    fn request(&self, request: ReaderRequest) {
        self.mailbox.command.publish(DetectorCommand::Scan(request));
    }

    fn poll(&self) -> Option<DetectorScan> {
        self.mailbox.result.take()
    }

    fn suspend(&self) {
        self.mailbox.result.take();
        self.mailbox.command.publish(DetectorCommand::Suspend);
    }
}

impl Drop for DetectorWorker {
    fn drop(&mut self) {
        self.mailbox.command.publish(DetectorCommand::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) struct AntiPhantomRuntime {
    worker: DetectorWorker,
    action_reader: TargetProcess,
    ball_reader: BallReader,
    input: WindowsInput,
    binding: BindingGate,
    last_sequence: u64,
    active: bool,
}

impl AntiPhantomRuntime {
    pub(super) fn spawn(
        scan_reader: TargetProcess,
        action_reader: TargetProcess,
    ) -> Result<Self, String> {
        let input = WindowsInput::with_auth(action_reader.auth());
        Ok(Self {
            worker: DetectorWorker::spawn(scan_reader)?,
            action_reader,
            ball_reader: BallReader::default(),
            input,
            binding: BindingGate::default(),
            last_sequence: 0,
            active: false,
        })
    }

    pub(super) fn update(
        &mut self,
        process: &dyn ProcessMemory,
        request: ReaderRequest,
        settings: &BladeBallAntiPhantomSettings,
    ) {
        self.active = true;
        let activation_active = self.binding.active_bound(&settings.binding);
        self.worker.request(request);

        if let Some(error) = self.consume_input_error() {
            publish_anti_phantom(AntiPhantomReceipt {
                sequence: self.last_sequence,
                status: AntiPhantomStatus::InputRejected,
                enabled: true,
                activation_active,
                protection_type: Some(settings.protection_type),
                error: Some(error),
                ..Default::default()
            });
            return;
        }

        let Some(scan) = self.worker.poll() else {
            return;
        };
        self.last_sequence = scan.sequence;
        let mut receipt = AntiPhantomReceipt {
            sequence: scan.sequence,
            status: AntiPhantomStatus::Scanning,
            enabled: true,
            activation_active,
            detector_active: scan.active,
            marker: scan.marker,
            protection_type: Some(settings.protection_type),
            error: scan.error,
            ..Default::default()
        };
        if receipt.detector_active.is_none() {
            receipt.status = AntiPhantomStatus::Unavailable;
            publish_anti_phantom(receipt);
            return;
        }
        if receipt.detector_active == Some(false) {
            receipt.status = AntiPhantomStatus::Inactive;
            publish_anti_phantom(receipt);
            return;
        }
        if !activation_active {
            receipt.status = AntiPhantomStatus::BindingInactive;
            publish_anti_phantom(receipt);
            return;
        }

        let outcome = execute(
            process,
            &self.action_reader,
            &mut self.ball_reader,
            &mut self.input,
            request,
            settings.protection_type,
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
            Some(ActionFailure::Readback) => AntiPhantomStatus::ReadbackRejected,
            None if outcome.input_submitted => AntiPhantomStatus::KeyPulseSubmitted,
            None => AntiPhantomStatus::TeleportApplied,
        };
        publish_anti_phantom(receipt);
    }

    pub(super) fn disable(&mut self) {
        self.stop(AntiPhantomStatus::Disabled);
    }

    pub(super) fn suspend(&mut self) {
        self.stop(AntiPhantomStatus::Suspended);
    }

    fn stop(&mut self, status: AntiPhantomStatus) {
        if !self.active && status == AntiPhantomStatus::Disabled {
            return;
        }
        self.active = false;
        self.worker.suspend();
        self.ball_reader.reset();
        self.binding = BindingGate::default();
        let error = self.consume_input_error();
        publish_anti_phantom(AntiPhantomReceipt {
            sequence: self.last_sequence,
            status: if error.is_some() {
                AntiPhantomStatus::InputRejected
            } else {
                status
            },
            error,
            ..Default::default()
        });
    }

    fn consume_input_error(&mut self) -> Option<String> {
        self.input.release_keyboard();
        self.input.take_error()
    }
}

impl Drop for AntiPhantomRuntime {
    fn drop(&mut self) {
        self.worker.suspend();
        let _ = self.consume_input_error();
    }
}

fn run_detector(process: TargetProcess, mailbox: Arc<DetectorMailbox>) {
    let mut scope = None;
    let mut checked_at = None;
    let mut sequence = 0_u64;
    loop {
        match mailbox.command.wait_blocking() {
            DetectorCommand::Scan(request) => {
                let next_scope = (request.data_model, request.workspace);
                if scope != Some(next_scope) {
                    scope = Some(next_scope);
                    checked_at = None;
                }
                let now = Instant::now();
                if checked_at.is_some_and(|checked: Instant| {
                    now.saturating_duration_since(checked) < __SCAN_INTERVAL
                }) {
                    continue;
                }
                checked_at = Some(now);
                sequence = sequence.wrapping_add(1).max(1);
                let scan = match detect(&process, request) {
                    Ok(marker) => DetectorScan {
                        sequence,
                        active: Some(marker.is_some()),
                        marker,
                        error: None,
                    },
                    Err(error) => DetectorScan {
                        sequence,
                        active: None,
                        marker: None,
                        error: Some(error),
                    },
                };
                mailbox.result.publish(scan);
            }
            DetectorCommand::Suspend => {
                scope = None;
                checked_at = None;
                mailbox.result.take();
            }
            DetectorCommand::Stop => break,
        }
    }
}
