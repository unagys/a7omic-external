use parking_lot::Mutex;
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

use crate::platform::platform_input::{InputSink, WindowsInput};
use crate::process::TargetProcess;
use crate::settings::{BladeBallManualSpamSettings, BladeBallParryType};
use crate::shared::latest_slot::LatestSlot;

use super::combat_types::{CombatReceipt, CombatStatus};
use super::input_state::{DispatchGate, InputLifecycleReceipt, InputState};
use super::reader::{ReaderRequest, blade_ball_loaded};
use super::worker::{BindingGate, dispatch_pulse, target_foreground};

enum Command {
    Scan {
        request: ReaderRequest,
        settings: BladeBallManualSpamSettings,
        input_sequence: u64,
        revision: u64,
    },
    Suspend(u64),
    Stop(u64),
}

pub(super) struct ManualWorker {
    command: Arc<LatestSlot<Command>>,
    armed: Arc<AtomicBool>,
    input_state: Arc<InputState>,
    revision: Arc<AtomicU64>,
    last_request: Mutex<Option<(ReaderRequest, BladeBallManualSpamSettings)>>,
    thread: Option<JoinHandle<()>>,
}

impl ManualWorker {
    pub(super) fn spawn(process: TargetProcess, target_cps: f32) -> Result<Self, String> {
        let command = Arc::new(LatestSlot::default());
        let armed = Arc::new(AtomicBool::new(false));
        let input_state = Arc::new(InputState::default());
        let revision = Arc::new(AtomicU64::new(0));
        let worker_command = command.clone();
        let worker_armed = armed.clone();
        let worker_state = input_state.clone();
        let worker_revision = revision.clone();
        let thread = thread::Builder::new()
            .name("a7omic-manual-spam".to_string())
            .spawn(move || {
                run(
                    process,
                    worker_command,
                    worker_armed,
                    worker_state,
                    worker_revision,
                    target_cps,
                );
            })
            .map_err(|error| format!("Manual Spam worker could not start: {error}"))?;
        // thread owns this handle; no scan is published before setup succeeds.
        if let Err(error) = unsafe {
            SetThreadPriority(
                HANDLE(thread.as_raw_handle()),
                THREAD_PRIORITY_TIME_CRITICAL,
            )
        } {
            let (sequence, _) = input_state.request(false);
            command.publish(Command::Stop(sequence));
            return Err(format!("Manual Spam worker priority failed: {error}"));
        }
        Ok(Self {
            command,
            armed,
            input_state,
            revision,
            last_request: Mutex::new(None),
            thread: Some(thread),
        })
    }

    pub(super) fn request(
        &self,
        request: ReaderRequest,
        settings: BladeBallManualSpamSettings,
        armed: bool,
    ) {
        let mut previous = self.last_request.lock();
        if previous
            .as_ref()
            .is_none_or(|(last_request, last_settings)| {
                *last_request != request || last_settings != &settings
            })
        {
            self.armed.store(false, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
            self.input_state.request(false);
            *previous = Some((request, settings.clone()));
        }
        drop(previous);
        let (input_sequence, armed) = self.input_state.request(armed && settings.binding.enabled);
        self.armed.store(armed, Ordering::Release);
        self.command.publish(Command::Scan {
            request,
            settings,
            input_sequence,
            revision: self.revision.load(Ordering::Acquire),
        });
    }

    pub(super) fn suspend(&self) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (sequence, _) = self.input_state.request(false);
        self.command.publish(Command::Suspend(sequence));
    }

    pub(super) fn input_receipt(&self) -> InputLifecycleReceipt {
        self.input_state.receipt()
    }
}

impl Drop for ManualWorker {
    fn drop(&mut self) {
        self.armed.store(false, Ordering::Release);
        self.revision.fetch_add(1, Ordering::AcqRel);
        let (sequence, _) = self.input_state.request(false);
        self.command.publish(Command::Stop(sequence));
        if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
            let _ = thread.join();
        }
    }
}

fn interval(target_cps: f32) -> Option<Duration> {
    if !target_cps.is_finite() || !(20.0..=1000.0).contains(&target_cps) {
        return None;
    }
    Some(Duration::from_micros(
        (1_000_000.0_f32 / target_cps.trunc()).trunc() as u64,
    ))
}

fn refresh_interval(
    period: &mut Option<Duration>,
    checked_at: &mut Option<Instant>,
    target_cps: f32,
    now: Instant,
) {

    if checked_at
        .is_none_or(|checked| now.saturating_duration_since(checked) >= Duration::from_millis(500))
    {
        *period = interval(target_cps);
        *checked_at = Some(now);
    }

}

fn run(
    process: TargetProcess,
    command: Arc<LatestSlot<Command>>,
    armed: Arc<AtomicBool>,
    input_state: Arc<InputState>,
    revision: Arc<AtomicU64>,
    target_cps: f32,
) {
    let mut input = WindowsInput::with_auth(process.auth());
    let mut binding = BindingGate::default();
    let mut current = None;
    let mut pending = None;
    let mut period = interval(target_cps);
    let mut period_checked_at = Some(Instant::now());
    let mut sequence = 0_u64;
    loop {
        let next = pending
            .take()
            .or_else(|| command.take())
            .or_else(|| current.is_none().then(|| command.wait_blocking()));
        let stopping = matches!(&next, Some(Command::Stop(_)));
        match next {
            Some(Command::Scan {
                request,
                settings,
                input_sequence,
                revision,
            }) => {
                current = Some((request, settings, input_sequence, revision));
            }
            Some(Command::Suspend(input_sequence)) | Some(Command::Stop(input_sequence)) => {
                input_state.complete(input_sequence, input.quiesce_owned());
                if let Some(lifecycle) = input_state.receipt_for(input_sequence) {
                    super::publish_manual(
                        process.pid,
                        CombatReceipt {
                            status: CombatStatus::Suspended,
                            sequence,
                            ..Default::default()
                        },
                        lifecycle,
                    );
                }
                if stopping {
                    break;
                }
                current = None;
                binding = BindingGate::default();
                continue;
            }
            None => {}
        }
        let Some((request, settings, input_sequence, expected)) = current.as_ref() else {
            continue;
        };
        let gate = DispatchGate {
            armed: &armed,
            revision: &revision,
            expected: *expected,
        };
        refresh_interval(
            &mut period,
            &mut period_checked_at,
            settings.target_cps,
            Instant::now(),
        );
        sequence = sequence.wrapping_add(1).max(1);
        let active = binding.active_bound(&settings.binding);
        let mut receipt = CombatReceipt {
            sequence,
            enabled: settings.binding.enabled,
            activation_active: active,
            target_cps: Some(settings.target_cps),
            period_us: period.map(|period| period.as_micros() as u64),
            ..Default::default()
        };
        let can_send = gate.active();
        receipt.status = if !settings.binding.enabled {
            CombatStatus::Disabled
        } else if !can_send {
            CombatStatus::ReadyDisarmed
        } else if !active {
            CombatStatus::BindingInactive
        } else if !target_foreground(&process) {
            CombatStatus::NotForeground
        } else if !process.is_alive()
            || !blade_ball_loaded(&process, request.data_model)
            || period.is_none()
        {
            CombatStatus::SignalUnavailable
        } else {
            CombatStatus::Ready
        };
        if receipt.status != CombatStatus::Ready {
            let released = input.quiesce_owned();
            if !can_send {
                input_state.complete(*input_sequence, released.clone());
            }
            receipt.error = released.err();
            if receipt.error.is_some() {
                receipt.status = CombatStatus::InputRejected;
            }
            if let Some(lifecycle) = input_state.receipt_for(*input_sequence) {
                super::publish_manual(process.pid, receipt, lifecycle);
            }
            pending = if can_send {
                command.wait(Duration::from_millis(1))
            } else {
                Some(command.wait_blocking())
            };
            continue;
        }
        receipt.input_kind = Some(match settings.parry_type {
            BladeBallParryType::Keyboard => "f_key_pulse",
            BladeBallParryType::Mouse => "left_mouse_pulse",
        });
        let sent = if !gate.active() {
            Ok(false)
        } else if let Some(error) = input.take_error() {
            Err(error)
        } else {
            dispatch_pulse(&mut input, &process, settings.parry_type, 0x46)
        };
        match sent {
            Ok(true) => {
                receipt.status = CombatStatus::Submitted;
                receipt.input_submitted = true;
            }
            Ok(false) => {
                receipt.status = CombatStatus::InputRejected;
                receipt.error = Some("manual pulse was not completed".to_string());
            }
            Err(error) => {
                receipt.status = CombatStatus::InputRejected;
                receipt.error = Some(error);
            }
        }
        let started = Instant::now();
        if let Some(lifecycle) = input_state.receipt_for(*input_sequence) {
            super::publish_manual(process.pid, receipt, lifecycle);
        }
        if let Some(period) = period {
            while gate.active() && started.elapsed() < period {
                std::hint::spin_loop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_truncates_cps_then_microseconds_and_rejects_zero() {
        assert_eq!(interval(150.0), Some(Duration::from_micros(6666)));
        assert_eq!(interval(150.9), interval(150.0));
        assert_eq!(interval(0.0), None);
    }

    #[test]
    fn period_refreshes_on_the_source_half_second_boundary() {

        let now = Instant::now();
        let mut period = None;
        let mut checked_at = None;

        refresh_interval(&mut period, &mut checked_at, 150.0, now);
        assert_eq!(period, Some(Duration::from_micros(6666)));

        refresh_interval(
            &mut period,
            &mut checked_at,
            300.0,
            now + Duration::from_millis(499),
        );
        assert_eq!(period, Some(Duration::from_micros(6666)));

        refresh_interval(
            &mut period,
            &mut checked_at,
            300.0,
            now + Duration::from_millis(500),
        );
        assert_eq!(period, Some(Duration::from_micros(3333)));

    }
}
