mod state;
pub(crate) use state::{CommandTracker, GeometryLatch, PendingCurve, PendingRestore};

pub(crate) struct MetricWindow<const SIZE: usize> {
    pub(crate) values: [f32; SIZE],
    pub(crate) count: usize,
    pub(crate) cursor: usize,
}

impl<const SIZE: usize> Default for MetricWindow<SIZE> {
    fn default() -> Self {

        Self { values: [0.0; SIZE], count: 0, cursor: 0 }

    }
}

impl<const SIZE: usize> MetricWindow<SIZE> {
    pub(crate) fn push(&mut self, value: f32) {

        if SIZE == 0 || !value.is_finite() || value < 0.0 {
            return;
        }
        self.values[self.cursor] = value;
        self.cursor = (self.cursor + 1) % self.values.len();
        self.count = (self.count + 1).min(self.values.len());

    }

    pub(crate) fn percentile(&self, percentile: f32, fallback: f32) -> f32 {

        if self.count == 0 {
            return fallback;
        }
        let mut values = [0.0; SIZE];
        values[..self.count].copy_from_slice(&self.values[..self.count]);
        values[..self.count].sort_by(f32::total_cmp);
        let index = ((self.count - 1) as f32 * percentile.clamp(0.0, 1.0)).round() as usize;
        values[index]

    }

    pub(crate) fn mad(&self) -> f32 {

        if self.count < 2 {
            return 0.0;
        }
        let mut values = [0.0; SIZE];
        values[..self.count].copy_from_slice(&self.values[..self.count]);
        let center = median(&mut values[..self.count]);
        for value in &mut values[..self.count] {
            *value = (*value - center).abs();
        }
        median(&mut values[..self.count])

    }
}

#[derive(Default)]
pub(crate) struct LatencyTracker {
    pub(crate) scheduler: MetricWindow<64>,
    pub(crate) compute: MetricWindow<64>,
    pub(crate) input: MetricWindow<64>,
    pub(crate) frame: MetricWindow<64>,
    pub(crate) ping: MetricWindow<32>,
    pub(crate) last_tick: Option<(Instant, f32)>,
    pub(crate) last_ping_sample: Option<Instant>,
    pub(crate) last_frame_sample: Option<Instant>,
    pub(crate) last_valid_ping: Option<(Instant, f32)>,
    pub(crate) last_raw_lead_ms: Option<f32>,
    pub(crate) last_floor_ms: Option<f32>,
    ping_jump_until: Option<Instant>,
    ping_jump_delta_ms: Option<f32>,
}

impl LatencyTracker {
    pub(crate) fn observe_ping(&mut self, now: Instant, ping_ms: Option<f32>) -> Option<f32> {

        let current = ping_ms.filter(|value| value.is_finite() && (0.0..=1_000.0).contains(value));
        if let Some(ping) = current {

            if self
                .last_valid_ping
                .is_some_and(|(at, _)| now.saturating_duration_since(at) > Duration::from_secs(3))
            {

                self.ping = MetricWindow::default();
                self.last_ping_sample = None;
                self.ping_jump_until = None;
                self.ping_jump_delta_ms = None;

            }
            if self.ping.count >= 3 && self.last_valid_ping.is_none_or(|(_, previous)| previous != ping) {

                let baseline = self.ping.percentile(0.5, ping);
                let delta = ping - baseline;
                if delta >= 30.0_f32.max(baseline * 0.5).max(self.ping.mad() * 4.0) {

                    self.ping_jump_until = Some(now + Duration::from_secs(2));
                    self.ping_jump_delta_ms = Some(delta);

                }

            }
            if self.last_ping_sample.is_none_or(|last| {
                now.checked_duration_since(last).is_some_and(|elapsed| elapsed >= Duration::from_millis(200))
            }) {

                self.ping.push(ping);
                self.last_ping_sample = Some(now);

            }
            self.last_valid_ping = Some((now, ping));

        }
        let fresh = self
            .last_valid_ping
            .is_some_and(|(at, _)| now.saturating_duration_since(at) <= Duration::from_secs(1));
        if fresh && self.ping_jump_until.is_some_and(|until| now <= until) {
            self.ping_jump_delta_ms
        } else {

            self.ping_jump_delta_ms = None;
            None

        }

    }

    pub(crate) fn begin_tick(&mut self, now: Instant, next_interval_ms: f32) {

        if let Some((last, expected_ms)) = self.last_tick
            && let Some(elapsed) = now.checked_duration_since(last)
        {
            self.scheduler.push((elapsed.as_secs_f32() * 1_000.0 - expected_ms).max(0.0));
        }
        self.last_tick = Some((now, next_interval_ms.clamp(0.0, 100.0)));

    }

    pub(crate) fn observe_compute(&mut self, duration: Duration) {

        self.compute.push(duration.as_secs_f32() * 1000.0);

    }

    pub(crate) fn observe_input(&mut self, duration_ms: f32) {

        self.input.push(duration_ms);

    }

    pub(crate) fn required_lead_with_tuning(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {

        self.required_lead_with_input_floor(
            now,
            ping_ms,
            game_fps,
            observation_age_ms,
            lag_ball,
            input_hook_reserve_ms,
            tuning,
        )

    }

    pub(crate) fn turn_guard_lead_with_tuning(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {

        self.required_lead_with_input_floor(now, ping_ms, game_fps, 0.0, false, 1.0, tuning)

    }

    fn required_lead_with_input_floor(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
        input_floor_ms: f32,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {

        let current_ping = ping_ms.filter(|value| value.is_finite() && (0.0..=1_000.0).contains(value));
        self.observe_ping(now, current_ping);
        let recent_ping = current_ping.or_else(|| {
            self.last_valid_ping.and_then(|(at, value)| {
                now.checked_duration_since(at)
                    .is_some_and(|elapsed| elapsed <= Duration::from_secs(3))
                    .then_some(value)
            })
        });
        let (ping, jitter) = recent_ping.map(|value| (value, 2.5 * self.ping.mad())).unwrap_or((50.0, 10.0));
        let current_frame_ms =
            game_fps.filter(|fps| fps.is_finite() && *fps > 1.0).map(|fps| (1_000.0 / fps).clamp(4.17, 100.0));
        if let Some(frame_ms) = current_frame_ms
            && self.last_frame_sample.is_none_or(|last| {
                now.checked_duration_since(last).is_some_and(|elapsed| elapsed >= Duration::from_millis(16))
            })
        {

            self.frame.push(frame_ms);
            self.last_frame_sample = Some(now);

        }
        // a fresh fps drop must win before the history catches up.
        let frame = self.frame.percentile(0.95, 16.67).max(current_frame_ms.unwrap_or(1_000.0 / 60.0));
        // below 120 fps, budget the extra motion and input frame phases.
        let frame_reserve_ms = if input_floor_ms >= input_hook_reserve_ms {
            (frame - 1_000.0 / 120.0).max(0.0) * 2.0
        } else {
            0.0
        };
        // SendInput crosses every global low-level hook before the target sees it.
        let input_ms = self.input.percentile(0.99, input_floor_ms).max(input_floor_ms);
        let base_lead_ms = self.scheduler.percentile(0.99, 4.0)
            + self.compute.percentile(0.99, 1.0)
            + input_ms
            + frame
            + frame_reserve_ms
            + server_acceptance_ms
            + ping * 0.5
            + jitter
            + 4.0;
        let max_lead = if lag_ball {
            tuning.lag_maximum_lead_ms
        } else {
            tuning.maximum_lead_ms
        };
        let floor_ms = ((if lag_ball {
            tuning.minimum_lead_ms.max(tuning.lag_minimum_lead_ms)
        } else {
            tuning.minimum_lead_ms
        }) + frame_reserve_ms)
            .min(max_lead);
        self.last_raw_lead_ms = Some(base_lead_ms);
        self.last_floor_ms = Some(floor_ms);
        let base_lead_ms = base_lead_ms.clamp(tuning.minimum_lead_ms, tuning.maximum_lead_ms);
        let base_lead_ms = base_lead_ms.max(floor_ms).min(max_lead);
        let stale_limit = if lag_ball {
            max_lag_stale_observation_ms
        } else {
            max_stale_observation_ms
        };
        (base_lead_ms + observation_age_ms.clamp(0.0, stale_limit)).min(max_lead) / 1_000.0

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/latency/inline_ping_tests.rs"]
mod ping_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/latency/inline_frame_tests.rs"]
mod frame_tests;

#[cfg(test)]
pub(crate) fn speed_required_lead(base_lead: f32, speed: f32, lag_ball: bool) -> f32 {

    speed_required_lead_with_tuning(base_lead, speed, lag_ball, &AutoParryTuningSettings::default())

}

pub(crate) fn speed_required_lead_with_tuning(
    base_lead: f32,
    speed: f32,
    lag_ball: bool,
    tuning: &AutoParryTuningSettings,
) -> f32 {

    let base_lead_ms = if base_lead.is_finite() {
        base_lead.max(0.0) * 1_000.0
    } else {
        tuning.minimum_lead_ms
    };
    let speed = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
    let fast_floor_ms = if speed > tuning.fast_lead_start_speed {
        tuning.fast_lead_base_ms + (speed - tuning.fast_lead_start_speed) * tuning.fast_lead_per_speed_ms
    } else {
        0.0
    };
    let lag_bonus_ms = if lag_ball && fast_floor_ms > 0.0 {
        tuning.lag_lead_bonus_ms
    } else {
        0.0
    };
    let minimum_ms = if lag_ball {
        tuning.lag_minimum_lead_ms
    } else {
        tuning.minimum_lead_ms
    };
    let maximum_ms = if lag_ball {
        tuning.lag_maximum_lead_ms
    } else {
        tuning.maximum_lead_ms
    };
    base_lead_ms.max(minimum_ms).max(fast_floor_ms + lag_bonus_ms).min(maximum_ms) / 1_000.0

}

#[cfg(test)]
pub(crate) fn close_clash_lead_bonus(closest_player_distance: Option<f32>, speed: f32) -> f32 {

    close_clash_lead_bonus_with_tuning(closest_player_distance, speed, &AutoParryTuningSettings::default())

}

pub(crate) fn close_clash_lead_bonus_with_tuning(
    closest_player_distance: Option<f32>,
    speed: f32,
    tuning: &AutoParryTuningSettings,
) -> f32 {

    let Some(distance) = closest_player_distance.filter(|distance| distance.is_finite() && *distance >= 0.0) else {
        return 0.0;
    };
    if distance >= tuning.close_clash_distance {
        return 0.0;
    }
    let span = (tuning.close_clash_distance - tuning.close_clash_full_distance).max(0.001);
    let proximity = ((tuning.close_clash_distance - distance) / span).clamp(0.0, 1.0).sqrt();
    let speed_factor = if speed.is_finite() {
        speed.clamp(0.0, 320.0) / 320.0
    } else {
        0.0
    };
    proximity * (tuning.close_clash_base_bonus_ms + tuning.close_clash_speed_bonus_ms * speed_factor) / 1_000.0

}

pub(crate) fn responsive_lead_bonus_with_tuning(
    speed: f32,
    closest_player_distance: Option<f32>,
    tuning: &AutoParryTuningSettings,
) -> f32 {

    let speed_bonus_ms = if speed.is_finite() {
        ((speed - tuning.fast_lead_start_speed).max(0.0) * tuning.fast_lead_per_speed_ms * 0.2).clamp(0.0, 35.0)
    } else {
        0.0
    };
    let close_bonus_ms =
        (close_clash_lead_bonus_with_tuning(closest_player_distance, speed, tuning) * 1_000.0).min(25.0);
    (speed_bonus_ms + close_bonus_ms).min(60.0) / 1_000.0

}

use super::*;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/latency/test_support.rs"]
mod test_support;
