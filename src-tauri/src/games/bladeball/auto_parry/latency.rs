pub(crate) struct MetricWindow<const SIZE: usize> {
    pub(crate) values: [f32; SIZE],
    pub(crate) count: usize,
    pub(crate) cursor: usize,
}

impl<const SIZE: usize> Default for MetricWindow<SIZE> {
    fn default() -> Self {
        Self {
            values: [0.0; SIZE],
            count: 0,
            cursor: 0,
        }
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
}

impl LatencyTracker {
    pub(crate) fn begin_tick(&mut self, now: Instant, next_interval_ms: f32) {
        if let Some((last, expected_ms)) = self.last_tick
            && let Some(elapsed) = now.checked_duration_since(last)
        {
            self.scheduler
                .push((elapsed.as_secs_f32() * 1_000.0 - expected_ms).max(0.0));
        }
        self.last_tick = Some((now, next_interval_ms.clamp(0.0, 100.0)));
    }

    pub(crate) fn observe_compute(&mut self, duration: Duration) {
        self.compute.push(duration.as_secs_f32() * 1000.0);
    }

    pub(crate) fn observe_input(&mut self, duration_ms: f32) {
        self.input.push(duration_ms);
    }

    #[cfg(test)]
    pub(crate) fn required_lead(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
    ) -> f32 {
        self.required_lead_with_tuning(
            now,
            ping_ms,
            render_fps,
            observation_age_ms,
            lag_ball,
            &AutoParryTuningSettings::default(),
        )
    }

    pub(crate) fn required_lead_with_tuning(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {
        self.required_lead_with_input_floor(
            now,
            ping_ms,
            render_fps,
            observation_age_ms,
            lag_ball,
            __INPUT_HOOK_RESERVE_MS,
            tuning,
        )
    }

    pub(crate) fn turn_guard_lead_with_tuning(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {
        self.required_lead_with_input_floor(now, ping_ms, render_fps, 0.0, false, 1.0, tuning)
    }

    fn required_lead_with_input_floor(
        &mut self,
        now: Instant,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        observation_age_ms: f32,
        lag_ball: bool,
        input_floor_ms: f32,
        tuning: &AutoParryTuningSettings,
    ) -> f32 {
        let current_ping =
            ping_ms.filter(|value| value.is_finite() && (0.0..=1_000.0).contains(value));
        if let Some(ping) = current_ping {
            if self.last_ping_sample.is_none_or(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed >= Duration::from_millis(200))
            }) {
                self.ping.push(ping);
                self.last_ping_sample = Some(now);
            }
            self.last_valid_ping = Some((now, ping));
        }
        let recent_ping = current_ping.or_else(|| {
            self.last_valid_ping.and_then(|(at, value)| {
                now.checked_duration_since(at)
                    .is_some_and(|elapsed| elapsed <= Duration::from_secs(3))
                    .then_some(value)
            })
        });
        let (ping, jitter) = recent_ping
            .map(|value| (value, 2.5 * self.ping.mad()))
            .unwrap_or((50.0, 10.0));
        if let Some(frame_ms) = render_fps
            .filter(|fps| fps.is_finite() && *fps > 1.0)
            .map(|fps| (1_000.0 / fps).clamp(4.17, 100.0))
            && self.last_frame_sample.is_none_or(|last| {
                now.checked_duration_since(last)
                    .is_some_and(|elapsed| elapsed >= Duration::from_millis(16))
            })
        {
            self.frame.push(frame_ms);
            self.last_frame_sample = Some(now);
        }
        let frame = self.frame.percentile(0.95, 16.67);
        // SendInput crosses every global low-level hook before the target sees it.
        let input_ms = self
            .input
            .percentile(0.99, input_floor_ms)
            .max(input_floor_ms);
        let base_lead_ms = self.scheduler.percentile(0.99, 4.0)
            + self.compute.percentile(0.99, 1.0)
            + input_ms
            + frame
            + __SERVER_ACCEPTANCE_MS
            + ping * 0.5
            + jitter
            + 4.0;
        let base_lead_ms = base_lead_ms.clamp(tuning.minimum_lead_ms, tuning.maximum_lead_ms);
        let base_lead_ms = if lag_ball {
            base_lead_ms.max(tuning.lag_minimum_lead_ms)
        } else {
            base_lead_ms
        };
        let stale_limit = if lag_ball {
            __MAX_LAG_STALE_OBSERVATION_MS
        } else {
            __MAX_STALE_OBSERVATION_MS
        };
        let max_lead = if lag_ball {
            tuning.lag_maximum_lead_ms
        } else {
            tuning.maximum_lead_ms
        };
        (base_lead_ms + observation_age_ms.clamp(0.0, stale_limit)).min(max_lead) / 1_000.0
    }
}

#[cfg(test)]
pub(crate) fn speed_required_lead(base_lead: f32, speed: f32, lag_ball: bool) -> f32 {
    speed_required_lead_with_tuning(
        base_lead,
        speed,
        lag_ball,
        &AutoParryTuningSettings::default(),
    )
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
    let speed = if speed.is_finite() {
        speed.max(0.0)
    } else {
        0.0
    };
    let fast_floor_ms = if speed > tuning.fast_lead_start_speed {
        tuning.fast_lead_base_ms
            + (speed - tuning.fast_lead_start_speed) * tuning.fast_lead_per_speed_ms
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
    base_lead_ms
        .max(minimum_ms)
        .max(fast_floor_ms + lag_bonus_ms)
        .min(maximum_ms)
        / 1_000.0
}

#[cfg(test)]
pub(crate) fn close_clash_lead_bonus(closest_player_distance: Option<f32>, speed: f32) -> f32 {
    close_clash_lead_bonus_with_tuning(
        closest_player_distance,
        speed,
        &AutoParryTuningSettings::default(),
    )
}

pub(crate) fn close_clash_lead_bonus_with_tuning(
    closest_player_distance: Option<f32>,
    speed: f32,
    tuning: &AutoParryTuningSettings,
) -> f32 {
    let Some(distance) =
        closest_player_distance.filter(|distance| distance.is_finite() && *distance >= 0.0)
    else {
        return 0.0;
    };
    if distance >= tuning.close_clash_distance {
        return 0.0;
    }
    let span = (tuning.close_clash_distance - tuning.close_clash_full_distance).max(0.001);
    let proximity = ((tuning.close_clash_distance - distance) / span)
        .clamp(0.0, 1.0)
        .sqrt();
    let speed_factor = if speed.is_finite() {
        speed.clamp(0.0, 320.0) / 320.0
    } else {
        0.0
    };
    proximity
        * (tuning.close_clash_base_bonus_ms + tuning.close_clash_speed_bonus_ms * speed_factor)
        / 1_000.0
}

pub(crate) fn responsive_lead_bonus_with_tuning(
    speed: f32,
    closest_player_distance: Option<f32>,
    tuning: &AutoParryTuningSettings,
) -> f32 {
    let speed_bonus_ms = if speed.is_finite() {
        ((speed - tuning.fast_lead_start_speed).max(0.0) * tuning.fast_lead_per_speed_ms * 0.2)
            .clamp(0.0, 35.0)
    } else {
        0.0
    };
    let close_bonus_ms =
        (close_clash_lead_bonus_with_tuning(closest_player_distance, speed, tuning) * 1_000.0)
            .min(25.0);
    (speed_bonus_ms + close_bonus_ms).min(60.0) / 1_000.0
}

#[derive(Clone, Copy)]
pub(crate) struct PendingRestore {
    pub(crate) at: Instant,
    pub(crate) x: i32,
    pub(crate) y: i32,
}

#[derive(Default)]
pub(crate) struct GeometryLatch {
    pub(crate) valid_run: u8,
    pub(crate) invalid_run: u8,
    pub(crate) obb_active: bool,
}

#[derive(Default)]
pub(crate) struct CommandTracker {
    pub(crate) ball: Option<usize>,
    pub(crate) observed_position: Option<Vec3>,
    pub(crate) projected_position: Option<Vec3>,
    pub(crate) observed_at: Option<Instant>,
    pub(crate) projected_at: Option<Instant>,
}

impl CommandTracker {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn project(
        &mut self,
        ball: usize,
        observed_position: Vec3,
        command_velocity: Option<Vec3>,
        now: Instant,
    ) -> (Vec3, bool) {
        if self.ball != Some(ball) {
            self.ball = Some(ball);
            self.observed_position = Some(observed_position);
            self.projected_position = Some(observed_position);
            self.observed_at = Some(now);
            self.projected_at = Some(now);
            return (observed_position, false);
        }

        let moved = self
            .observed_position
            .is_none_or(|previous| length(sub(observed_position, previous)) >= 0.01);
        let step = self
            .projected_at
            .and_then(|sampled| now.checked_duration_since(sampled))
            .unwrap_or_default();
        let stale = self
            .observed_at
            .and_then(|observed| now.checked_duration_since(observed))
            .unwrap_or_default();
        let mut projected = self.projected_position.unwrap_or(observed_position);
        let mut active = false;
        if moved {
            projected = observed_position;
            self.observed_at = Some(now);
        } else if let Some(command_velocity) = command_velocity
            && step > Duration::ZERO
            && stale <= __COMMAND_PROJECTION_LIMIT
        {
            projected = add(projected, scale(command_velocity, step.as_secs_f32()));
            active = length(sub(projected, observed_position)) >= 0.01;
        } else {
            projected = observed_position;
        }
        self.observed_position = Some(observed_position);
        self.projected_position = Some(projected);
        self.projected_at = Some(now);
        (projected, active)
    }
}

impl GeometryLatch {
    pub(crate) fn update(&mut self, valid: bool) {
        if valid {
            self.valid_run = self.valid_run.saturating_add(1);
            self.invalid_run = 0;
            if self.valid_run >= 3 {
                self.obb_active = true;
            }
        } else {
            self.invalid_run = self.invalid_run.saturating_add(1);
            self.valid_run = 0;
            if self.invalid_run >= 2 {
                self.obb_active = false;
            }
        }
    }
}
use super::*;
