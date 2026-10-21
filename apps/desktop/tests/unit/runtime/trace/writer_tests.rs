use super::*;

#[test]
fn ordinary_startup_does_not_record_combat() {

    let mut trace = AutoParryTrace::startup(None, false);
    let ball = BallTelemetryDto::default();
    let combat = CombatStateDto::default();
    let settings = crate::settings::AppSettings::default();
    for _ in 0..1_000 {

        trace.record_combat(Instant::now(), 42, 0, true, false, true, "allowed", &ball, &combat, &[]);
        trace.record_settings(0, &settings);
        trace.record_gameplay(Instant::now(), [Duration::from_millis(3); 6], Duration::from_millis(2));

    }
    let status = trace.status();
    assert!(!status.enabled);
    assert_eq!(status.submitted, 0);
    assert_eq!(status.file, None);
    assert_eq!(status.error, None);
    assert!(trace.worker.is_none());

}

#[test]
fn explicit_startup_keeps_diagnostic_capture_available() {

    let path = std::env::temp_dir().join(format!("parry-startup-{}.jsonl", uuid::Uuid::new_v4()));
    let mut trace = AutoParryTrace::startup(Some(&path), false);
    assert!(trace.enabled());
    trace.record_combat(
        Instant::now(),
        42,
        0,
        true,
        false,
        true,
        "allowed",
        &BallTelemetryDto::default(),
        &CombatStateDto::default(),
        &[],
    );
    trace.close();
    assert_eq!(trace.status().error, None);
    let records = fs::read_to_string(&path).unwrap();
    assert!(records.contains("\"kind\":\"provenance\""));
    assert!(records.contains("\"kind\":\"combat\""));
    fs::remove_file(path).unwrap();

}
