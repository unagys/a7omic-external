use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use parking_lot::{Condvar, Mutex};

use crate::shared::frame::RenderFrame;

#[derive(Debug)]
pub(super) struct QueuedFrame {
    pub(super) generation: u64,
    pub(super) frame: Arc<RenderFrame>,
    pub(super) repeat: bool,
}

#[derive(Debug, Default)]
struct MailboxState {
    generation: u64,
    last_size: (u32, u32),
    frame: Option<QueuedFrame>,
}

#[derive(Debug, Default)]
struct MailboxInner {
    state: Mutex<MailboxState>,
    ready: Condvar,
    dropped: AtomicU64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct LatestFrameMailbox {
    inner: Arc<MailboxInner>,
}

impl LatestFrameMailbox {
    pub(super) fn publish(&self, frame: RenderFrame) -> u64 {

        self.replace(frame, true)

    }

    fn replace(&self, frame: RenderFrame, repeat: bool) -> u64 {

        let mut state = self.inner.state.lock();
        state.generation = state.generation.wrapping_add(1).max(1);
        let generation = state.generation;

        if frame.width > 0 && frame.height > 0 {
            state.last_size = (frame.width, frame.height);
        }

        let previous = state.frame.replace(QueuedFrame { generation, frame: Arc::new(frame), repeat });
        if previous.is_some() {
            self.inner.dropped.fetch_add(1, Ordering::Relaxed);
        }

        drop(state);
        self.inner.ready.notify_one();
        drop(previous);

        generation

    }

    pub(super) fn clear(&self) -> u64 {

        let (width, height) = self.inner.state.lock().last_size;
        self.replace(RenderFrame { width, height, commands: Vec::new(), exact_scene: None }, false)

    }

    pub(super) fn take(&self) -> Option<QueuedFrame> {

        self.inner.state.lock().frame.take()

    }

    pub(super) fn wait(&self, running: &AtomicBool) -> Option<QueuedFrame> {

        let mut state = self.inner.state.lock();
        if state.frame.is_none() && running.load(Ordering::Acquire) {
            self.inner.ready.wait_for(&mut state, Duration::from_millis(50));
        }

        state.frame.take()

    }

    pub(super) fn wake(&self) {

        self.inner.ready.notify_one();

    }

    pub(super) fn dropped(&self) -> u64 {

        self.inner.dropped.load(Ordering::Relaxed)

    }
}
