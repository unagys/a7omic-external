use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;
use windows::Win32::System::SystemInformation::GetTickCount64;

struct ClockState {
    signed_anchor_s: Option<u64>,
    signed_anchor_tick_ms: u64,
    signed_watermark_s: Option<u64>,
    last_output_s: u64,
}

#[derive(Clone)]
pub struct AuthClock {
    inner: Arc<RwLock<ClockState>>,
}

impl Default for AuthClock {
    fn default() -> Self {
        Self {
            inner: Arc::new(RwLock::new(ClockState {
                signed_anchor_s: None,
                signed_anchor_tick_ms: monotonic_ms(),
                signed_watermark_s: None,
                last_output_s: 0,
            })),
        }
    }
}

impl AuthClock {
    pub fn now_s(&self) -> Result<u64, String> {
        self.now_at(monotonic_ms())
    }

    pub fn accept_signed_time(&self, server_time_s: u64) -> Result<(), String> {
        self.accept_signed_at(server_time_s, monotonic_ms())
    }

    fn now_at(&self, tick_ms: u64) -> Result<u64, String> {
        let mut state = self.inner.write();
        let candidate = match state.signed_anchor_s {
            Some(anchor) => anchor
                .checked_add(
                    tick_ms
                        .saturating_sub(state.signed_anchor_tick_ms)
                        .checked_div(1_000)
                        .unwrap_or_default(),
                )
                .ok_or_else(|| "auth clock overflowed".to_string())?,
            None => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "system clock is before the Unix epoch".to_string())?
                .as_secs(),
        };
        state.last_output_s = state.last_output_s.max(candidate);
        Ok(state.last_output_s)
    }

    fn accept_signed_at(&self, server_time_s: u64, tick_ms: u64) -> Result<(), String> {
        if server_time_s == 0 {
            return Err("signed server time is invalid".to_string());
        }
        let mut state = self.inner.write();
        if state
            .signed_watermark_s
            .is_some_and(|watermark| server_time_s < watermark)
        {
            return Err("signed server time rolled back".to_string());
        }
        let had_signed_anchor = state.signed_anchor_s.is_some();
        state.signed_anchor_s = Some(server_time_s);
        state.signed_anchor_tick_ms = tick_ms;
        state.signed_watermark_s = Some(server_time_s);
        state.last_output_s = if had_signed_anchor {
            state.last_output_s.max(server_time_s)
        } else {
            server_time_s
        };
        Ok(())
    }
}

pub fn monotonic_ms() -> u64 {
    unsafe { GetTickCount64() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_time_uses_a_monotonic_anchor() {
        let clock = AuthClock::default();
        let now_ms = 4_000;

        clock.accept_signed_at(1_000, now_ms).unwrap();

        assert_eq!(clock.now_at(now_ms).unwrap(), 1_000);
        assert_eq!(clock.now_at(now_ms + 5_000).unwrap(), 1_005);
        clock.accept_signed_at(1_004, now_ms + 5_000).unwrap();
        assert_eq!(clock.now_at(now_ms + 5_000).unwrap(), 1_005);
        assert_eq!(clock.now_at(now_ms + 2_000).unwrap(), 1_005);
    }

    #[test]
    fn signed_time_rejects_rollback() {
        let clock = AuthClock::default();
        let now_ms = 4_000;

        clock.accept_signed_at(1_000, now_ms).unwrap();

        assert!(clock.accept_signed_at(999, now_ms).is_err());
        assert!(clock.accept_signed_at(1_000, now_ms).is_ok());
        assert!(clock.accept_signed_at(1_001, now_ms).is_ok());
    }

    #[test]
    fn first_signed_time_replaces_the_untrusted_local_floor() {
        let clock = AuthClock::default();
        let now_ms = 4_000;
        {
            let mut state = clock.inner.write();
            state.last_output_s = 9_999;
        }

        clock.accept_signed_at(1_000, now_ms).unwrap();

        assert_eq!(clock.now_at(now_ms).unwrap(), 1_000);
        assert_eq!(clock.now_at(now_ms + 3_000).unwrap(), 1_003);
    }
}
