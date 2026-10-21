use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;

use super::*;

const sample_capacity: usize = 512;
const default_trace_capacity: usize = 512;

#[derive(Clone, Copy, Debug)]
pub(in crate::runtime) enum RuntimeLane {
    Control,
    Render,
    Maintenance,
    PresentRender,
}

#[derive(Clone, Debug)]
struct SampleWindow {
    values: VecDeque<u64>,
    capacity: usize,
    deadline_misses: u64,
}

impl SampleWindow {
    fn new(capacity: usize) -> Self {

        Self {
            values: VecDeque::with_capacity(capacity),
            capacity,
            deadline_misses: 0,
        }

    }

    fn record(&mut self, value: Duration, deadline: Option<Duration>) {

        if self.values.len() == self.capacity {
            self.values.pop_front();
        }
        self.values.push_back(duration_us(value));

        if deadline.is_some_and(|deadline| value > deadline) {
            self.deadline_misses = self.deadline_misses.saturating_add(1);
        }

    }

    fn dto(&self) -> RuntimeLaneDto {

        let mut values = self.values.iter().copied().collect::<Vec<_>>();
        values.sort_unstable();

        RuntimeLaneDto {
            samples: values.len(),
            p50_us: percentile(&values, 50),
            p95_us: percentile(&values, 95),
            p99_us: percentile(&values, 99),
            deadline_misses: self.deadline_misses,
        }

    }
}

fn present_rate(times: &VecDeque<Instant>) -> f32 {

    times
        .front()
        .zip(times.back())
        .and_then(|(first, last)| last.checked_duration_since(*first))
        .filter(|span| !span.is_zero())
        .map_or(0.0, |span| (times.len() - 1) as f32 / span.as_secs_f32())

}

#[derive(Debug)]
struct RuntimeMetricsState {
    control: SampleWindow,
    render: SampleWindow,
    maintenance: SampleWindow,
    present_interval: SampleWindow,
    present_render: SampleWindow,
    overlay_stages: [SampleWindow; 5],

    present_times: VecDeque<Instant>,
    presented_frames: u64,
    last_presented_at: Option<Instant>,

    trace_enabled: bool,
    trace_capacity: usize,
    trace_sequence: u64,
    trace: VecDeque<RuntimeTraceEventDto>,
}

impl RuntimeMetricsState {
    fn new(trace_enabled: bool, trace_capacity: usize) -> Self {

        Self {
            control: SampleWindow::new(sample_capacity),
            render: SampleWindow::new(sample_capacity),
            maintenance: SampleWindow::new(sample_capacity),
            present_interval: SampleWindow::new(sample_capacity),
            present_render: SampleWindow::new(sample_capacity),
            overlay_stages: std::array::from_fn(|_| SampleWindow::new(sample_capacity)),

            present_times: VecDeque::with_capacity(sample_capacity + 1),
            presented_frames: 0,
            last_presented_at: None,

            trace_enabled,
            trace_capacity,
            trace_sequence: 0,
            trace: VecDeque::with_capacity(trace_capacity),
        }

    }

    fn record_trace(&mut self, lane: &str, generation: u64, elapsed_us: u64, deadline_us: u64) {

        if !self.trace_enabled || self.trace_capacity == 0 {
            return;
        }

        self.trace_sequence = self.trace_sequence.wrapping_add(1).max(1);
        if self.trace.len() == self.trace_capacity {
            self.trace.pop_front();
        }
        self.trace.push_back(RuntimeTraceEventDto {
            sequence: self.trace_sequence,
            lane: lane.to_string(),
            generation,
            elapsed_us,
            deadline_us,
            ..Default::default()
        });

    }

    fn record_runtime_state(&mut self, universal: &UniversalStateDto, dropped: u64, coalesced: u64) {

        if !self.trace_enabled || self.trace_capacity == 0 {
            return;
        }

        self.trace_sequence = self.trace_sequence.wrapping_add(1).max(1);
        if self.trace.len() == self.trace_capacity {
            self.trace.pop_front();
        }
        self.trace.push_back(RuntimeTraceEventDto {
            sequence: self.trace_sequence,
            lane: "runtime_state".to_string(),
            generation: universal.control_intent.as_ref().map_or(0, |intent| intent.generation),
            viewport_generation: universal.viewport_generation,
            viewport_age_ms: universal.viewport_age_ms,
            world_generation: universal.world_snapshot.generation,
            world_age_ms: Some(universal.world_snapshot.age_ms),
            anchor_mode: Some(anchor_mode(universal.viewport_anchor_mode).to_string()),
            target_locked: Some(universal.aimbot_target_bone.is_some()),
            target_bone: universal.aimbot_target_bone.map(|bone| format!("{bone:?}")),
            aim_error_px: universal.aimbot_screen_distance,
            intent_age_ms: universal.control_intent.as_ref().map(|intent| intent.age_ms),
            dropped,
            coalesced,
            combat_v2_mode: Some(universal.combat_v2_mode),
            combat_v2_drop_reason: universal.combat_v2_drop_reason,
            shadow_aimbot: universal.combat_v2_shadow.map(|diff| diff.aimbot),
            shadow_trigger: universal.combat_v2_shadow.map(|diff| diff.trigger),
            shadow_silent: universal.combat_v2_shadow.map(|diff| diff.silent),
            ..Default::default()
        });

    }
}

#[derive(Clone, Debug)]
pub(in crate::runtime) struct RuntimeMetrics {
    state: Arc<Mutex<RuntimeMetricsState>>,
}

impl Default for RuntimeMetrics {
    fn default() -> Self {

        Self::new()

    }
}

impl RuntimeMetrics {
    pub(in crate::runtime) fn new() -> Self {

        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(
                std::env::var_os("FATOMIC_TRACE_RUNTIME").is_some(),
                default_trace_capacity,
            ))),
        }

    }

    #[cfg(test)]
    fn for_tests(trace_enabled: bool, trace_capacity: usize) -> Self {

        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(trace_enabled, trace_capacity))),
        }

    }

    pub(in crate::runtime) fn record_lane(&self, lane: RuntimeLane, elapsed: Duration, deadline: Duration) {

        let mut state = self.state.lock();
        match lane {

            RuntimeLane::Control => state.control.record(elapsed, Some(deadline)),
            RuntimeLane::Render => state.render.record(elapsed, Some(deadline)),
            RuntimeLane::Maintenance => state.maintenance.record(elapsed, Some(deadline)),
            RuntimeLane::PresentRender => state.present_render.record(elapsed, Some(deadline)),

        }

        state.record_trace(
            match lane {

                RuntimeLane::Control => "control",
                RuntimeLane::Render => "render",
                RuntimeLane::Maintenance => "maintenance",
                RuntimeLane::PresentRender => "present_render",

            },
            0,
            duration_us(elapsed),
            duration_us(deadline),
        );

    }

    pub(in crate::runtime) fn record_present(&self, generation: u64, presented_at: Instant, deadline: Duration) {

        let mut state = self.state.lock();
        state.presented_frames = state.presented_frames.saturating_add(1);
        if state.present_times.len() == sample_capacity + 1 {
            state.present_times.pop_front();
        }
        state.present_times.push_back(presented_at);

        if let Some(previous) = state.last_presented_at {

            let elapsed = presented_at.saturating_duration_since(previous);
            state.present_interval.record(elapsed, Some(deadline));
            state.record_trace("presentation", generation, duration_us(elapsed), duration_us(deadline));

        }

        state.last_presented_at = Some(presented_at);

    }

    pub(in crate::runtime) fn present_fps(&self) -> f32 {

        present_rate(&self.state.lock().present_times)

    }

    pub(in crate::runtime) fn pause_present(&self) {

        let mut state = self.state.lock();
        state.last_presented_at = None;
        state.present_times.clear();
        state.present_interval.values.clear();

    }

    pub(in crate::runtime) fn record_overlay_stages(&self, elapsed: [Duration; 5], deadline: Duration) {

        let mut state = self.state.lock();
        for (stage, elapsed) in state.overlay_stages.iter_mut().zip(elapsed) {
            stage.record(elapsed, Some(deadline));
        }

    }

    #[cfg(test)]
    pub(in crate::runtime) fn record_trace(&self, lane: &str, generation: u64, elapsed_us: u64, deadline_us: u64) {

        self.state.lock().record_trace(lane, generation, elapsed_us, deadline_us);

    }

    pub(in crate::runtime) fn record_runtime_state(&self, universal: &UniversalStateDto, dropped: u64, coalesced: u64) {

        self.state.lock().record_runtime_state(universal, dropped, coalesced);

    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::runtime) fn snapshot(
        &self,
        refresh_hz: f32,
        dropped_frames: u64,
        coalesced_events: u64,
        anchor_mode: &str,
        viewport_generation: u64,
        viewport_age_ms: Option<u64>,
        world_generation: u64,
        world_age_ms: Option<u64>,
        output_intent_age_ms: Option<u64>,
    ) -> RuntimePerfDto {

        let (
            control,
            render,
            maintenance,
            present_interval,
            present_render,
            overlay_stages,
            present_fps,
            presented_frames,
            trace_enabled,
            trace_events_buffered,
        ) = {

            let state = self.state.lock();
            // sorting percentiles must not hold the presentation writer's lock.
            (
                state.control.clone(),
                state.render.clone(),
                state.maintenance.clone(),
                state.present_interval.clone(),
                state.present_render.clone(),
                state.overlay_stages.clone(),
                present_rate(&state.present_times),
                state.presented_frames,
                state.trace_enabled,
                state.trace.len(),
            )

        };
        RuntimePerfDto {
            refresh_hz,
            roblox_fps: None,
            ping_ms: None,
            control: control.dto(),
            render: render.dto(),
            maintenance: maintenance.dto(),
            present_interval: present_interval.dto(),
            present_fps,
            presented_frames,
            present_render: present_render.dto(),
            overlay_stages: OverlayStagesDto {
                prepare: overlay_stages[0].dto(),
                acquire: overlay_stages[1].dto(),
                encode: overlay_stages[2].dto(),
                submit: overlay_stages[3].dto(),
                present: overlay_stages[4].dto(),
            },
            dropped_frames,
            coalesced_events,
            viewport_anchor_mode: anchor_mode.to_string(),
            viewport_generation,
            viewport_age_ms,
            world_generation,
            world_age_ms,
            output_intent_age_ms,
            trace_enabled,
            trace_events_buffered,
            auto_parry_trace: super::super::AutoParryTraceStatus::default(),
            updated_at_ms: unix_ms(),
            system: SystemTelemetryDto::default(),
            alerts: Vec::new(),
        }

    }

    pub(in crate::runtime) fn trace_snapshot(&self) -> Vec<RuntimeTraceEventDto> {

        self.state.lock().trace.iter().cloned().collect()

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/metrics/tests.rs"]
mod tests;
