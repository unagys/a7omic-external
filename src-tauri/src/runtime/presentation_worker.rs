use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use tauri::{AppHandle, Window};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use crate::overlay::OverlayRenderer;
use crate::shared::frame::RenderFrame;

use super::{RuntimeMetrics, SharedState, emit};

#[derive(Debug)]
struct QueuedFrame {
    generation: u64,
    frame: RenderFrame,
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
struct LatestFrameMailbox {
    inner: Arc<MailboxInner>,
}

impl LatestFrameMailbox {
    fn publish(&self, frame: RenderFrame) -> u64 {
        let mut state = self.inner.state.lock();
        state.generation = state.generation.wrapping_add(1).max(1);
        let generation = state.generation;
        if frame.width > 0 && frame.height > 0 {
            state.last_size = (frame.width, frame.height);
        }
        if state
            .frame
            .replace(QueuedFrame { generation, frame })
            .is_some()
        {
            self.inner.dropped.fetch_add(1, Ordering::Relaxed);
        }
        drop(state);
        self.inner.ready.notify_one();
        generation
    }

    fn clear(&self) -> u64 {
        let (width, height) = self.inner.state.lock().last_size;
        self.publish(RenderFrame {
            width,
            height,
            commands: Vec::new(),
            exact_scene: None,
        })
    }

    fn take(&self) -> Option<QueuedFrame> {
        self.inner.state.lock().frame.take()
    }

    fn wait(&self, running: &AtomicBool) -> Option<QueuedFrame> {
        let mut state = self.inner.state.lock();
        if state.frame.is_none() && running.load(Ordering::Acquire) {
            self.inner
                .ready
                .wait_for(&mut state, Duration::from_millis(50));
        }
        state.frame.take()
    }

    fn wake(&self) {
        self.inner.ready.notify_one();
    }

    fn dropped(&self) -> u64 {
        self.inner.dropped.load(Ordering::Relaxed)
    }
}

#[derive(Debug)]
pub(super) enum PresentationEvent {
    Presented(Instant),
    Failed(String),
}

pub(super) struct PresentationWorker {
    mailbox: LatestFrameMailbox,
    running: Arc<AtomicBool>,
    events: Receiver<PresentationEvent>,
    thread: Option<JoinHandle<()>>,
}

pub(super) fn start_presentation_worker(
    app: &AppHandle,
    state: &SharedState,
    overlay: Arc<Window>,
    metrics: RuntimeMetrics,
) -> Option<PresentationWorker> {
    match PresentationWorker::spawn(overlay, metrics) {
        Ok(renderer) => Some(renderer),
        Err(error) => {
            state.update(|current| {
                current.error = Some(format!("overlay initialization failed: {error}"));
            });
            emit(app, state);
            None
        }
    }
}

impl PresentationWorker {
    pub(super) fn spawn(
        window: Arc<tauri::Window>,
        metrics: RuntimeMetrics,
    ) -> Result<Self, String> {
        let mailbox = LatestFrameMailbox::default();
        let worker_mailbox = mailbox.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let (init_sender, init_receiver) = mpsc::sync_channel(1);
        let (event_sender, events) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("fatomic-presentation".to_string())
            .spawn(move || {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let mut renderer = match pollster::block_on(OverlayRenderer::new(window)) {
                    Ok(renderer) => {
                        let _ = init_sender.send(Ok(()));
                        renderer
                    }
                    Err(error) => {
                        let _ = init_sender.send(Err(error));
                        return;
                    }
                };
                loop {
                    if let Some(queued) = worker_mailbox.wait(&worker_running) {
                        match renderer.render(&queued.frame) {
                            Ok(()) => {
                                let presented_at = Instant::now();
                                metrics.record_present(queued.generation, presented_at);
                                let _ =
                                    event_sender.send(PresentationEvent::Presented(presented_at));
                            }
                            Err(error) => {
                                let _ = event_sender.send(PresentationEvent::Failed(error));
                            }
                        }
                    }
                    if !worker_running.load(Ordering::Acquire) && worker_mailbox.take().is_none() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("presentation worker could not start: {error}"))?;

        match init_receiver.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(())) => Ok(Self {
                mailbox,
                running,
                events,
                thread: Some(thread),
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(error) => {
                running.store(false, Ordering::Release);
                mailbox.wake();
                let _ = thread.join();
                Err(format!(
                    "presentation worker initialization timed out: {error}"
                ))
            }
        }
    }

    pub(super) fn submit(&self, frame: RenderFrame) -> Result<(), String> {
        if !self.running.load(Ordering::Acquire) {
            return Err("presentation worker is stopped".to_string());
        }
        self.mailbox.publish(frame);
        Ok(())
    }

    pub(super) fn clear(&self) -> Result<(), String> {
        if !self.running.load(Ordering::Acquire) {
            return Err("presentation worker is stopped".to_string());
        }
        self.mailbox.clear();
        Ok(())
    }

    pub(super) fn poll_event(&self) -> Option<PresentationEvent> {
        self.events.try_recv().ok()
    }

    pub(super) fn dropped_frames(&self) -> u64 {
        self.mailbox.dropped()
    }
}

impl Drop for PresentationWorker {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_frame_mailbox_drops_queued_stale_frames() {
        let mailbox = LatestFrameMailbox::default();
        mailbox.publish(RenderFrame {
            width: 800,
            height: 600,
            commands: Vec::new(),
            exact_scene: None,
        });
        mailbox.publish(RenderFrame {
            width: 1_600,
            height: 900,
            commands: Vec::new(),
            exact_scene: None,
        });

        let frame = mailbox.take().unwrap();

        assert_eq!(frame.generation, 2);
        assert_eq!(frame.frame.width, 1_600);
        assert_eq!(mailbox.dropped(), 1);
        assert!(mailbox.take().is_none());
    }

    #[test]
    fn clear_frame_keeps_the_last_surface_size() {
        let mailbox = LatestFrameMailbox::default();
        mailbox.publish(RenderFrame {
            width: 2_560,
            height: 1_440,
            commands: Vec::new(),
            exact_scene: None,
        });
        mailbox.take();

        mailbox.clear();
        let clear = mailbox.take().unwrap();

        assert_eq!((clear.frame.width, clear.frame.height), (2_560, 1_440));
        assert!(clear.frame.commands.is_empty());
    }
}
