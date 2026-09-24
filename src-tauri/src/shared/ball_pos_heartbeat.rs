use std::time::{Duration, Instant};

const __BALL_POS_INTERVAL: Duration = Duration::from_millis(50);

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
        if now.duration_since(self.last_emit) < __BALL_POS_INTERVAL {
            return false;
        }
        self.last_emit = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_immediately_then_every_fifty_milliseconds() {
        let started = Instant::now();
        let mut heartbeat = BallPosHeartbeat::new(started);

        assert!(heartbeat.due(started));
        assert!(!heartbeat.due(started + Duration::from_millis(49)));
        assert!(heartbeat.due(started + Duration::from_millis(50)));
    }
}
