use std::sync::OnceLock;

use parking_lot::Condvar;

use super::*;

struct FrameState {
    generation: String,
    sequence: u64,
    presented_at: Option<Instant>,
    delta: Duration,
}

impl Default for FrameState {
    fn default() -> Self {

        Self {
            generation: String::new(),
            sequence: 0,
            presented_at: None,
            delta: Duration::ZERO,
        }

    }
}

struct FrameClock {
    state: Mutex<FrameState>,
    changed: Condvar,
}

#[derive(Clone, Copy)]
pub(super) struct FrameTick {
    pub(super) sequence: u64,
    pub(super) delta: Duration,
}

impl Default for FrameClock {
    fn default() -> Self {

        Self {
            state: Mutex::new(FrameState::default()),
            changed: Condvar::new(),
        }

    }
}

pub(crate) fn tick_scheduler_frame(generation: &str, presented_at: Instant) {

    if active_schedulers.load(Ordering::Acquire) == 0 {
        return;
    }
    let clock = frame_clock();
    let Some(mut state) = clock.state.try_lock() else {
        return;
    };
    let generation_changed = state.generation != generation;
    state.delta = if !generation_changed {
        state
            .presented_at
            .map(|previous| presented_at.saturating_duration_since(previous))
            .filter(|delta| !delta.is_zero())
            .unwrap_or_else(crate::runtime::display_frame_interval)
    } else {
        crate::runtime::display_frame_interval()
    };
    if generation_changed {

        state.generation.clear();
        state.generation.push_str(generation);

    }
    state.sequence = state.sequence.wrapping_add(1).max(1);
    state.presented_at = Some(presented_at);
    clock.changed.notify_all();

}

fn frame_clock() -> &'static FrameClock {

    static __clock: OnceLock<FrameClock> = OnceLock::new();
    __clock.get_or_init(FrameClock::default)

}

pub(super) fn observed_frame(generation: &str) -> u64 {

    let state = frame_clock().state.lock();
    if state.generation == generation {
        state.sequence
    } else {
        0
    }

}

pub(super) fn wait_for_frame(generation: &str, after: u64, timeout: Duration) -> Option<FrameTick> {

    let clock = frame_clock();
    let deadline = Instant::now() + timeout;
    let mut state = clock.state.lock();
    loop {

        if state.generation == generation && state.sequence > after {
            return Some(FrameTick { sequence: state.sequence, delta: state.delta });
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        clock.changed.wait_for(&mut state, remaining);

    }

}
