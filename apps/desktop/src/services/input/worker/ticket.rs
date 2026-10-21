use super::*;
use std::sync::atomic::AtomicBool;

#[derive(Default)]
pub(super) struct DispatchStatus {
    pub(super) epoch: AtomicU64,
    pub(super) attempted: AtomicBool,
    pub(super) cancelled: AtomicBool,
}

pub(super) enum InputReply {
    Sync(mpsc::SyncSender<DispatchResult>),
    Pending(mpsc::SyncSender<InputCompletion>),
}

pub enum InputSubmission {
    Ready(InputDispatchReceipt),
    Pending(InputTicket),
}

pub struct InputCompletion {
    pub(crate) completed_at: Instant,
    pub(crate) result: DispatchResult,
    pub(crate) attempted: bool,
    pub(crate) revoked: bool,
}

pub struct InputTicket {
    receiver: mpsc::Receiver<InputCompletion>,
    owner: std::sync::Weak<InputMailbox>,
    status: Arc<DispatchStatus>,
    finished: bool,
}

impl InputWorker {
    pub(super) fn can_submit(&self, state: &InputState) -> Result<bool, String> {

        if state.stopped || self.worker.as_ref().is_none_or(JoinHandle::is_finished) {
            return Err("input worker unavailable".into());
        }
        Ok(!state.busy
            && state.job.is_none()
            && state.result.is_none()
            && state.pending_ticket.as_ref().is_none_or(|ticket| ticket.upgrade().is_none()))

    }

    pub(super) fn submit_pending(
        &mut self,
        request: InputRequest,
        guard: Option<InputGuard>,
    ) -> Result<InputSubmission, String> {

        if !self.can_submit(&self.mailbox.state.lock())? {
            return Ok(InputSubmission::Ready(InputDispatchReceipt::Busy));
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        let status = Arc::new(DispatchStatus::default());
        if !self.submit(request, guard, Some(InputReply::Pending(sender)), Some(status.clone()))? {
            return Ok(InputSubmission::Ready(InputDispatchReceipt::Busy));
        }
        Ok(InputSubmission::Pending(InputTicket {
            receiver,
            owner: Arc::downgrade(&self.mailbox),
            status,
            finished: false,
        }))

    }
}

impl InputTicket {
    pub(crate) fn poll(&mut self) -> Option<InputCompletion> {

        if self.finished {
            return None;
        }
        let mut completed = match self.receiver.try_recv() {

            Ok(completed) => completed,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => InputCompletion {
                completed_at: Instant::now(),
                result: Err("input worker stopped before replying".into()),
                attempted: self.status.attempted.load(Ordering::Acquire),
                revoked: true,
            },

        };
        completed.revoked |= self.status.cancelled.load(Ordering::Acquire);
        if let Some(owner) = self.owner.upgrade() {

            completed.revoked |= owner.epoch.load(Ordering::Acquire) != self.status.epoch.load(Ordering::Acquire);
            let mut state = owner.state.lock();
            if state
                .pending_ticket
                .as_ref()
                .and_then(std::sync::Weak::upgrade)
                .is_some_and(|current| Arc::ptr_eq(&current, &self.status))
            {
                state.pending_ticket = None;
            }

        } else {
            completed.revoked = true;
        }
        self.finished = true;
        Some(completed)

    }

    pub(crate) fn cancel(&mut self) {

        if self.finished {
            return;
        }
        self.status.cancelled.store(true, Ordering::Release);
        if let Some(owner) = self.owner.upgrade() {

            let mut state = owner.state.lock();
            if state
                .pending_ticket
                .as_ref()
                .and_then(std::sync::Weak::upgrade)
                .is_some_and(|current| Arc::ptr_eq(&current, &self.status))
            {

                state.release = state.release_key.take().or(state.release);
                owner.ready.notify_one();

            }

        }

    }
}

impl Drop for InputTicket {
    fn drop(&mut self) {

        self.cancel();

    }
}
