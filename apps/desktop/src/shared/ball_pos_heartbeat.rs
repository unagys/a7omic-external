use std::time::{Duration, Instant};

#[allow(non_upper_case_globals)]
const ball_pos_interval: Duration = Duration::from_millis(50);

pub(crate) struct BallPosHeartbeat {
    last_emit: Instant,
}

impl BallPosHeartbeat {
    pub(crate) fn new(now: Instant) -> Self {

        Self {
            last_emit: now.checked_sub(Duration::from_secs(1)).unwrap_or(now),
        }

    }

    pub(crate) fn due(&mut self, now: Instant) -> bool {

        if now.duration_since(self.last_emit) < ball_pos_interval {
            return false;
        }
        self.last_emit = now;
        true

    }
}

#[cfg(test)]
#[path = "../../tests/unit/shared/ball_pos_heartbeat/inline_tests.rs"]
mod tests;
