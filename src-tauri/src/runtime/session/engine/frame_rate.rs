use super::*;

#[derive(Clone, Copy)]
struct FrameCounterSample {
    counter: u32,
    sampled_at: std::time::Instant,
}

#[derive(Default)]
pub(in super::super) struct FrameRateTracker {
    samples: std::collections::VecDeque<FrameCounterSample>,
}

impl FrameRateTracker {
    /**BEGIN update */
    pub(in super::super) fn update(
        &mut self,
        counter: u32,
        sampled_at: std::time::Instant,
    ) -> Option<f32> {
        if self
            .samples
            .back()
            .is_some_and(|sample| counter.wrapping_sub(sample.counter) > __FPS_MAX_COUNTER_STEP)
        {
            self.samples.clear();
        }
        self.samples.push_back(FrameCounterSample {
            counter,
            sampled_at,
        });
        while self.samples.len() > 2
            && self.samples.get(1).is_some_and(|sample| {
                sampled_at.saturating_duration_since(sample.sampled_at) >= __FPS_MIN_WINDOW
            })
        {
            self.samples.pop_front();
        }
        let first = self.samples.front()?;
        let elapsed = sampled_at.saturating_duration_since(first.sampled_at);
        if elapsed < __FPS_MIN_WINDOW || elapsed.is_zero() {
            return None;
        }
        let frames = counter.wrapping_sub(first.counter);
        let fps = frames as f32 / elapsed.as_secs_f32();
        (fps.is_finite() && (0.0..=2_000.0).contains(&fps)).then_some(fps)
    }

    /**BEGIN reset */
    pub(in super::super) fn reset(&mut self) {
        self.samples.clear();
    }
}
