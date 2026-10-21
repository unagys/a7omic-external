use super::*;
use std::time::Duration;
use crate::services::input::{InputMode, InputPress, SpamReceipt};

struct SlowInput {
    entered: mpsc::SyncSender<InputRequest>,
    gate: mpsc::Receiver<()>,
    release: mpsc::SyncSender<()>,
}

impl InputSink for SlowInput {
    fn send_input(&mut self, request: InputRequest) -> DispatchResult {

        self.entered.send(request).unwrap();
        self.gate.recv_timeout(Duration::from_secs(2)).unwrap();
        let InputRequest::Spam { pulses, .. } = request else {
            return Ok(InputDispatchReceipt::MouseMoved);
        };
        Ok(InputDispatchReceipt::Spam(SpamReceipt {
            sequence: 1,
            requested_pulses: pulses,
            completed_pulses: pulses,
            requested_events: pulses * 2,
            sent_events: pulses * 2,
            dispatch_ms: 5.0,
            emergency_release: false,
        }))

    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {

        let _ = self.release.send(());

    }
}

fn request(pulses: u32) -> InputRequest {

    InputRequest::Spam {
        mode: InputMode::External2,
        parry_type: ParryType::Keyboard,
        key: 0x46,
        pulses,
        alternate_devices: false,
        press: InputPress::NoHold,
    }

}

fn slow_input() -> (InputWorker, mpsc::Receiver<InputRequest>, mpsc::SyncSender<()>, mpsc::Receiver<()>) {

    let (entered, calls) = mpsc::sync_channel(4);
    let (open, gate) = mpsc::sync_channel(4);
    let (release, releases) = mpsc::sync_channel(4);
    (InputWorker::spawn(SlowInput { entered, gate, release }), calls, open, releases)

}

fn await_idle(worker: &InputWorker) {

    let deadline = Instant::now() + Duration::from_secs(1);
    let mut state = worker.mailbox.state.lock();
    while state.busy || state.job.is_some() || state.release.is_some() {
        assert!(!worker.mailbox.ready.wait_until(&mut state, deadline).timed_out(), "input worker did not complete");
    }

}

#[test]
fn spam_worker_does_not_block_control_or_queue_another_batch() {

    let (mut worker, calls, open, _) = slow_input();
    assert!(worker.submit_spam(request(2), None).unwrap().is_none());
    assert_eq!(calls.recv_timeout(Duration::from_secs(1)).unwrap(), request(2));
    assert!(worker.poll_spam().is_none());
    assert!(matches!(worker.submit_spam(request(4), None), Ok(Some(InputDispatchReceipt::Busy))));
    assert!(matches!(worker.send_input(InputRequest::MoveMouse { x: 1, y: 2 }), Ok(InputDispatchReceipt::Busy)));
    assert!(calls.try_recv().is_err());
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 2));
    assert!(worker.poll_spam().is_none());

}

#[test]
fn spam_worker_release_returns_while_send_is_blocked_and_discards_old_receipt() {

    let (mut worker, calls, open, releases) = slow_input();
    worker.submit_spam(request(2), None).unwrap();
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    worker.release(ParryType::Keyboard, 0x46);
    assert!(releases.try_recv().is_err());
    open.send(()).unwrap();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    assert!(worker.poll_spam().is_none());
    assert!(calls.try_recv().is_err());

}

#[test]
fn spam_worker_checks_guard_on_the_dispatch_thread() {

    let (mut worker, calls, _, releases) = slow_input();
    let caller = thread::current().id();
    let (checked, checks) = mpsc::sync_channel(1);
    let guard = Arc::new(move || {

        checked.send(thread::current().id()).unwrap();
        false

    });
    worker.submit_spam(request(2), Some(guard)).unwrap();
    assert_ne!(checks.recv_timeout(Duration::from_secs(1)).unwrap(), caller);
    await_idle(&worker);
    assert!(calls.try_recv().is_err());
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Cancelled)))));
    releases.recv_timeout(Duration::from_secs(1)).unwrap();

}

#[test]
fn focus_lost_during_spam_releases_input_before_publishing_cancellation() {

    use std::sync::atomic::AtomicBool;

    let (mut worker, calls, open, releases) = slow_input();
    let focused = Arc::new(AtomicBool::new(true));
    let current = focused.clone();
    worker.submit_spam(request(4), Some(Arc::new(move || current.load(Ordering::Acquire)))).unwrap();
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    focused.store(false, Ordering::Release);
    open.send(()).unwrap();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Cancelled)))));
    assert!(calls.try_recv().is_err());

}

#[test]
fn cancelling_spam_releases_completed_input_without_another_control_tick() {

    let (mut worker, calls, open, releases) = slow_input();
    worker.submit_spam(request(2), None).unwrap();
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    worker.cancel_spam();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    assert!(worker.poll_spam().is_none());
    assert!(calls.try_recv().is_err());
    worker.cancel_spam();
    await_idle(&worker);
    assert!(releases.try_recv().is_err());

}

#[test]
fn a_revoked_job_stays_cancelled_when_focus_returns_before_completion() {

    use std::sync::atomic::AtomicBool;

    struct ReturningFocus {
        focused: Arc<AtomicBool>,
        released: Arc<AtomicBool>,
    }

    impl InputSink for ReturningFocus {
        fn send_input(&mut self, _request: InputRequest) -> DispatchResult {

            panic!("the worker must forward the dispatch guard")

        }

        fn send_guarded(&mut self, _request: InputRequest, guard: Option<InputGuard>) -> DispatchResult {

            self.focused.store(false, Ordering::Release);
            assert!(!guard.unwrap()());
            self.focused.store(true, Ordering::Release);
            Ok(InputDispatchReceipt::MouseButton(true))

        }

        fn release(&mut self, _parry_type: ParryType, _key: u16) {

            self.released.store(true, Ordering::Release);

        }
    }

    let focused = Arc::new(AtomicBool::new(true));
    let released = Arc::new(AtomicBool::new(false));
    let mut worker = InputWorker::spawn(ReturningFocus { focused: focused.clone(), released: released.clone() });
    let current = focused.clone();
    let result = worker.send_guarded(
        InputRequest::MouseButton { pressed: true },
        Some(Arc::new(move || current.load(Ordering::Acquire))),
    );
    assert!(matches!(result.unwrap(), InputDispatchReceipt::Cancelled));
    assert!(focused.load(Ordering::Acquire));
    assert!(released.load(Ordering::Acquire));

}

#[test]
fn spam_worker_keeps_one_uncollected_completion() {

    let (mut worker, calls, open, _) = slow_input();
    worker.submit_spam(request(2), None).unwrap();
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.submit_spam(request(1), None), Ok(Some(InputDispatchReceipt::Busy))));
    worker.poll_spam().unwrap().1.unwrap();
    worker.submit_spam(request(1), None).unwrap();
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 1));

}

#[test]
fn normal_input_checks_its_guard_after_moving_to_the_worker() {

    let (mut worker, calls, _, _) = slow_input();
    assert!(matches!(worker.send_guarded(InputRequest::MoveMouse { x: 1, y: 2 }, Some(Arc::new(|| false))), Ok(InputDispatchReceipt::Cancelled)));
    assert!(calls.try_recv().is_err());

}

#[test]
fn stopped_game_frame_receives_no_more_spam_batches() {

    let (mut worker, calls, open, releases) = slow_input();
    let frame = Arc::new(Mutex::new(Some((0x1000, 10))));
    let reader = frame.clone();
    worker.set_spam_frame(Arc::new(move || *reader.lock()));
    worker.submit_spam(request(4), None).unwrap();
    assert_eq!(calls.recv_timeout(Duration::from_secs(1)).unwrap(), request(4));
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 4));

    for _ in 0..50 {

        worker.submit_spam(request(4), None).unwrap();
        await_idle(&worker);
        assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 0 && receipt.sent_events == 0));
        assert!(calls.try_recv().is_err());

    }
    worker.cancel_spam();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);

    *frame.lock() = Some((0x1000, 11));
    worker.submit_spam(request(2), None).unwrap();
    assert_eq!(calls.recv_timeout(Duration::from_secs(1)).unwrap(), request(2));
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 2));

}

#[test]
fn replaced_render_engine_and_wrapped_counter_allow_the_next_batch() {

    let (mut worker, calls, open, _) = slow_input();
    let frame = Arc::new(Mutex::new(Some((0x1000, u32::MAX))));
    let reader = frame.clone();
    worker.set_spam_frame(Arc::new(move || *reader.lock()));

    for current in [(0x1000, u32::MAX), (0x1000, 0), (0x2000, 0)] {

        *frame.lock() = Some(current);
        worker.submit_spam(request(1), None).unwrap();
        assert_eq!(calls.recv_timeout(Duration::from_secs(1)).unwrap(), request(1));
        open.send(()).unwrap();
        await_idle(&worker);
        assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 1));

    }

}

#[test]
fn missing_render_frame_blocks_spam_but_not_single_input_or_release() {

    let (mut worker, calls, open, releases) = slow_input();
    worker.set_spam_frame(Arc::new(|| None));
    worker.submit_spam(request(4), None).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 0));
    assert!(calls.try_recv().is_err());

    open.send(()).unwrap();
    assert!(matches!(worker.send_input(InputRequest::MoveMouse { x: 1, y: 2 }), Ok(InputDispatchReceipt::MouseMoved)));
    assert_eq!(calls.recv_timeout(Duration::from_secs(1)).unwrap(), InputRequest::MoveMouse { x: 1, y: 2 });
    worker.release(ParryType::Keyboard, 0x46);
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);

}

#[test]
fn frame_reads_run_on_the_input_worker_and_skip_revoked_jobs() {

    let (mut worker, calls, open, releases) = slow_input();
    let caller = thread::current().id();
    let (checked, checks) = mpsc::sync_channel(2);
    worker.set_spam_frame(Arc::new(move || {

        checked.send(thread::current().id()).unwrap();
        Some((0x1000, 1))

    }));
    worker.submit_spam(request(2), Some(Arc::new(|| false))).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Cancelled)))));
    assert!(checks.try_recv().is_err());
    assert!(calls.try_recv().is_err());
    releases.recv_timeout(Duration::from_secs(1)).unwrap();

    worker.submit_spam(request(2), None).unwrap();
    assert_ne!(checks.recv_timeout(Duration::from_secs(1)).unwrap(), caller);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.poll_spam(), Some((_, Ok(InputDispatchReceipt::Spam(receipt)))) if receipt.completed_pulses == 2));

}

struct GatedParry {
    entered: mpsc::SyncSender<InputRequest>,
    gate: mpsc::Receiver<()>,
    release: mpsc::SyncSender<()>,
    sequence: u64,
}

impl InputSink for GatedParry {
    fn send_input(&mut self, request: InputRequest) -> DispatchResult {

        self.entered.send(request).unwrap();
        self.gate.recv_timeout(Duration::from_secs(2)).unwrap();
        self.sequence += 1;
        Ok(InputDispatchReceipt::Parry(crate::services::input::InputReceipt {
            sequence: self.sequence,
            requested: 2,
            sent: 2,
            started_at_ms: 1,
            completed_at_ms: 1,
            completed_at: Some(Instant::now()),
            dispatch_ms: 0.0,
            permit_us: 0,
            ownership_us: 0,
            send_us: 0,
            partial: false,
        }))

    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {

        let _ = self.release.send(());

    }
}

fn gated_parry() -> (InputWorker, mpsc::Receiver<InputRequest>, mpsc::SyncSender<()>, mpsc::Receiver<()>) {

    let (entered, calls) = mpsc::sync_channel(4);
    let (open, gate) = mpsc::sync_channel(4);
    let (release, releases) = mpsc::sync_channel(4);
    (InputWorker::spawn(GatedParry { entered, gate, release, sequence: 0 }), calls, open, releases)

}

fn pending_parry(worker: &mut InputWorker, guard: Option<InputGuard>) -> InputTicket {

    let request = InputRequest::Parry {
        mode: InputMode::External2,
        press: InputPress::NoHold,
        parry_type: ParryType::Keyboard,
        key: 0x46,
    };
    let InputSubmission::Pending(ticket) = worker.submit_guarded(request, guard).unwrap() else {
        panic!("fixture input was not admitted");
    };
    ticket

}

#[test]
fn guarded_ticket_returns_while_send_is_blocked_and_completes_once() {

    let (mut worker, calls, open, _) = gated_parry();
    let mut ticket = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(ticket.poll().is_none());
    assert!(worker.poll_spam().is_none());
    assert!(matches!(worker.submit_guarded(request(2), None), Ok(InputSubmission::Ready(InputDispatchReceipt::Busy))));
    assert!(matches!(worker.submit_spam(request(2), None), Ok(Some(InputDispatchReceipt::Busy))));
    assert!(matches!(worker.send_input(InputRequest::MoveMouse { x: 1, y: 2 }), Ok(InputDispatchReceipt::Busy)));
    assert!(calls.try_recv().is_err());
    open.send(()).unwrap();
    await_idle(&worker);
    let completed = ticket.poll().unwrap();
    assert!(completed.attempted);
    assert!(!completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Parry(receipt))
        if receipt.sequence == 1 && receipt.sent == 2 && receipt.completed_at.unwrap() <= completed.completed_at));
    assert!(ticket.poll().is_none());
    assert!(worker.poll_spam().is_none());

}

#[test]
fn unread_ticket_receipt_blocks_new_admission_until_consumed() {

    let (mut worker, calls, open, _) = gated_parry();
    let mut first = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(worker.submit_guarded(request(2), None), Ok(InputSubmission::Ready(InputDispatchReceipt::Busy))));
    assert!(calls.try_recv().is_err());
    assert!(first.poll().is_some());
    let mut second = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(matches!(second.poll().unwrap().result, Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sequence == 2));

}

#[test]
fn cancelling_a_ticket_before_dispatch_reports_no_send_attempt() {

    use std::sync::atomic::AtomicBool;

    let (mut worker, calls, _, _) = gated_parry();
    let (checked, checks) = mpsc::sync_channel(1);
    let (open, gate) = mpsc::sync_channel(1);
    let gate = Mutex::new(gate);
    let first = AtomicBool::new(true);
    let guard = Arc::new(move || {

        if first.swap(false, Ordering::AcqRel) {

            checked.send(()).unwrap();
            gate.lock().recv_timeout(Duration::from_secs(2)).unwrap();

        }
        true

    });
    let mut ticket = pending_parry(&mut worker, Some(guard));
    checks.recv_timeout(Duration::from_secs(1)).unwrap();
    ticket.cancel();
    open.send(()).unwrap();
    await_idle(&worker);
    let completed = ticket.poll().unwrap();
    assert!(!completed.attempted);
    assert!(completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Cancelled)));
    assert!(calls.try_recv().is_err());

}

#[test]
fn cancellation_during_a_guarded_send_retains_its_actual_receipt() {

    let (mut worker, calls, open, releases) = gated_parry();
    let mut ticket = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    ticket.cancel();
    assert!(ticket.poll().is_none());
    open.send(()).unwrap();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    let completed = ticket.poll().unwrap();
    assert!(completed.attempted);
    assert!(completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sent == 2));
    assert!(ticket.poll().is_none());
    assert!(calls.try_recv().is_err());

}

#[test]
fn epoch_revocation_after_completion_keeps_the_sent_receipt() {

    let (mut worker, calls, open, releases) = gated_parry();
    let mut ticket = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    worker.cancel_spam();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    let completed = ticket.poll().unwrap();
    assert!(completed.attempted);
    assert!(completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sent == 2));

}

#[test]
fn dropping_a_pending_ticket_releases_input_and_frees_its_lease() {

    let (mut worker, calls, open, releases) = gated_parry();
    let ticket = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    drop(ticket);
    open.send(()).unwrap();
    releases.recv_timeout(Duration::from_secs(1)).unwrap();
    await_idle(&worker);
    let mut next = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    let completed = next.poll().unwrap();
    assert!(!completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sequence == 2));

}

#[test]
fn dropping_a_finished_ticket_never_revokes_a_new_job() {

    let (mut worker, calls, open, releases) = gated_parry();
    let mut first = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    open.send(()).unwrap();
    await_idle(&worker);
    assert!(first.poll().is_some());
    let mut second = pending_parry(&mut worker, None);
    calls.recv_timeout(Duration::from_secs(1)).unwrap();
    first.cancel();
    drop(first);
    assert!(releases.try_recv().is_err());
    open.send(()).unwrap();
    await_idle(&worker);
    let completed = second.poll().unwrap();
    assert!(!completed.revoked);
    assert!(matches!(completed.result, Ok(InputDispatchReceipt::Parry(receipt)) if receipt.sequence == 2));

}

#[test]
fn a_failed_worker_produces_one_terminal_ticket_completion() {

    struct FailedInput;

    impl InputSink for FailedInput {
        fn send_input(&mut self, _request: InputRequest) -> DispatchResult {

            panic!("fixture input stopped");

        }
    }

    let mut worker = InputWorker::spawn(FailedInput);
    let mut ticket = pending_parry(&mut worker, None);
    assert!(worker.worker.take().unwrap().join().is_err());
    let completed = ticket.poll().unwrap();
    assert!(completed.attempted);
    assert!(completed.revoked);
    assert!(completed.result.is_err());
    assert!(ticket.poll().is_none());

}
