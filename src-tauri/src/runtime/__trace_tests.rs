use super::*;

#[test]
fn diagnostic_configuration_is_revisioned_and_excludes_account_settings() {
    let (sender, receiver) = mpsc::sync_channel(4);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(sender);
    let settings = crate::settings::AppSettings::default();
    trace.record_settings(4, &settings);
    trace.record_settings(4, &settings);
    trace.record_settings(5, &settings);
    let first = serde_json::to_value(receiver.try_recv().unwrap()).unwrap();
    let second = serde_json::to_value(receiver.try_recv().unwrap()).unwrap();
    assert_eq!(first["revision"], 4);
    assert_eq!(second["revision"], 5);
    assert!(receiver.try_recv().is_err());
    assert_eq!(first["sha256"], second["sha256"]);
    assert!(first["effective"].get("auto_parry").is_some());
    assert!(first["effective"].get("application").is_none());
    assert_eq!(trace.status().settings_revision, Some(5));
    let idle = trace.idle();
    assert!(idle.status().revision > trace.status().revision);
    assert_eq!(
        idle.status().settings_sha256,
        trace.status().settings_sha256
    );
}

#[test]
fn full_trace_queue_reports_loss_without_blocking_combat() {
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(sender);
    let now = Instant::now();
    trace.write("first", "first", now, true);
    trace.write("second", "second", now, true);
    assert_eq!(trace.status().submitted, 2);
    assert_eq!(trace.status().dropped, 1);
    assert_eq!(receiver.try_recv().unwrap().sequence, 1);
    drop(receiver);
    trace.write("third", "third", now, true);
    assert!(!trace.enabled());
    assert_eq!(trace.status().dropped, 2);
    assert_eq!(
        trace.status().error.as_deref(),
        Some("diagnostics writer disconnected")
    );
}

#[test]
fn combat_trace_preserves_rechecks_and_redacts_player_identity() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "bladeball-trace-test-{}-{stamp}.jsonl",
        std::process::id()
    ));
    let mut trace = AutoParryTrace::open(&path).unwrap();
    let health = trace.health.clone();
    let ball = BallTelemetryDto {
        ball_id: Some("0000000012345678".to_string()),
        ball_name: Some("private-ball-name".to_string()),
        local_player: Some("fixture-local-player".to_string()),
        target: Some("fixture-other-player".to_string()),
        from: Some("fixture-parrier".to_string()),
        pass_generation: 9,
        curve_multiplier: Some(1.2),
        ..Default::default()
    };
    let combat = CombatStateDto::default();
    for _ in 0..2 {
        trace.record_combat(Instant::now(), 42, 7, true, false, true, &ball, &combat);
    }
    drop(trace);
    let text = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert_eq!(health.written.load(Ordering::Relaxed), 2);
    assert_eq!(health.dropped.load(Ordering::Relaxed), 0);
    assert!(!text.contains("fixture-local-player"));
    assert!(!text.contains("fixture-other-player"));
    assert!(!text.contains("fixture-parrier"));
    assert!(!text.contains("private-ball-name"));
    assert!(!text.contains("0000000012345678"));
    let records: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["ball"]["from"], "other");
    assert_eq!(records[0]["ball"]["ball_id"], records[1]["ball"]["ball_id"]);
    assert_eq!(records[1]["sequence"], 2);
    assert_eq!(records[1]["settings_revision"], 7);
    assert_eq!(ball.local_player.as_deref(), Some("fixture-local-player"));
}

#[test]
fn stopping_diagnostics_preserves_the_final_status() {
    let path = std::env::temp_dir().join(format!("parry-stop-{}.jsonl", uuid::Uuid::new_v4()));
    let mut trace = AutoParryTrace::open(&path).unwrap();
    trace.write("stop", "fixture", Instant::now(), true);
    let idle = trace.idle();
    assert!(!idle.enabled());
    trace.close();
    assert_eq!(idle.status().written, 1);
    assert_eq!(idle.status().submitted, 1);
    assert_eq!(idle.status().file, trace.status().file);
    fs::remove_file(path).unwrap();
}

#[test]
fn reversed_trace_clock_is_explicit_and_existing_files_are_preserved() {
    let (sender, receiver) = mpsc::sync_channel(1);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(sender);
    trace.write(
        "reversed",
        "reversed",
        trace.origin - Duration::from_millis(1),
        true,
    );
    let record = receiver.try_recv().unwrap();
    assert!(record.clock_reversed);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "bladeball-trace-preserve-{}-{stamp}.jsonl",
        std::process::id()
    ));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    drop(file);
    fs::write(&path, "preserve this fixture").unwrap();
    assert!(AutoParryTrace::open(&path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "preserve this fixture");
    fs::remove_file(path).unwrap();
}
