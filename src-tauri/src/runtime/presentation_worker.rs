use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use tauri::{AppHandle, Window};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use crate::overlay::OverlayRenderer;
use crate::shared::frame::RenderFrame;

use super::{RuntimeCadence, RuntimeLane, RuntimeMetrics, SharedState, emit, wait_for_next_tick};
use crate::shared::timer::HighResolutionTimer;

#[derive(Debug)]
struct QueuedFrame {
    generation: u64,
    frame: RenderFrame,
    repeat: bool,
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
        self.replace(frame, true)
    }

    fn replace(&self, frame: RenderFrame, repeat: bool) -> u64 {
        let mut state = self.inner.state.lock();
        state.generation = state.generation.wrapping_add(1).max(1);
        let generation = state.generation;
        if frame.width > 0 && frame.height > 0 {
            state.last_size = (frame.width, frame.height);
        }
        if state
            .frame
            .replace(QueuedFrame {
                generation,
                frame,
                repeat,
            })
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
        self.replace(
            RenderFrame {
                width,
                height,
                commands: Vec::new(),
                exact_scene: None,
            },
            false,
        )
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

#[derive(Default)]
struct PresentationEvents {
    presented: Option<Instant>,
    error: Option<String>,
}

pub(super) struct PresentationWorker {
    mailbox: LatestFrameMailbox,
    running: Arc<AtomicBool>,
    events: Arc<Mutex<PresentationEvents>>,
    interval_ns: Arc<AtomicU64>,
    missed: Arc<AtomicU64>,
    visible: AtomicBool,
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
        let events = Arc::new(Mutex::new(PresentationEvents::default()));
        let worker_events = events.clone();
        let interval_ns = Arc::new(AtomicU64::new(
            RuntimeCadence::for_system().render_interval().as_nanos() as u64,
        ));
        let worker_interval = interval_ns.clone();
        let missed = Arc::new(AtomicU64::new(0));
        let worker_missed = missed.clone();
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
                let timer = HighResolutionTimer::new();
                let native_pacing = renderer.native_pacing();
                eprintln!("[overlay] native_frame_pacing={native_pacing}");
                let mut current: Option<QueuedFrame> = None;
                let mut deadline = Instant::now();
                let mut previous = None;
                while worker_running.load(Ordering::Acquire) {
                    let interval = Duration::from_nanos(worker_interval.load(Ordering::Acquire));
                    if current.is_none() {
                        current = worker_mailbox.wait(&worker_running);
                        deadline = Instant::now() + interval;
                        previous = None;
                    } else if !native_pacing {
                        let now = Instant::now();
                        if now >= deadline {
                            deadline = next_present_deadline(deadline, now, interval);
                        } else {
                            wait_for_next_tick(timer.as_ref(), &mut deadline, interval);
                        }
                    }
                    if let Some(queued) = worker_mailbox.take() {
                        current = Some(queued);
                    }
                    if !worker_running.load(Ordering::Acquire) {
                        break;
                    }
                    let Some(queued) = current.as_ref() else {
                        continue;
                    };
                    let render_started = Instant::now();
                    let rendered = renderer.render(&queued.frame);
                    let presented_at = Instant::now();
                    metrics.record_overlay_stages(renderer.timings(), interval);
                    metrics.record_lane(
                        RuntimeLane::PresentRender,
                        presented_at - render_started,
                        interval,
                    );
                    match rendered {
                        Ok(true) => {
                            if let Some(previous) = previous {
                                worker_missed.fetch_add(
                                    missed_frames(previous, presented_at, interval),
                                    Ordering::Relaxed,
                                );
                            }
                            previous = Some(presented_at);
                            metrics.record_present(queued.generation, presented_at, interval);
                            worker_events.lock().presented = Some(presented_at);
                        }
                        Ok(false) => {
                            worker_missed.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(error) => {
                            worker_events.lock().error = Some(error);
                        }
                    }
                    if !queued.repeat {
                        current = None;
                        metrics.pause_present();
                    }
                }
            })
            .map_err(|error| format!("presentation worker could not start: {error}"))?;

        match init_receiver.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(())) => Ok(Self {
                mailbox,
                running,
                events,
                interval_ns,
                missed,
                visible: AtomicBool::new(false),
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
        let mut events = self.events.lock();
        events
            .error
            .take()
            .map(PresentationEvent::Failed)
            .or_else(|| events.presented.take().map(PresentationEvent::Presented))
    }

    pub(super) fn dropped_frames(&self) -> u64 {
        self.missed.load(Ordering::Relaxed)
    }

    pub(super) fn coalesced_frames(&self) -> u64 {
        self.mailbox.dropped()
    }

    pub(super) fn set_cadence(&self, cadence: RuntimeCadence) {
        self.interval_ns.store(
            cadence.render_interval().as_nanos() as u64,
            Ordering::Release,
        );
    }

    pub(super) fn set_visible(&self, visible: bool) {
        if self.visible.swap(visible, Ordering::AcqRel) && !visible {
            self.mailbox.clear();
        }
    }
}

fn missed_frames(previous: Instant, current: Instant, interval: Duration) -> u64 {
    (current.saturating_duration_since(previous).as_nanos() / interval.as_nanos().max(1))
        .saturating_sub(1)
        .min(u64::MAX as u128) as u64
}

fn next_present_deadline(deadline: Instant, now: Instant, interval: Duration) -> Instant {
    let late = now.saturating_duration_since(deadline).as_nanos();
    let phase = Duration::from_nanos((late % interval.as_nanos().max(1)) as u64);
    now + interval - phase
}

pub(super) fn set_presentation_visible(renderer: &Option<PresentationWorker>, visible: bool) {
    if let Some(renderer) = renderer {
        renderer.set_visible(visible);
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
#[path = "__presentation_tests.rs"]
mod tests;
