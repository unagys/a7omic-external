use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct InputPause {
    origin: Instant,
    until_ms: AtomicU64,
}

impl InputPause {
    fn remaining_ms(&self, now_ms: u64) -> u64 {

        self.until_ms.load(Ordering::Acquire).saturating_sub(now_ms)

    }

    fn start(&self, now_ms: u64, duration_ms: u64) -> Result<u64, String> {

        if !(1..=2_000).contains(&duration_ms) {
            return Err("input pause must be between 1 and 2000 ms".to_string());
        }
        let previous = self.until_ms.load(Ordering::Acquire);
        if previous > now_ms {
            return Err("another input pause is active".to_string());
        }
        let until_ms = now_ms.saturating_add(duration_ms);
        self.until_ms
            .compare_exchange(previous, until_ms, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "another input pause is active".to_string())?;
        Ok(until_ms)

    }
}

static input_pause: std::sync::OnceLock<InputPause> = std::sync::OnceLock::new();

pub(in crate::runtime) fn input_pause_remaining_ms() -> u64 {

    input_pause.get().map_or(0, |pause| pause.remaining_ms(pause.origin.elapsed().as_millis() as u64))

}

pub(in crate::runtime) fn pause_input(duration_ms: u64) -> Result<u64, String> {

    let pause = input_pause.get_or_init(|| InputPause { origin: Instant::now(), until_ms: AtomicU64::new(0) });
    pause.start(pause.origin.elapsed().as_millis() as u64, duration_ms)

}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/trace/debug.rs"]
mod tests;
