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

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimeLaneDto {
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub deadline_misses: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimePerfDto {
    pub refresh_hz: f32,
    pub roblox_fps: Option<f32>,
    pub ping_ms: Option<f32>,
    pub control: RuntimeLaneDto,
    pub render: RuntimeLaneDto,
    pub maintenance: RuntimeLaneDto,
    pub present_interval: RuntimeLaneDto,
    pub present_fps: f32,
    pub dropped_frames: u64,
    pub coalesced_events: u64,
    pub viewport_anchor_mode: String,
    pub viewport_generation: u64,
    pub viewport_age_ms: Option<u64>,
    pub world_generation: u64,
    pub world_age_ms: Option<u64>,
    pub output_intent_age_ms: Option<u64>,
    pub trace_enabled: bool,
    pub trace_events_buffered: usize,
    pub updated_at_ms: u64,
    #[serde(flatten)]
    pub system: SystemTelemetryDto,
    pub alerts: Vec<PerformanceAlertDto>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RuntimeTraceEventDto {
    pub sequence: u64,
    pub lane: String,
    pub generation: u64,
    pub elapsed_us: u64,
    pub deadline_us: u64,
    pub viewport_generation: u64,
    pub viewport_age_ms: Option<u64>,
    pub world_generation: u64,
    pub world_age_ms: Option<u64>,
    pub anchor_mode: Option<String>,
    pub target_locked: Option<bool>,
    pub target_bone: Option<String>,
    pub aim_error_px: Option<f32>,
    pub intent_age_ms: Option<u64>,
    pub dropped: u64,
    pub coalesced: u64,
    pub combat_v2_mode: Option<UniversalCombatRuntimeMode>,
    pub combat_v2_drop_reason: Option<CombatDropReason>,
    pub shadow_aimbot: Option<CombatShadowReason>,
    pub shadow_trigger: Option<CombatShadowReason>,
    pub shadow_silent: Option<CombatShadowReason>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum RuntimeLane {
    Control,
    Render,
    Maintenance,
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

#[derive(Debug)]
struct RuntimeMetricsState {
    control: SampleWindow,
    render: SampleWindow,
    maintenance: SampleWindow,
    present_interval: SampleWindow,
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
        }
        state.record_trace(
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

    pub(super) fn record_present(&self, generation: u64, presented_at: Instant) {
        let mut state = self.state.lock();
        if let Some(previous) = state.last_presented_at {
            let elapsed = presented_at.saturating_duration_since(previous);
            state.present_interval.record(elapsed, None);
            state.record_trace("presentation", generation, duration_us(elapsed), 0);
        }
        state.last_presented_at = Some(presented_at);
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
        let present_fps = if present_interval.p50_us > 0 {
            1_000_000.0 / present_interval.p50_us as f32
        } else {
            0.0
        };
        RuntimePerfDto {
            refresh_hz,
            roblox_fps: None,
            ping_ms: None,
            control: state.control.dto(),
            render: state.render.dto(),
            maintenance: state.maintenance.dto(),
            present_interval,
            present_fps,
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
        }
    }

    pub(super) fn trace_snapshot(&self) -> Vec<RuntimeTraceEventDto> {
        self.state.lock().trace.iter().cloned().collect()
    }
}

pub(super) fn publish_runtime_performance(
    app: &AppHandle,
    state: &SharedState,
    options: &RuntimeOptions,
    renderer: &Option<PresentationWorker>,
    cadence: RuntimeCadence,
    universal: &UniversalStateDto,
    recorder_drops: u64,
    roblox_fps: Option<f32>,
    ping_ms: Option<f32>,
) {
    let dropped_frames = renderer
        .as_ref()
        .map(PresentationWorker::dropped_frames)
        .unwrap_or_default();
    let anchor_mode = anchor_mode(universal.viewport_anchor_mode);
    let coalesced_events = dropped_frames.saturating_add(recorder_drops);
    options
        .runtime_metrics
        .record_runtime_state(universal, dropped_frames, coalesced_events);
    let mut performance = options.runtime_metrics.snapshot(
        cadence.refresh_hz(),
        dropped_frames,
        coalesced_events,
        anchor_mode,
        universal.viewport_generation,
        universal.viewport_age_ms,
        universal.world_snapshot.generation,
        Some(universal.world_snapshot.age_ms),
        universal
            .control_intent
            .as_ref()
            .map(|intent| intent.age_ms),
    );
    performance.roblox_fps = roblox_fps;
    performance.ping_ms = ping_ms;
    performance.system = options.system_telemetry.read().clone();
    let (policy, notifications) = state.read(|current| {
        (
            current.settings.application.performance.clone(),
            current.settings.application.notifications.clone(),
        )
    });
    let mut alert_engine = options.alert_engine.lock();
    let events = alert_engine.evaluate(&performance, &policy);
    performance.alerts = alert_engine.active();
    drop(alert_engine);
    if notifications.enabled {
        for event in events {
            let enabled = if event.recovery {
                notifications.performance_recovery
            } else {
                match event.level {
                    AlertLevel::Warning => notifications.performance_warning,
                    AlertLevel::Critical => notifications.performance_critical,
                    AlertLevel::Normal => false,
                }
            };
            if enabled {
                let _ = crate::app::notifications::show_notice(
                    app,
                    crate::app::notifications::TestNotificationDto {
                        title: alert_title(&event),
                        description: format!(
                            "{} is {:.1}; threshold {:.1} at {}",
                            alert_label(&event.metric),
                            event.value,
                            event.threshold,
                            event.timestamp_ms
                        ),
                    },
                );
            }
        }
    }
    *options.runtime_perf.write() = performance.clone();
    let _ = app.emit("app://runtime-performance", performance);
}

fn alert_title(event: &PerformanceAlertDto) -> String {
    if event.recovery {
        return "Performance recovered".to_string();
    }
    match event.level {
        AlertLevel::Critical => "Critical performance alert".to_string(),
        AlertLevel::Warning => "Performance warning".to_string(),
        AlertLevel::Normal => "Performance status".to_string(),
    }
}

fn alert_label(metric: &str) -> &str {
    match metric {
        "system_cpu" => "System CPU",
        "process_cpu" => "A7omic CPU",
        "gpu" => "GPU",
        "ram" => "RAM",
        "ping" => "Ping",
        "roblox_fps" => "Roblox FPS",
        "present_fps" => "Present FPS",
        "frame_time_spike" => "Frame-time p95",
        "maintenance_p95" => "Maintenance p95",
        "dropped_frames" => "Dropped frames",
        "stale_viewport" => "Viewport age",
        "stale_world" => "World age",
        _ => "Runtime metric",
    }
}

pub(super) fn record_maintenance(metrics: &RuntimeMetrics, started_at: Instant) {
    metrics.record_lane(
        RuntimeLane::Maintenance,
        started_at.elapsed(),
        Duration::from_millis(50),
    );
}

fn anchor_mode(mode: ViewportAnchorMode) -> &'static str {
    match mode {
        ViewportAnchorMode::Captured => "captured",
        ViewportAnchorMode::Free => "free",
    }
}

fn duration_us(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}

fn percentile(values: &[u64], percentile: usize) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let rank = (values.len() * percentile).div_ceil(100).saturating_sub(1);
    values[rank.min(values.len() - 1)]
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
