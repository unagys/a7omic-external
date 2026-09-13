use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{AppHandle, Window};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};

use crate::overlay::OverlayRenderer;
use crate::shared::frame::RenderFrame;
use crate::shared::latest_slot::LatestSlot;

use super::{
    HighResolutionTimer, RuntimeCadence, RuntimeLane, RuntimeMetrics, SharedState, emit, sample_fps,
};

const __present_final_spin: Duration = Duration::from_micros(600);

#[derive(Debug)]
struct QueuedFrame {
    generation: u64,
    frame: RenderFrame,
    clear: bool,
}

#[derive(Debug, Default)]
struct MailboxState {
    generation: u64,
    last_size: (u32, u32),
}

#[derive(Clone, Debug, Default)]
struct LatestFrameMailbox {
    state: Arc<Mutex<MailboxState>>,
    frame: Arc<LatestSlot<QueuedFrame>>,
}

#[derive(Clone, Debug, Default)]
struct PresentationAccounting {
    dropped: Arc<AtomicU64>,
}

impl PresentationAccounting {
    fn record_missed(&self, count: u64) {
        if count > 0 {
            self.dropped.fetch_add(count, Ordering::Relaxed);
        }
    }

    fn record_failed(&self) {
        self.record_missed(1);
    }

    fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl LatestFrameMailbox {
    fn publish(&self, frame: RenderFrame, clear: bool) -> u64 {
        let mut state = self.state.lock();
        state.generation = state.generation.wrapping_add(1).max(1);
        let generation = state.generation;
        if frame.width > 0 && frame.height > 0 {
            state.last_size = (frame.width, frame.height);
        }
        self.frame.publish(QueuedFrame {
            generation,
            frame,
            clear,
        });
        generation
    }

    fn clear(&self) -> u64 {
        let (width, height) = self.state.lock().last_size;
        self.publish(
            RenderFrame {
                width,
                height,
                commands: Vec::new(),
                exact_scene: None,
                world_scene: None,
            },
            true,
        )
    }

    fn take(&self) -> Option<QueuedFrame> {
        self.frame.take()
    }

    fn wait(&self) -> Option<QueuedFrame> {
        self.frame.wait(Duration::from_millis(50))
    }

    fn wake(&self) {
        self.frame.wake();
    }

    fn dropped(&self) -> u64 {
        self.frame.dropped()
    }
}

#[derive(Debug)]
pub(super) enum PresentationEvent {
    Presented(f32),
    Failed(String),
}

pub(super) struct PresentationWorker {
    mailbox: LatestFrameMailbox,
    accounting: PresentationAccounting,
    running: Arc<AtomicBool>,
    presented: Arc<AtomicBool>,
    presented_generation: Arc<AtomicU64>,
    processed_generation: Arc<AtomicU64>,
    clear_generation: Option<u64>,
    expected_size: Arc<Mutex<Option<(u32, u32)>>>,
    frame_nanos: Arc<AtomicU64>,
    events: Arc<LatestSlot<PresentationEvent>>,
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
        let accounting = PresentationAccounting::default();
        let worker_accounting = accounting.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();
        let presented = Arc::new(AtomicBool::new(false));
        let worker_presented = presented.clone();
        let presented_generation = Arc::new(AtomicU64::new(0));
        let worker_presented_generation = presented_generation.clone();
        let processed_generation = Arc::new(AtomicU64::new(0));
        let worker_processed_generation = processed_generation.clone();
        let expected_size = Arc::new(Mutex::new(None));
        let worker_expected_size = expected_size.clone();
        let frame_nanos = Arc::new(AtomicU64::new(
            RuntimeCadence::for_system().render_interval().as_nanos() as u64,
        ));
        let worker_frame_nanos = frame_nanos.clone();
        let (init_sender, init_receiver) = mpsc::sync_channel(1);
        let events = Arc::new(LatestSlot::default());
        let worker_events = events.clone();
        let thread = thread::Builder::new()
            .name("a7omic-presentation".to_string())
            .spawn(move || {
                let _ =
                    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
                let mut renderer = match pollster::block_on(OverlayRenderer::new(window)) {
                    Ok(renderer) => {
                        metrics.record_world_renderer(
                            renderer.world_ready(),
                            false,
                            renderer.world_error(),
                        );
                        let _ = init_sender.send(Ok(()));
                        renderer
                    }
                    Err(error) => {
                        let _ = init_sender.send(Err(error));
                        return;
                    }
                };
                let timer = HighResolutionTimer::new();
                let mut deadline = None;
                let mut deadline_interval = Duration::ZERO;
                let mut latest = None;
                let mut last_presented_at = None;
                let mut smoothed_fps = None;
                let trace_phases = metrics.trace_enabled();
                while worker_running.load(Ordering::Acquire) {
                    let interval =
                        Duration::from_nanos(worker_frame_nanos.load(Ordering::Relaxed).max(1));
                    if deadline_interval != interval {
                        deadline = None;
                        deadline_interval = interval;
                    }
                    if let Some(queued) = worker_mailbox.take() {
                        latest = Some(queued);
                    } else if latest.is_none() {
                        latest = worker_mailbox.wait();
                        deadline = None;
                    }
                    if let Some(queued) = latest.as_ref() {
                        let render_started = Instant::now();
                        let mut present_wait = Duration::ZERO;
                        let result = renderer.render(&queued.frame, trace_phases, || {
                            let wait_started = Instant::now();
                            let missed =
                                wait_for_present_slot(timer.as_ref(), &mut deadline, interval);
                            worker_accounting.record_missed(missed);
                            present_wait = wait_started.elapsed();
                        });
                        match result {
                            Ok(receipt) => {
                                metrics.record_lane(
                                    RuntimeLane::Render,
                                    render_started.elapsed().saturating_sub(present_wait),
                                    interval,
                                );
                                metrics.record_world_renderer(
                                    renderer.world_ready(),
                                    receipt.world_drawn,
                                    renderer.world_error(),
                                );
                                let presented_at = Instant::now();
                                if receipt.presented {
                                    worker_presented_generation
                                        .store(queued.generation, Ordering::Release);
                                    let frame_size = (queued.frame.width, queued.frame.height);
                                    let expected = *worker_expected_size.lock();
                                    if should_mark_surface_ready(
                                        expected,
                                        frame_size,
                                        receipt.presented,
                                    ) {
                                        worker_presented.store(true, Ordering::Release);
                                        metrics.record_present(queued.generation, presented_at);
                                        if let Some(fps) = sample_fps(
                                            &mut last_presented_at,
                                            &mut smoothed_fps,
                                            presented_at,
                                        ) {
                                            worker_events
                                                .publish(PresentationEvent::Presented(fps));
                                        }
                                    }
                                }
                                worker_processed_generation
                                    .store(queued.generation, Ordering::Release);
                                if let Some(phases) = receipt.phases {
                                    metrics.record_render_phases(
                                        queued.generation,
                                        interval,
                                        phases,
                                    );
                                }
                                if queued.clear && receipt.presented {
                                    worker_presented.store(false, Ordering::Release);
                                    metrics.pause_present();
                                    deadline = None;
                                    last_presented_at = None;
                                    smoothed_fps = None;
                                    latest = None;
                                }
                                if !receipt.presented {
                                    worker_accounting.record_failed();
                                    let missed = wait_for_present_slot(
                                        timer.as_ref(),
                                        &mut deadline,
                                        interval,
                                    );
                                    worker_accounting.record_missed(missed);
                                }
                            }
                            Err(error) => {
                                metrics.record_lane(
                                    RuntimeLane::Render,
                                    render_started.elapsed().saturating_sub(present_wait),
                                    interval,
                                );
                                worker_accounting.record_failed();
                                worker_running.store(false, Ordering::Release);
                                worker_presented.store(false, Ordering::Release);
                                metrics.pause_present();
                                metrics.record_world_renderer(false, false, Some(&error));
                                worker_events.publish(PresentationEvent::Failed(error));
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|error| format!("presentation worker could not start: {error}"))?;

        match init_receiver.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(())) => Ok(Self {
                mailbox,
                accounting,
                running,
                presented,
                presented_generation,
                processed_generation,
                clear_generation: None,
                expected_size,
                frame_nanos,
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

    pub(super) fn submit(&mut self, frame: RenderFrame) -> Result<(), String> {
        if !self.running.load(Ordering::Acquire) {
            return Err("presentation worker is stopped".to_string());
        }
        self.clear_generation = None;
        self.mailbox.publish(frame, false);
        Ok(())
    }

    pub(super) fn set_cadence(&self, cadence: RuntimeCadence) {
        self.frame_nanos.store(
            cadence.render_interval().as_nanos() as u64,
            Ordering::Relaxed,
        );
    }

    pub(super) fn clear(&mut self) -> Result<bool, String> {
        if !self.running.load(Ordering::Acquire) {
            return Err("presentation worker is stopped".to_string());
        }
        if self.mailbox.state.lock().last_size == (0, 0) {
            return Ok(true);
        }
        if let Some(generation) = self.clear_generation {
            if self.presented_generation.load(Ordering::Acquire) == generation {
                return Ok(true);
            }
            if self.processed_generation.load(Ordering::Acquire) == generation {
                self.clear_generation = None;
            }
        }
        let generation = *self
            .clear_generation
            .get_or_insert_with(|| self.mailbox.clear());
        Ok(self.presented_generation.load(Ordering::Acquire) == generation)
    }

    pub(super) fn poll_event(&self) -> Option<PresentationEvent> {
        self.events.take()
    }

    pub(super) fn dropped_frames(&self) -> u64 {
        self.accounting.dropped()
    }

    pub(super) fn coalesced_frames(&self) -> u64 {
        self.mailbox.dropped()
    }

    pub(super) fn is_ready(&self) -> bool {
        self.running.load(Ordering::Acquire) && self.presented.load(Ordering::Acquire)
    }

    pub(super) fn require_surface_size(&self, width: u32, height: u32) {
        *self.expected_size.lock() = Some((width, height));
        self.presented.store(false, Ordering::Release);
    }
}

fn should_mark_surface_ready(
    expected_size: Option<(u32, u32)>,
    frame_size: (u32, u32),
    did_present: bool,
) -> bool {
    did_present && expected_size.is_none_or(|expected| expected == frame_size)
}

fn wait_for_present_slot(
    timer: Option<&HighResolutionTimer>,
    deadline: &mut Option<Instant>,
    interval: Duration,
) -> u64 {
    let (wait_until, next_deadline, missed) = present_slot(*deadline, Instant::now(), interval);
    if let Some(wait_until) = wait_until {
        loop {
            let remaining = wait_until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            if remaining <= __present_final_spin {
                std::hint::spin_loop();
                continue;
            }
            let sleep = remaining - __present_final_spin;
            if let Some(timer) = timer {
                timer.wait(sleep);
            } else {
                thread::sleep(sleep);
            }
        }
    }
    *deadline = Some(next_deadline);
    missed
}

fn present_slot(
    deadline: Option<Instant>,
    now: Instant,
    interval: Duration,
) -> (Option<Instant>, Instant, u64) {
    let Some(deadline) = deadline else {
        return (None, now + interval, 0);
    };
    if deadline >= now {
        return (Some(deadline), deadline + interval, 0);
    }

    let interval_nanos = interval.as_nanos().max(1);
    let slots = now.duration_since(deadline).as_nanos() / interval_nanos + 1;
    let next_deadline = if slots > u32::MAX as u128 {
        now + interval
    } else {
        deadline + interval * slots as u32
    };
    (None, next_deadline, slots.min(u64::MAX as u128) as u64)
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
#[path = "__presentation_worker_tests.rs"]
mod tests;
