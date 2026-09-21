use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::alerts::{AlertLevel, PerformanceAlertDto};
use super::system_telemetry::SystemTelemetryDto;
use super::{
    PresentationWorker, RuntimeCadence, RuntimeOptions, UniversalStateDto, ViewportAnchorMode,
};
use crate::games::universal::engine::{CombatDropReason, CombatShadowReason};
use crate::settings::UniversalCombatRuntimeMode;
use crate::state::SharedState;

const __SAMPLE_CAPACITY: usize = 512;
const __TRACE_CAPACITY: usize = 512;

#[path = "__metrics_types.rs"]
mod types;
pub use types::{OverlayStagesDto, RuntimeLaneDto, RuntimePerfDto, RuntimeTraceEventDto};

#[derive(Clone, Copy, Debug)]
pub(super) enum RuntimeLane {
    Control,
    Render,
    Maintenance,
    PresentRender,
}

#[derive(Debug)]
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
            control: SampleWindow::new(__SAMPLE_CAPACITY),
            render: SampleWindow::new(__SAMPLE_CAPACITY),
            maintenance: SampleWindow::new(__SAMPLE_CAPACITY),
            present_interval: SampleWindow::new(__SAMPLE_CAPACITY),
            present_render: SampleWindow::new(__SAMPLE_CAPACITY),
            overlay_stages: std::array::from_fn(|_| SampleWindow::new(__SAMPLE_CAPACITY)),
            present_times: VecDeque::with_capacity(__SAMPLE_CAPACITY + 1),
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

    fn record_runtime_state(
        &mut self,
        universal: &UniversalStateDto,
        dropped: u64,
        coalesced: u64,
    ) {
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
            generation: universal
                .control_intent
                .as_ref()
                .map_or(0, |intent| intent.generation),
            viewport_generation: universal.viewport_generation,
            viewport_age_ms: universal.viewport_age_ms,
            world_generation: universal.world_snapshot.generation,
            world_age_ms: Some(universal.world_snapshot.age_ms),
            anchor_mode: Some(anchor_mode(universal.viewport_anchor_mode).to_string()),
            target_locked: Some(universal.aimbot_target_bone.is_some()),
            target_bone: universal.aimbot_target_bone.map(|bone| format!("{bone:?}")),
            aim_error_px: universal.aimbot_screen_distance,
            intent_age_ms: universal
                .control_intent
                .as_ref()
                .map(|intent| intent.age_ms),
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
pub(super) struct RuntimeMetrics {
    state: Arc<Mutex<RuntimeMetricsState>>,
}

impl Default for RuntimeMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeMetrics {
    pub(super) fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(
                std::env::var_os("FATOMIC_TRACE_RUNTIME").is_some(),
                __TRACE_CAPACITY,
            ))),
        }
    }

    #[cfg(test)]
    fn for_tests(trace_enabled: bool, trace_capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(
                trace_enabled,
                trace_capacity,
            ))),
        }
    }

    pub(super) fn record_lane(&self, lane: RuntimeLane, elapsed: Duration, deadline: Duration) {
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

    pub(super) fn record_present(
        &self,
        generation: u64,
        presented_at: Instant,
        deadline: Duration,
    ) {
        let mut state = self.state.lock();
        state.presented_frames = state.presented_frames.saturating_add(1);
        if state.present_times.len() == __SAMPLE_CAPACITY + 1 {
            state.present_times.pop_front();
        }
        state.present_times.push_back(presented_at);
        if let Some(previous) = state.last_presented_at {
            let elapsed = presented_at.saturating_duration_since(previous);
            state.present_interval.record(elapsed, Some(deadline));
            state.record_trace(
                "presentation",
                generation,
                duration_us(elapsed),
                duration_us(deadline),
            );
        }
        state.last_presented_at = Some(presented_at);
    }

    pub(super) fn present_fps(&self) -> f32 {
        present_rate(&self.state.lock().present_times)
    }

    pub(super) fn pause_present(&self) {
        let mut state = self.state.lock();
        state.last_presented_at = None;
        state.present_times.clear();
        state.present_interval.values.clear();
    }

    pub(super) fn record_overlay_stages(&self, elapsed: [Duration; 5], deadline: Duration) {
        let mut state = self.state.lock();
        for (stage, elapsed) in state.overlay_stages.iter_mut().zip(elapsed) {
            stage.record(elapsed, Some(deadline));
        }
    }

    #[cfg(test)]
    pub(super) fn record_trace(
        &self,
        lane: &str,
        generation: u64,
        elapsed_us: u64,
        deadline_us: u64,
    ) {
        self.state
            .lock()
            .record_trace(lane, generation, elapsed_us, deadline_us);
    }

    pub(super) fn record_runtime_state(
        &self,
        universal: &UniversalStateDto,
        dropped: u64,
        coalesced: u64,
    ) {
        self.state
            .lock()
            .record_runtime_state(universal, dropped, coalesced);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn snapshot(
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
        let state = self.state.lock();
        let present_interval = state.present_interval.dto();
        let present_fps = present_rate(&state.present_times);
        RuntimePerfDto {
            refresh_hz,
            roblox_fps: None,
            ping_ms: None,
            control: state.control.dto(),
            render: state.render.dto(),
            maintenance: state.maintenance.dto(),
            present_interval,
            present_fps,
            presented_frames: state.presented_frames,
            present_render: state.present_render.dto(),
            overlay_stages: OverlayStagesDto {
                prepare: state.overlay_stages[0].dto(),
                acquire: state.overlay_stages[1].dto(),
                encode: state.overlay_stages[2].dto(),
                submit: state.overlay_stages[3].dto(),
                present: state.overlay_stages[4].dto(),
            },
            dropped_frames,
            coalesced_events,
            viewport_anchor_mode: anchor_mode.to_string(),
            viewport_generation,
            viewport_age_ms,
            world_generation,
            world_age_ms,
            output_intent_age_ms,
            trace_enabled: state.trace_enabled,
            trace_events_buffered: state.trace.len(),
            auto_parry_trace: super::AutoParryTraceStatus::default(),
            updated_at_ms: unix_ms(),
            system: SystemTelemetryDto::default(),
            alerts: Vec::new(),
        }
    }

    pub(super) fn trace_snapshot(&self) -> Vec<RuntimeTraceEventDto> {
        self.state.lock().trace.iter().cloned().collect()
    }
}

mod publish;
use publish::{anchor_mode, duration_us, percentile, unix_ms};
pub(super) use publish::{publish_runtime_performance, record_maintenance};

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
