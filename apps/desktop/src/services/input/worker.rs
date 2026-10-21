use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use parking_lot::{Condvar, Mutex};

use crate::services::input::{InputDiagnostics, InputDispatchReceipt, InputRequest, InputSink, SpamReceipt};
use crate::settings::ParryType;

type DispatchResult = Result<InputDispatchReceipt, String>;
type InputGuard = Arc<dyn Fn() -> bool + Send + Sync>;
type FrameReader = Arc<dyn Fn() -> Option<(usize, u32)> + Send + Sync>;

mod ticket;
pub use ticket::{InputCompletion, InputSubmission, InputTicket};
use ticket::{DispatchStatus, InputReply};

struct InputJob {
    request: InputRequest,
    epoch: u64,
    guard: Option<InputGuard>,
    release_key: Option<(ParryType, u16)>,
    reply: Option<InputReply>,
    status: Option<Arc<DispatchStatus>>,
}

#[derive(Default)]
struct InputState {
    job: Option<InputJob>,
    busy: bool,
    release: Option<(ParryType, u16)>,
    release_key: Option<(ParryType, u16)>,
    result: Option<(Instant, DispatchResult)>,
    pending_ticket: Option<std::sync::Weak<DispatchStatus>>,
    diagnostics: InputDiagnostics,
    frame_reader: Option<FrameReader>,
    dropped_events: u64,
    error: Option<String>,
    stopped: bool,
}

#[derive(Default)]
struct InputMailbox {
    state: Mutex<InputState>,
    ready: Condvar,
    epoch: AtomicU64,
}

pub(crate) struct InputWorker {
    mailbox: Arc<InputMailbox>,
    worker: Option<JoinHandle<()>>,
}

impl InputWorker {
    pub(crate) fn spawn(input: impl InputSink + Send + 'static) -> Self {

        let mailbox = Arc::new(InputMailbox::default());
        let owner = mailbox.clone();
        let worker = thread::Builder::new().name("bladeball-input".into()).spawn(move || run_input(input, owner));
        let worker = match worker {

            Ok(worker) => Some(worker),
            Err(error) => {

                let mut state = mailbox.state.lock();
                state.stopped = true;
                state.error = Some(format!("input worker unavailable: {error}"));
                None

            }

        };
        Self { mailbox, worker }

    }

    fn submit(
        &self,
        request: InputRequest,
        guard: Option<InputGuard>,
        reply: Option<InputReply>,
        status: Option<Arc<DispatchStatus>>,
    ) -> Result<bool, String> {

        let mut state = self.mailbox.state.lock();
        if !self.can_submit(&state)? {
            return Ok(false);
        }
        let epoch = self.mailbox.epoch.load(Ordering::Acquire);
        if let Some(status) = &status {
            status.epoch.store(epoch, Ordering::Release);
        }
        state.pending_ticket = status.as_ref().map(Arc::downgrade);
        let owner = Arc::downgrade(&self.mailbox);
        let revoked = std::sync::atomic::AtomicBool::new(false);
        let pending = status.clone();
        let guard: InputGuard = Arc::new(move || {

            if revoked.load(Ordering::Acquire) {
                return false;
            }
            let valid = owner.upgrade().is_some_and(|owner| owner.epoch.load(Ordering::Acquire) == epoch)
                && pending.as_ref().is_none_or(|status| !status.cancelled.load(Ordering::Acquire))
                && guard.as_ref().is_none_or(|guard| guard())
                && pending.as_ref().is_none_or(|status| !status.cancelled.load(Ordering::Acquire));
            if !valid {
                revoked.store(true, Ordering::Release);
            }
            valid

        });
        state.release_key = match request {

            InputRequest::Parry { parry_type, key, .. }
            | InputRequest::CurvedParry { parry_type, key, .. }
            | InputRequest::Spam { parry_type, key, .. } => Some((parry_type, key)),
            InputRequest::MouseButton { .. } | InputRequest::TimedClick { .. } => Some((ParryType::Mouse, 0)),
            InputRequest::MoveMouse { .. } => state.release_key,

        };
        state.job = Some(InputJob {
            request,
            epoch,
            guard: Some(guard),
            release_key: state.release_key,
            reply,
            status,
        });
        self.mailbox.ready.notify_one();
        Ok(true)

    }
}

impl InputSink for InputWorker {
    fn set_spam_frame(&mut self, reader: FrameReader) {

        self.mailbox.state.lock().frame_reader = Some(reader);

    }

    fn send_input(&mut self, request: InputRequest) -> DispatchResult {

        self.send_guarded(request, None)

    }

    fn send_guarded(&mut self, request: InputRequest, guard: Option<InputGuard>) -> DispatchResult {

        let (sender, receiver) = mpsc::sync_channel(1);
        if !self.submit(request, guard, Some(InputReply::Sync(sender)), None)? {
            return Ok(InputDispatchReceipt::Busy);
        }
        receiver.recv().map_err(|_| "input worker stopped before replying".to_string())?

    }

    fn submit_guarded(&mut self, request: InputRequest, guard: Option<InputGuard>) -> Result<InputSubmission, String> {

        self.submit_pending(request, guard)

    }

    fn submit_spam(
        &mut self,
        request: InputRequest,
        guard: Option<InputGuard>,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        if self.submit(request, guard, None, None)? {
            Ok(None)
        } else {
            Ok(Some(InputDispatchReceipt::Busy))
        }

    }

    fn poll_spam(&mut self) -> Option<(Instant, DispatchResult)> {

        let result = self.mailbox.state.lock().result.take();
        result.or_else(|| self.worker.as_ref().is_none_or(JoinHandle::is_finished).then(|| (Instant::now(), Err("input worker stopped before replying".into()))))

    }

    fn spam_ready(&self) -> bool {

        self.mailbox.state.lock().result.is_some() || self.worker.as_ref().is_none_or(JoinHandle::is_finished)

    }

    fn cancel_spam(&mut self) {

        self.mailbox.epoch.fetch_add(1, Ordering::AcqRel);
        let mut state = self.mailbox.state.lock();
        if state.job.as_ref().is_some_and(|job| job.reply.is_none()) {
            state.job = None;
        }
        state.result = None;
        state.release = state.release_key.take().or(state.release);
        if state.release.is_some() {
            self.mailbox.ready.notify_one();
        }

    }

    fn release(&mut self, parry_type: ParryType, key: u16) {

        self.cancel_spam();
        self.mailbox.state.lock().release = Some((parry_type, key));
        self.mailbox.ready.notify_one();

    }

    fn diagnostics(&mut self) -> InputDiagnostics {

        let mut state = self.mailbox.state.lock();
        let events = std::mem::take(&mut state.diagnostics.events);
        let mut result = state.diagnostics.clone();
        result.events = events;
        result

    }

    fn take_error(&mut self) -> Option<String> {

        self.mailbox.state.lock().error.take()

    }
}

impl Drop for InputWorker {
    fn drop(&mut self) {

        self.cancel_spam();
        self.mailbox.state.lock().stopped = true;
        self.mailbox.ready.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }

    }
}

fn run_input(mut input: impl InputSink, mailbox: Arc<InputMailbox>) {

    let mut last_spam_frame = None;
    loop {

        let (job, release, frame_reader) = {

            let mut state = mailbox.state.lock();
            while state.job.is_none() && state.release.is_none() && !state.stopped {
                mailbox.ready.wait(&mut state);
            }
            if state.stopped {
                break;
            }
            state.busy = true;
            (state.job.take(), state.release.take(), state.frame_reader.clone())

        };
        // the mailbox lock never covers authorization, hooks, or SendInput.
        if let Some((parry_type, key)) = release {
            input.release(parry_type, key);
        }
        let result = job.as_ref().map(|job| {

            let valid =
                || mailbox.epoch.load(Ordering::Acquire) == job.epoch && job.guard.as_ref().is_none_or(|guard| guard());
            let result = if valid() {

                let spam = matches!(job.request, InputRequest::Spam { pulses: 1.., .. });
                let frame = spam.then(|| frame_reader.as_ref().map(|reader| reader())).flatten();
                if frame.is_some_and(|frame| frame.is_none() || frame == last_spam_frame) {

                    // never feed another batch into a frame that has stopped consuming input.
                    let InputRequest::Spam { pulses, .. } = job.request else {
                        unreachable!()
                    };
                    Ok(InputDispatchReceipt::Spam(SpamReceipt {
                        sequence: 0,
                        requested_pulses: pulses,
                        completed_pulses: 0,
                        requested_events: 0,
                        sent_events: 0,
                        dispatch_ms: 0.0,
                        emergency_release: false,
                    }))

                } else {

                    if let Some(frame) = frame {
                        last_spam_frame = frame;
                    }
                    if let Some(status) = &job.status {
                        status.attempted.store(true, Ordering::Release);
                    }
                    input.send_guarded(job.request, job.guard.clone())

                }

            } else {
                Ok(InputDispatchReceipt::Cancelled)
            };
            if !valid() {

                // cancellation also revokes controls acquired by an in-flight send.
                if let Some((parry_type, key)) = job.release_key {
                    input.release(parry_type, key);
                }
                // a revoked send can still have inserted input; keep its receipt.
                return (
                    if job.status.is_some() {
                        result
                    } else {
                        Ok(InputDispatchReceipt::Cancelled)
                    },
                    true,
                );

            }
            (result, false)

        });
        let completed = Instant::now();
        let mut diagnostics = input.diagnostics();
        let error = input.take_error();
        let mut state = mailbox.state.lock();
        state.busy = false;
        let mut events = std::mem::take(&mut state.diagnostics.events);
        events.append(&mut diagnostics.events);
        if events.len() > 256 {

            let dropped = events.len() - 256;
            events.drain(..dropped);
            state.dropped_events = state.dropped_events.saturating_add(dropped as u64);

        }
        diagnostics.events = events;
        diagnostics.dropped = diagnostics.dropped.saturating_add(state.dropped_events);
        state.diagnostics = diagnostics;
        if error.is_some() {
            state.error = error;
        }
        if let Some(job) = job {

            let (result, revoked) = result.expect("a job produces one result");
            match job.reply {

                Some(InputReply::Sync(reply)) => {
                    let _ = reply.send(result);
                }
                Some(InputReply::Pending(reply)) => {

                    let status = job.status.expect("a pending reply owns its status");
                    let _ = reply.send(InputCompletion {
                        completed_at: completed,
                        result,
                        attempted: status.attempted.load(Ordering::Acquire),
                        revoked: revoked
                            || status.cancelled.load(Ordering::Acquire)
                            || mailbox.epoch.load(Ordering::Acquire) != job.epoch,
                    });

                }
                None if mailbox.epoch.load(Ordering::Acquire) == job.epoch => state.result = Some((completed, result)),
                None => {},

            }

        }
        mailbox.ready.notify_all();

    }

}

#[cfg(test)]
#[path = "../../../tests/unit/services/input/worker/tests.rs"]
mod tests;
