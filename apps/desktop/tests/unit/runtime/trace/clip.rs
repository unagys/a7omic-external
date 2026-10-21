use super::*;

fn combat_record(at_ms: u64, alive: bool) -> TraceRecord {

    TraceRecord {
        schema_version: 1,
        sequence: at_ms,
        at_us: at_ms * 1_000,
        wall_ms: 0,
        clock_reversed: false,
        payload: TracePayload::Combat {
            update_us: 0,
            target_pid: 42,
            settings_revision: 0,
            focused: true,
            menu_focused: false,
            input_allowed: true,
            input_gate_reason: "allowed",
            ball: Box::new(BallTelemetryDto {
                ball_id: Some("first".into()),
                local_alive: alive,
                real_ball: true,
                local_target: true,
                decision: "block_already_active".into(),
                ..Default::default()
            }),
            balls: vec![BallTelemetryDto {
                ball_id: Some("second".into()), real_ball: true, local_target: true, would_fire: true,
                decision: "ready".into(), ..Default::default()
            }],
            combat: Box::new(CombatStateDto::default()),
        },
    }

}

#[test]
fn diagnostic_death_keeps_the_second_ready_ball_and_ignores_alive_flicker() {

    let mut summary = ClipSummary::default();
    for (at_ms, alive) in [(0, true), (250, true), (260, false), (270, true), (300, false), (359, false)] {
        summary.observe(&combat_record(at_ms, alive));
    }
    assert!(summary.deaths.is_empty());
    summary.observe(&combat_record(360, false));
    assert_eq!(summary.deaths.len(), 1);
    assert_eq!(summary.deaths[0]["at_ms"], 300);
    assert_eq!(summary.deaths[0]["suspected_reason"], "another_incoming_ball_was_ready");
    assert_eq!(summary.deaths[0]["other_ready_ball_ids"][0], "second");
    assert_eq!(summary.deaths[0]["last_alive"]["ball"]["decision"], "block_already_active");
    summary.observe(&combat_record(500, false));
    assert_eq!(summary.deaths.len(), 1);
    summary.observe(&combat_record(1_000, true));
    summary.observe(&combat_record(1_250, true));
    summary.observe(&combat_record(1_300, false));
    summary.observe(&combat_record(1_360, false));
    assert_eq!(summary.deaths.len(), 2);

}

#[test]
fn diagnostic_starting_dead_cannot_manufacture_a_death() {

    let mut summary = ClipSummary::default();
    for at_ms in [0, 100, 1_000] {
        summary.observe(&combat_record(at_ms, false));
    }
    assert!(summary.deaths.is_empty());

}

#[test]
fn diagnostic_clip_expires_at_sixty_seconds_and_restores_the_main_trace() {

    let now = Instant::now();
    let (clip_sender, clip_records) = mpsc::sync_channel(8);
    let mut child = AutoParryTrace::default();
    child.sender = Some(clip_sender);
    let (main_sender, main_records) = mpsc::sync_channel(8);
    let mut trace = AutoParryTrace::default();
    trace.sender = Some(main_sender);
    trace.clip = Some(DiagnosticClip {
        pending: None,
        trace: Some(Box::new(child)),
        deadline: Some(now + clip_duration),
        target_pid: 42,
        target_generation: "current".into(),
        closing: false,
        retire_reason: None,
        last_status: AutoParryTraceStatus::default(),
    });
    assert!(!trace.start_clip(42, "current").unwrap());
    trace.write("before", "both writers", now, true);
    assert_eq!(clip_records.try_recv().unwrap().sequence, 1);
    assert_eq!(main_records.try_recv().unwrap().sequence, 1);
    trace.poll_clip(now + clip_duration - Duration::from_micros(1), Some((42, "current")));
    assert!(trace.clip.as_ref().unwrap().enabled());
    trace.poll_clip(now + clip_duration, Some((42, "current")));
    assert!(!trace.clip.as_ref().unwrap().enabled());
    assert!(trace.enabled());
    let finished = serde_json::to_value(clip_records.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
    assert_eq!(finished["state"], "diagnostic_clip_finished");
    assert_eq!(finished["details"], "duration_elapsed");
    trace.write("after", "only the main writer", now + clip_duration, true);
    assert_eq!(main_records.try_recv().unwrap().sequence, 2);
    assert!(clip_records.try_recv().is_err());

}

#[test]
fn diagnostic_clip_retires_when_the_target_generation_changes() {

    let (sender, records) = mpsc::sync_channel(8);
    let mut child = AutoParryTrace::default();
    child.sender = Some(sender);
    let now = Instant::now();
    let mut trace = AutoParryTrace::default();
    trace.clip = Some(DiagnosticClip {
        pending: None,
        trace: Some(Box::new(child)),
        deadline: Some(now + clip_duration),
        target_pid: 42,
        target_generation: "old".into(),
        closing: false,
        retire_reason: None,
        last_status: AutoParryTraceStatus::default(),
    });
    trace.poll_clip(now, Some((42, "new")));
    assert!(!trace.enabled());
    let finished = serde_json::to_value(records.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
    assert_eq!(finished["details"], "target_session_changed");

}

#[test]
fn diagnostic_segments_preserve_earlier_records_and_write_a_death_summary() {

    let directory = std::env::temp_dir().join(format!("diagnostic-clip-{}", uuid::Uuid::new_v4()));
    let path = directory.join("diagnostics.jsonl");
    let mut trace =
        AutoParryTrace::open_with_mode(&path, TraceMode::Clip { directory: directory.clone(), segment_limit: 1 })
            .unwrap();
    let now = trace.origin;
    for at_ms in [0, 250, 300, 360] {

        let record = combat_record(at_ms, at_ms < 300);
        let TracePayload::Combat { ball, balls, combat, .. } = record.payload else {
            unreachable!()
        };
        trace.record_combat(
            now + Duration::from_millis(at_ms),
            42,
            0,
            true,
            false,
            true,
            "allowed",
            &ball,
            &combat,
            &balls,
        );

    }
    trace.write("diagnostic_clip_finished", "duration_elapsed", now + clip_duration, true);
    trace.close();
    assert_eq!(trace.status().dropped, 0);
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("summary.json")).unwrap()).unwrap();
    assert_eq!(summary["complete"], true);
    assert_eq!(summary["summary"]["deaths"].as_array().unwrap().len(), 1);
    let files: Vec<_> = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path()).collect();
    let lines: Vec<_> = files
        .iter()
        .filter(|file| file.extension().is_some_and(|value| value == "jsonl"))
        .flat_map(|file| fs::read_to_string(file).unwrap().lines().map(str::to_string).collect::<Vec<_>>())
        .collect();
    assert_eq!(lines.len(), 5);
    assert!(lines.iter().all(|line| !line.contains("\"first\"") && !line.contains("\"second\"")));
    for file in files {
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(directory).unwrap();

}
