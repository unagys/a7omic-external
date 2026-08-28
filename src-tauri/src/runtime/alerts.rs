use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::RuntimePerfDto;
use crate::settings::PerformanceSettings;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertLevel {
    #[default]
    Normal,
    Warning,
    Critical,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PerformanceAlertDto {
    pub metric: String,
    pub level: AlertLevel,
    pub value: f32,
    pub threshold: f32,
    pub timestamp_ms: u64,
    pub recovery: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct MetricState {
    level: AlertLevel,
    candidate: AlertLevel,
    samples: u8,
    last_notification_ms: u64,
    value: f32,
    threshold: f32,
}

#[derive(Default)]
pub(super) struct PerformanceAlertEngine {
    metrics: HashMap<&'static str, MetricState>,
    dropped_frames: Option<u64>,
}

impl PerformanceAlertEngine {
    pub(super) fn evaluate(
        &mut self,
        performance: &RuntimePerfDto,
        policy: &PerformanceSettings,
    ) -> Vec<PerformanceAlertDto> {
        let mut events = Vec::new();
        self.evaluate_high(
            "system_cpu",
            performance.system.system_cpu.value,
            policy.cpu_warning,
            policy.cpu_critical,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "process_cpu",
            performance.system.process_cpu.value,
            policy.cpu_warning,
            policy.cpu_critical,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "gpu",
            performance.system.gpu.value,
            policy.cpu_warning,
            policy.cpu_critical,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "ram",
            performance.system.ram.value,
            policy.ram_warning,
            policy.ram_critical,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "ping",
            performance.ping_ms,
            policy.ping_warning_ms,
            policy.ping_critical_ms,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        let refresh = performance.refresh_hz.max(1.0);
        self.evaluate_low(
            "roblox_fps",
            performance.roblox_fps,
            refresh * policy.fps_warning_ratio,
            refresh * policy.fps_critical_ratio,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_low(
            "present_fps",
            (performance.present_fps > 0.0).then_some(performance.present_fps),
            refresh * policy.present_warning_ratio,
            refresh * policy.present_critical_ratio,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        let frame_budget_us = 1_000_000.0 / refresh;
        self.evaluate_high(
            "frame_time_spike",
            (performance.present_interval.samples > 0)
                .then_some(performance.present_interval.p95_us as f32),
            frame_budget_us * 1.35,
            frame_budget_us * 2.0,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "maintenance_p95",
            (performance.maintenance.samples > 0).then_some(performance.maintenance.p95_us as f32),
            frame_budget_us,
            frame_budget_us * 3.0,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        let dropped_delta = self
            .dropped_frames
            .replace(performance.dropped_frames)
            .map(|previous| performance.dropped_frames.saturating_sub(previous) as f32);
        self.evaluate_high(
            "dropped_frames",
            dropped_delta,
            1.0,
            5.0,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "stale_viewport",
            performance.viewport_age_ms.map(|value| value as f32),
            250.0,
            1_000.0,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        self.evaluate_high(
            "stale_world",
            performance.world_age_ms.map(|value| value as f32),
            250.0,
            1_000.0,
            performance.updated_at_ms,
            policy,
            &mut events,
        );
        events
    }

    pub(super) fn active(&self) -> Vec<PerformanceAlertDto> {
        let mut active = self
            .metrics
            .iter()
            .filter(|(_, state)| state.level != AlertLevel::Normal)
            .map(|(metric, state)| PerformanceAlertDto {
                metric: (*metric).to_string(),
                level: state.level,
                value: state.value,
                threshold: state.threshold,
                timestamp_ms: state.last_notification_ms,
                recovery: false,
            })
            .collect::<Vec<_>>();
        active.sort_by(|left, right| left.metric.cmp(&right.metric));
        active
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_high(
        &mut self,
        metric: &'static str,
        value: Option<f32>,
        warning: f32,
        critical: f32,
        now_ms: u64,
        policy: &PerformanceSettings,
        events: &mut Vec<PerformanceAlertDto>,
    ) {
        let Some(value) = value.filter(|value| value.is_finite()) else {
            return;
        };
        let current = self.metrics.get(metric).copied().unwrap_or_default().level;
        let next = if value >= critical {
            AlertLevel::Critical
        } else if value >= warning {
            AlertLevel::Warning
        } else if current != AlertLevel::Normal && value > warning * 0.95 {
            current
        } else {
            AlertLevel::Normal
        };
        let threshold = match next {
            AlertLevel::Critical => critical,
            AlertLevel::Warning | AlertLevel::Normal => warning,
        };
        self.record(metric, value, threshold, next, now_ms, policy, events);
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_low(
        &mut self,
        metric: &'static str,
        value: Option<f32>,
        warning: f32,
        critical: f32,
        now_ms: u64,
        policy: &PerformanceSettings,
        events: &mut Vec<PerformanceAlertDto>,
    ) {
        let Some(value) = value.filter(|value| value.is_finite()) else {
            return;
        };
        let current = self.metrics.get(metric).copied().unwrap_or_default().level;
        let next = if value <= critical {
            AlertLevel::Critical
        } else if value <= warning {
            AlertLevel::Warning
        } else if current != AlertLevel::Normal && value < warning * 1.05 {
            current
        } else {
            AlertLevel::Normal
        };
        let threshold = match next {
            AlertLevel::Critical => critical,
            AlertLevel::Warning | AlertLevel::Normal => warning,
        };
        self.record(metric, value, threshold, next, now_ms, policy, events);
    }

    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        metric: &'static str,
        value: f32,
        threshold: f32,
        candidate: AlertLevel,
        now_ms: u64,
        policy: &PerformanceSettings,
        events: &mut Vec<PerformanceAlertDto>,
    ) {
        let state = self.metrics.entry(metric).or_default();
        state.value = value;
        state.threshold = threshold;
        if state.candidate == candidate {
            state.samples = state.samples.saturating_add(1);
        } else {
            state.candidate = candidate;
            state.samples = 1;
        }
        if state.samples < policy.sustained_samples || candidate == state.level {
            return;
        }
        let recovery = candidate == AlertLevel::Normal;
        if recovery && !policy.recovery_notifications {
            state.level = candidate;
            return;
        }
        let cooldown_ms = u64::from(policy.cooldown_seconds) * 1_000;
        if !recovery
            && state.last_notification_ms > 0
            && now_ms.saturating_sub(state.last_notification_ms) < cooldown_ms
            && candidate != AlertLevel::Critical
        {
            state.level = candidate;
            return;
        }
        state.level = candidate;
        state.last_notification_ms = now_ms;
        events.push(PerformanceAlertDto {
            metric: metric.to_string(),
            level: candidate,
            value,
            threshold,
            timestamp_ms: now_ms,
            recovery,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn performance(cpu: Option<f32>, now: u64) -> RuntimePerfDto {
        let mut value = RuntimePerfDto::default();
        value.system.system_cpu.available = cpu.is_some();
        value.system.system_cpu.value = cpu;
        value.updated_at_ms = now;
        value.refresh_hz = 60.0;
        value
    }

    #[test]
    fn requires_sustained_samples_and_recovers_with_hysteresis() {
        let mut engine = PerformanceAlertEngine::default();
        let policy = PerformanceSettings::default();

        assert!(
            engine
                .evaluate(&performance(Some(90.0), 1_000), &policy)
                .is_empty()
        );
        assert!(
            engine
                .evaluate(&performance(Some(90.0), 2_000), &policy)
                .is_empty()
        );
        let warning = engine.evaluate(&performance(Some(90.0), 3_000), &policy);
        assert_eq!(warning[0].level, AlertLevel::Warning);
        assert!(
            engine
                .evaluate(&performance(Some(83.0), 4_000), &policy)
                .is_empty()
        );
        assert!(
            engine
                .evaluate(&performance(Some(79.0), 5_000), &policy)
                .is_empty()
        );
        assert!(
            engine
                .evaluate(&performance(Some(79.0), 6_000), &policy)
                .is_empty()
        );
        let recovery = engine.evaluate(&performance(Some(79.0), 7_000), &policy);
        assert!(recovery[0].recovery);
    }

    #[test]
    fn unavailable_metrics_never_create_false_alerts() {
        let mut engine = PerformanceAlertEngine::default();
        let policy = PerformanceSettings::default();

        for now in 1..10 {
            assert!(engine.evaluate(&performance(None, now), &policy).is_empty());
        }
        assert!(engine.active().is_empty());
    }

    #[test]
    fn cooldown_suppresses_repeated_warning_but_allows_critical_escalation() {
        let mut engine = PerformanceAlertEngine::default();
        let policy = PerformanceSettings {
            sustained_samples: 1,
            cooldown_seconds: 30,
            ..PerformanceSettings::default()
        };

        assert_eq!(
            engine.evaluate(&performance(Some(90.0), 1_000), &policy)[0].level,
            AlertLevel::Warning
        );
        assert!(engine.evaluate(&performance(Some(60.0), 2_000), &policy)[0].recovery);
        assert!(
            engine
                .evaluate(&performance(Some(90.0), 3_000), &policy)
                .is_empty()
        );
        assert_eq!(
            engine.evaluate(&performance(Some(98.0), 4_000), &policy)[0].level,
            AlertLevel::Critical
        );
    }
}
