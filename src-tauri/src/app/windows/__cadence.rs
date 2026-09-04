use std::thread;
use std::time::{Duration, Instant};

use crate::shared::timer::HighResolutionTimer;

const __REFRESH_INTERVAL: Duration = Duration::from_secs(1);

pub(super) struct V2Cadence {
    deadline: Instant,
    interval: Duration,
    refreshed_at: Instant,
    timer: Option<HighResolutionTimer>,
}

impl V2Cadence {
    pub(super) fn new() -> Self {

        let now = Instant::now();
        Self {
            deadline: now,
            interval: crate::runtime::display_frame_interval(),
            refreshed_at: now,
            timer: HighResolutionTimer::new(),
        }

    }

    pub(super) fn wait(&mut self) {

        let now = Instant::now();
        if now.duration_since(self.refreshed_at) >= __REFRESH_INTERVAL {
            self.refreshed_at = now;
            let interval = crate::runtime::display_frame_interval();
            if interval != self.interval {
                self.interval = interval;
                self.deadline = now;
            }
        }
        self.deadline += self.interval;
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            self.deadline = Instant::now();
        } else if let Some(timer) = self.timer.as_ref() {
            timer.wait(remaining);
        } else {
            thread::sleep(remaining);
        }

    }
}
