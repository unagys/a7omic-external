use super::*;

pub(crate) fn publish_runtime_performance(
    app: &AppHandle,
    state: &SharedState,
    options: &RuntimeOptions,
    renderer: &Option<PresentationWorker>,
    cadence: RuntimeCadence,
    universal: &UniversalStateDto,
    roblox_fps: Option<f32>,
    ping_ms: Option<f32>,
) {
    let dropped_frames = renderer
        .as_ref()
        .map(PresentationWorker::dropped_frames)
        .unwrap_or_default();
    let coalesced_events = renderer
        .as_ref()
        .map(PresentationWorker::coalesced_frames)
        .unwrap_or_default();
    let anchor_mode = anchor_mode(universal.viewport_anchor_mode);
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
                        kind: if event.recovery {
                            crate::app::notifications::NotificationKind::Success
                        } else {
                            match event.level {
                                AlertLevel::Critical => {
                                    crate::app::notifications::NotificationKind::Critical
                                }
                                AlertLevel::Warning => {
                                    crate::app::notifications::NotificationKind::Warning
                                }
                                AlertLevel::Normal => {
                                    crate::app::notifications::NotificationKind::Info
                                }
                            }
                        },
                        duration_ms: None,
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
        "process_cpu" => "A7OMIC CPU",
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

pub(crate) fn record_maintenance(metrics: &RuntimeMetrics, started_at: Instant) {
    metrics.record_lane(
        RuntimeLane::Maintenance,
        started_at.elapsed(),
        Duration::from_millis(50),
    );
}

pub(super) fn anchor_mode(mode: ViewportAnchorMode) -> &'static str {
    match mode {
        ViewportAnchorMode::Captured => "captured",
        ViewportAnchorMode::Free => "free",
    }
}

pub(super) fn duration_us(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}

pub(super) fn percentile(values: &[u64], percentile: usize) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let rank = (values.len() * percentile).div_ceil(100).saturating_sub(1);
    values[rank.min(values.len() - 1)]
}
