use std::collections::VecDeque;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter};

use super::alerts::{AlertLevel, PerformanceAlertDto};
use super::system_telemetry::SystemTelemetryDto;
use super::{
    PresentationWorker, RuntimeCadence, RuntimeOptions, UniversalStateDto, ViewportAnchorMode,
};
use crate::shared::frame::{DepthMesh, RenderFrame, WorldMeshBatch};
use crate::shared::time::unix_ms;
use crate::state::SharedState;

const __sample_capacity: usize = 512;
const __trace_capacity: usize = 512;

mod __types;
pub use __types::{RuntimeLaneDto, RuntimePerfDto, RuntimeTraceEventDto};

#[derive(Clone, Copy, Debug)]
pub(super) enum RuntimeLane {
    Control,
    Render,
    Maintenance,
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

    fn dto(mut self) -> RuntimeLaneDto {
        let values = self.values.make_contiguous();
        values.sort_unstable();
        RuntimeLaneDto {
            samples: values.len(),
            p50_us: percentile(values, 50),
            p95_us: percentile(values, 95),
            p99_us: percentile(values, 99),
            deadline_misses: self.deadline_misses,
        }
    }
}

#[derive(Debug)]
struct RuntimeMetricsState {
    control: SampleWindow,
    maintenance: SampleWindow,
    frame_commands: usize,
    frame_exact_scene: bool,
    frame_world_scene: bool,
    frame_world_depth_meshes: usize,
    frame_world_depth_triangles: usize,
    frame_world_batches: usize,
    frame_world_instances: usize,
    frame_depth_source: Option<Weak<[DepthMesh]>>,
    frame_batch_source: Option<Weak<[WorldMeshBatch]>>,
    frame_width: u32,
    frame_height: u32,
    frame_updated_at_ms: u64,
    trace_enabled: bool,
    trace_capacity: usize,
    trace_sequence: u64,
    trace: VecDeque<RuntimeTraceEventDto>,
}

impl RuntimeMetricsState {
    fn new(trace_enabled: bool, trace_capacity: usize) -> Self {
        Self {
            control: SampleWindow::new(__sample_capacity),
            maintenance: SampleWindow::new(__sample_capacity),
            frame_commands: 0,
            frame_exact_scene: false,
            frame_world_scene: false,
            frame_world_depth_meshes: 0,
            frame_world_depth_triangles: 0,
            frame_world_batches: 0,
            frame_world_instances: 0,
            frame_depth_source: None,
            frame_batch_source: None,
            frame_width: 0,
            frame_height: 0,
            frame_updated_at_ms: 0,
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

#[derive(Debug)]
struct PresentationMetricsState {
    render: SampleWindow,
    present_interval: SampleWindow,
    last_presented_at: Option<Instant>,
    frame_world_drawn: bool,
    world_renderer_ready: bool,
    world_renderer_error: Option<String>,
}

impl PresentationMetricsState {
    fn new() -> Self {
        Self {
            render: SampleWindow::new(__sample_capacity),
            present_interval: SampleWindow::new(__sample_capacity),
            last_presented_at: None,
            frame_world_drawn: false,
            world_renderer_ready: false,
            world_renderer_error: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct RuntimeMetrics {
    state: Arc<Mutex<RuntimeMetricsState>>,
    presentation: Arc<Mutex<PresentationMetricsState>>,
    trace_enabled: bool,
}

impl Default for RuntimeMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeMetrics {
    pub(super) fn new() -> Self {
        let trace_enabled = std::env::var_os("A7OMIC_TRACE_RUNTIME").is_some();
        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(
                trace_enabled,
                __trace_capacity,
            ))),
            presentation: Arc::new(Mutex::new(PresentationMetricsState::new())),
            trace_enabled,
        }
    }

    #[cfg(test)]
    fn for_tests(trace_enabled: bool, trace_capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(RuntimeMetricsState::new(
                trace_enabled,
                trace_capacity,
            ))),
            presentation: Arc::new(Mutex::new(PresentationMetricsState::new())),
            trace_enabled,
        }
    }

    pub(super) fn record_lane(&self, lane: RuntimeLane, elapsed: Duration, deadline: Duration) {
        if matches!(lane, RuntimeLane::Render) {
            self.presentation
                .lock()
                .render
                .record(elapsed, Some(deadline));
        } else {
            let mut state = self.state.lock();
            match lane {
                RuntimeLane::Control => state.control.record(elapsed, Some(deadline)),
                RuntimeLane::Maintenance => state.maintenance.record(elapsed, Some(deadline)),
                RuntimeLane::Render => unreachable!(),
            }
        }
        if self.trace_enabled {
            self.state.lock().record_trace(
                match lane {
                    RuntimeLane::Control => "control",
                    RuntimeLane::Render => "render",
                    RuntimeLane::Maintenance => "maintenance",
                },
                0,
                duration_us(elapsed),
                duration_us(deadline),
            );
        }
    }

    pub(super) fn pause_present(&self) {
        let mut presentation = self.presentation.lock();
        presentation.last_presented_at = None;
        presentation.present_interval.values.clear();
        presentation.render.values.clear();
        presentation.frame_world_drawn = false;
    }

    pub(super) fn record_present(&self, generation: u64, presented_at: Instant) {
        let mut presentation = self.presentation.lock();
        if let Some(previous) = presentation.last_presented_at {
            let elapsed = presented_at.saturating_duration_since(previous);
            presentation.present_interval.record(elapsed, None);
            presentation.last_presented_at = Some(presented_at);
            drop(presentation);
            if self.trace_enabled {
                self.state
                    .lock()
                    .record_trace("presentation", generation, duration_us(elapsed), 0);
            }
            return;
        }
        presentation.last_presented_at = Some(presented_at);
    }

    pub(super) fn record_frame(&self, frame: &RenderFrame) {
        let mut state = self.state.lock();
        state.frame_commands = frame.commands.len();
        state.frame_exact_scene = frame.exact_scene.is_some();
        state.frame_world_scene = frame.world_scene.is_some();
        if let Some(scene) = frame.world_scene.as_ref() {
            state.frame_world_depth_meshes = scene.depth_meshes.len();
            state.frame_world_batches = scene.batches.len();
            // weak refs preserve identity without retaining geometry assets.
            if !state.frame_depth_source.as_ref().is_some_and(|source| {
                std::ptr::eq(source.as_ptr(), Arc::as_ptr(&scene.depth_meshes))
            }) {
                state.frame_world_depth_triangles = scene
                    .depth_meshes
                    .iter()
                    .map(|mesh| mesh.indices.len() / 3)
                    .sum();
                state.frame_depth_source = Some(Arc::downgrade(&scene.depth_meshes));
            }
            if !state
                .frame_batch_source
                .as_ref()
                .is_some_and(|source| std::ptr::eq(source.as_ptr(), Arc::as_ptr(&scene.batches)))
            {
                state.frame_world_instances = scene
                    .batches
                    .iter()
                    .map(|batch| batch.instances.len())
                    .sum();
                state.frame_batch_source = Some(Arc::downgrade(&scene.batches));
            }
        } else {
            state.frame_world_depth_meshes = 0;
            state.frame_world_depth_triangles = 0;
            state.frame_world_batches = 0;
            state.frame_world_instances = 0;
            state.frame_depth_source = None;
            state.frame_batch_source = None;
        }
        state.frame_width = frame.width;
        state.frame_height = frame.height;
        state.frame_updated_at_ms = unix_ms();
    }

    pub(super) fn record_world_renderer(&self, ready: bool, drawn: bool, error: Option<&str>) {
        let mut presentation = self.presentation.lock();
        presentation.world_renderer_ready = ready;
        presentation.frame_world_drawn = drawn;
        if presentation.world_renderer_error.as_deref() != error {
            presentation.world_renderer_error = error.map(str::to_string);
        }
    }

    pub(super) fn trace_enabled(&self) -> bool {
        self.trace_enabled
    }

    pub(super) fn record_render_phases(
        &self,
        generation: u64,
        deadline: Duration,
        phases: [u64; 5],
    ) {
        if !self.trace_enabled {
            return;
        }
        let mut state = self.state.lock();
        let deadline_us = duration_us(deadline);
        for (lane, elapsed_us) in [
            "render_acquire",
            "render_paint",
            "render_encode",
            "render_submit",
            "render_present",
        ]
        .into_iter()
        .zip(phases)
        {
            state.record_trace(lane, generation, elapsed_us, deadline_us);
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
        let presentation = self.presentation.lock();
        let control = state.control.clone();
        let maintenance = state.maintenance.clone();
        let render = presentation.render.clone();
        let present_interval = presentation.present_interval.clone();
        let mut snapshot = RuntimePerfDto {
            refresh_hz,
            roblox_fps: None,
            ping_ms: None,
            control: RuntimeLaneDto::default(),
            render: RuntimeLaneDto::default(),
            maintenance: RuntimeLaneDto::default(),
            present_interval: RuntimeLaneDto::default(),
            present_fps: 0.0,
            frame_commands: state.frame_commands,
            frame_exact_scene: state.frame_exact_scene,
            frame_world_scene: state.frame_world_scene,
            frame_world_drawn: presentation.frame_world_drawn,
            frame_world_depth_meshes: state.frame_world_depth_meshes,
            frame_world_depth_triangles: state.frame_world_depth_triangles,
            frame_world_batches: state.frame_world_batches,
            frame_world_instances: state.frame_world_instances,
            world_renderer_ready: presentation.world_renderer_ready,
            world_renderer_error: presentation.world_renderer_error.clone(),
            frame_width: state.frame_width,
            frame_height: state.frame_height,
            frame_updated_at_ms: state.frame_updated_at_ms,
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
            updated_at_ms: unix_ms(),
            system: SystemTelemetryDto::default(),
            alerts: Vec::new(),
        };
        drop(presentation);
        drop(state);
        let elapsed_us: u64 = present_interval.values.iter().sum();
        if elapsed_us > 0 {
            snapshot.present_fps =
                present_interval.values.len() as f32 * 1_000_000.0 / elapsed_us as f32;
        }
        snapshot.control = control.dto();
        snapshot.maintenance = maintenance.dto();
        snapshot.render = render.dto();
        snapshot.present_interval = present_interval.dto();
        snapshot
    }

    pub(super) fn trace_snapshot(&self) -> Vec<RuntimeTraceEventDto> {
        self.state.lock().trace.iter().cloned().collect()
    }
}

mod publish;
use publish::{anchor_mode, duration_us, percentile};
pub(super) use publish::{publish_runtime_performance, record_maintenance};

#[cfg(test)]
mod phase_tests {
    use super::*;

    #[test]
    fn render_phase_trace_is_opt_in_and_bounded() {
        for enabled in [false, true] {
            let metrics = RuntimeMetrics::for_tests(enabled, 3);
            assert_eq!(metrics.trace_enabled(), enabled);
            metrics.record_render_phases(41, Duration::from_micros(2_083), [11, 22, 33, 44, 55]);
            let trace = metrics.trace_snapshot();
            if enabled {
                assert_eq!(trace.len(), 3);
                for (event, (sequence, lane, elapsed_us)) in trace.iter().zip([
                    (3, "render_encode", 33),
                    (4, "render_submit", 44),
                    (5, "render_present", 55),
                ]) {
                    assert_eq!(event.sequence, sequence);
                    assert_eq!(event.lane, lane);
                    assert_eq!(event.elapsed_us, elapsed_us);
                    assert_eq!(event.generation, 41);
                    assert_eq!(event.deadline_us, 2_083);
                }
            } else {
                assert!(trace.is_empty());
            }
            let presentation = metrics.presentation.lock();
            assert!(presentation.render.values.is_empty());
            assert!(presentation.present_interval.values.is_empty());
            drop(presentation);
            let state = metrics.state.lock();
            assert!(state.control.values.is_empty());
            assert!(state.maintenance.values.is_empty());
        }
    }
}

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
