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
