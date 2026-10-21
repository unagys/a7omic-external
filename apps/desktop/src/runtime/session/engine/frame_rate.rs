use super::*;
use std::collections::VecDeque;
use std::time::Instant;

#[derive(Clone, Copy)]
struct FrameCounterSample {
    counter: u32,
    sampled_at: Instant,
}

#[derive(Default)]
pub(in super::super) struct FrameRateTracker {
    source: usize,
    samples: VecDeque<FrameCounterSample>,
}

impl FrameRateTracker {
    pub(in super::super) fn update(&mut self, source: usize, counter: u32, sampled_at: Instant) -> Option<f32> {

        let last = self.samples.back().map(|sample| sample.counter);
        let reset = last.is_some_and(|value| counter.wrapping_sub(value) > fps_max_counter_step);
        if source != self.source || reset {
            self.samples.clear();
        }

        self.source = source;
        self.samples.push_back(FrameCounterSample { counter, sampled_at });
        while self.samples.len() > 2 {

            let next_age = sampled_at.saturating_duration_since(self.samples[1].sampled_at);
            if next_age < fps_min_window {
                break;
            }
            self.samples.pop_front();

        }

        let first = self.samples.front()?;
        let elapsed = sampled_at.saturating_duration_since(first.sampled_at);
        if elapsed < fps_min_window || elapsed.is_zero() {
            return None;
        }
        let frames = counter.wrapping_sub(first.counter);
        let fps = frames as f32 / elapsed.as_secs_f32();
        (fps.is_finite() && (0.0..=2_000.0).contains(&fps)).then_some(fps)

    }
}
