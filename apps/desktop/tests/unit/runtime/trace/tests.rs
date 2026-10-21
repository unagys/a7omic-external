use super::*;

#[test]
fn gameplay_trace_only_records_slow_updates_with_separate_stage_times() {

    let (sender, receiver) = mpsc::sync_channel(1);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(sender);
    let budget = Duration::from_micros(2_083);
    trace.record_gameplay(Instant::now(), [Duration::from_micros(100); 6], budget);
    assert!(receiver.try_recv().is_err());

    let stages = [100, 200, 3_000, 50, 400, 75].map(Duration::from_micros);
    trace.record_gameplay(Instant::now(), stages, budget);
    let record = serde_json::to_value(receiver.try_recv().unwrap()).unwrap();
    assert_eq!(record["kind"], "gameplay");
    assert_eq!(record["motion_us"], 100);
    assert_eq!(record["keys_us"], 200);
    assert_eq!(record["combat_us"], 3_000);
    assert_eq!(record["input_us"], 50);
    assert_eq!(record["universal_us"], 400);
    assert_eq!(record["events_us"], 75);

}

#[test]
fn restarted_trace_stays_beside_the_explicit_file() {

    let explicit = std::env::temp_dir().join("bladeball-dev-trace.jsonl");
    let restarted = trace_restart_path(Some(&explicit), None).unwrap();
    assert_eq!(restarted.parent(), explicit.parent());
    assert_ne!(restarted, explicit);
    assert_eq!(restarted.extension(), Some(std::ffi::OsStr::new("jsonl")));

}

#[test]
fn explicit_trace_restarts_without_overwriting_the_prior_file() {

    let explicit = std::env::temp_dir().join(format!(
        "bladeball-explicit-trace-{}.jsonl",
        uuid::Uuid::new_v4()
    ));
    fs::write(&explicit, "earlier session\n").unwrap();
    let mut trace = AutoParryTrace::open_explicit(&explicit).unwrap();
    assert!(trace.enabled());
    let current = PathBuf::from(trace.status().file.unwrap());
    assert_ne!(current, explicit);
    trace.write("restart", "fixture", Instant::now(), true);
    trace.close();
    assert_eq!(fs::read_to_string(&explicit).unwrap(), "earlier session\n");
    assert!(fs::read_to_string(&current).unwrap().contains("restart"));
    fs::remove_file(explicit).unwrap();
    fs::remove_file(current).unwrap();

}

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

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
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
        last_input_result: Some("fixture-local-player -> fixture-other-player".to_string()),
        pass_generation: 9,
        curve_multiplier: Some(1.2),
        ..Default::default()
    };
    let mut combat = CombatStateDto::default();
    combat.cursor_target = Some(crate::games::bladeball::target::CursorTarget {
        player_address: 22,
        character_address: 33,
        generation: 4,
        name: "fixture-selected-player".to_string(),
        position: None,
        projected: true,
        screen: crate::shared::math::Vec2::default(),
        cursor: crate::shared::math::Vec2::default(),
        view_center: crate::shared::math::Vec2::default(),
        screen_distance: 0.0,
        sampled_at_ms: 1,
    });
    combat.cursor_pair = Some("fixture-local-player->fixture-selected-player".to_string());
    combat.observed_ball_target = Some("fixture-selected-player".to_string());
    combat.preparry_target = Some("fixture-selected-player".to_string());
    combat.kill_pre_parry_victim = Some("fixture-other-player".to_string());
    combat.last_input_result = Some("fixture-selected-player from fixture-parrier".to_string());
    trace.record_combat(Instant::now(), 42, 7, true, false, true, "allowed", &ball, &combat, &[]);
    let mut selected_ball = ball.clone();
    selected_ball.target = Some("fixture-selected-player".to_string());
    trace.record_combat(Instant::now(), 42, 7, true, false, true, "allowed", &selected_ball, &combat, &[]);
    drop(trace);
    let text = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert_eq!(health.written.load(Ordering::Relaxed), 2);
    assert_eq!(health.dropped.load(Ordering::Relaxed), 0);
    assert!(!text.contains("fixture-local-player"));
    assert!(!text.contains("fixture-other-player"));
    assert!(!text.contains("fixture-parrier"));
    assert!(!text.contains("fixture-selected-player"));
    assert!(!text.contains("private-ball-name"));
    assert!(!text.contains("0000000012345678"));
    let records: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["input_gate_reason"], "allowed");
    assert_eq!(records[0]["ball"]["from"], "other");
    assert_eq!(records[0]["ball"]["local_player"], "local");
    assert_eq!(records[0]["ball"]["target"], "other");
    assert_eq!(records[1]["ball"]["target"], "selected");
    assert_eq!(records[0]["combat"]["cursor_target"]["name"], "selected");
    assert_eq!(records[0]["combat"]["cursor_pair"], "local->selected");
    assert_eq!(records[0]["combat"]["observed_ball_target"], "selected");
    assert_eq!(records[0]["combat"]["preparry_target"], "selected");
    assert_eq!(records[0]["combat"]["kill_pre_parry_victim"], "other");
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
fn idle_trace_flushes_its_first_record() {

    let path = std::env::temp_dir().join(format!("parry-idle-{}.jsonl", uuid::Uuid::new_v4()));
    let mut trace = AutoParryTrace::open(&path).unwrap();
    trace.write("start", "fixture", Instant::now(), true);
    let mut visible = false;
    for _ in 0..100 {

        if fs::metadata(&path).unwrap().len() > 0 {

            visible = true;
            break;

        }
        std::thread::sleep(Duration::from_millis(10));

    }
    assert!(visible, "an idle writer must publish the queued record");
    trace.close();
    fs::remove_file(path).unwrap();

}

#[test]
fn reversed_trace_clock_is_explicit_and_existing_files_are_preserved() {

    let (sender, receiver) = mpsc::sync_channel(1);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(sender);
    trace.write("reversed", "reversed", trace.origin - Duration::from_millis(1), true);
    let record = receiver.try_recv().unwrap();
    assert!(record.clock_reversed);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let path = std::env::temp_dir().join(format!(
        "bladeball-trace-preserve-{}-{stamp}.jsonl",
        std::process::id()
    ));
    let file = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
    drop(file);
    fs::write(&path, "preserve this fixture").unwrap();
    assert!(AutoParryTrace::open(&path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "preserve this fixture");
    fs::remove_file(path).unwrap();

}

#[test]
fn rolling_trace_keeps_writing_with_bounded_segments() {

    let directory = std::env::temp_dir().join(format!("bladeball-rolling-trace-{}", uuid::Uuid::new_v4()));
    let limit = 4096;
    let path = rolling_trace_path(&directory, 0);
    let mut trace = AutoParryTrace::open_with_mode(
        &path,
        TraceMode::Rolling { directory: directory.clone(), segment_limit: limit, slots: 2 },
    )
    .unwrap();
    trace.submit(
        Instant::now(),
        TracePayload::Provenance {
            run_id: "fixture".to_string(),
            version: "test".to_string(),
            binary_sha256: None,
            debug: true,
            source_mode: "test",
        },
    );
    for index in 0..200 {
        trace.write("frame", &format!("frame-{index}-{}", "x".repeat(80)), Instant::now(), true);
    }
    let expected = trace.status().submitted;
    trace.close();
    assert_eq!(trace.status().written, expected);
    assert_eq!(trace.status().dropped, 0);
    assert_eq!(trace.status().error, None);
    let current = trace.status().file.unwrap();
    assert!(
        current == rolling_trace_path(&directory, 0).to_string_lossy()
            || current == rolling_trace_path(&directory, 1).to_string_lossy()
    );
    let mut tail_seen = false;
    for slot in 0..2 {

        let text = fs::read_to_string(rolling_trace_path(&directory, slot)).unwrap();
        assert!(text.len() as u64 <= limit);
        assert!(
            text.lines()
                .any(|line| line.contains("\"kind\":\"provenance\""))
        );
        for line in text.lines() {

            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            tail_seen |= record["details"].as_str().is_some_and(|details| details.starts_with("frame-199-"));

        }

    }
    assert!(tail_seen);
    fs::remove_dir_all(directory).unwrap();

}
