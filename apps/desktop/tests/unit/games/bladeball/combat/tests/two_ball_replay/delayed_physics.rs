use super::*;

#[derive(Deserialize)]
struct RecordedInput {
    id: usize,
    telemetry: BallTelemetryDto,
}

#[derive(Deserialize)]
struct HistoryFrame {
    #[serde(flatten)]
    frame: Frame,
    inputs: Vec<RecordedInput>,
}

#[test]
fn recorded_second_ball_accounts_for_its_delayed_physical_turns() {

    let (compensated, latest_primary) = replay(true);
    let (uncompensated, _) = replay(false);
    assert!(compensated.is_some_and(|(at, delay)| at <= latest_primary
        && delay.is_some_and(|delay| (80.0..=180.0).contains(&delay))),
        "the same ball's recorded turn delay must reach its primary before the final 120 ms: {compensated:?}");
    assert!(uncompensated.is_some_and(|(at, delay)| at > latest_primary && delay.is_none()),
        "without calibration the recorded primary still enters the final 120 ms: {uncompensated:?}");

}

fn replay(compensation: bool) -> (Option<(u64, Option<f32>)>, u64) {

    let capture: Capture = serde_json::from_str(include_str!("../delayed_physics.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine, calls) = fixture(now);
    let return_us = capture.return_us.unwrap();
    let latest_primary = capture.early_until_us.unwrap();
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        auto_parry: capture.settings,
        ..Default::default()
    };
    settings.auto_parry.randomized_accuracy_min = capture.sampled_accuracy.unwrap();
    settings.auto_parry.randomized_accuracy_max = capture.sampled_accuracy.unwrap();
    let history: Vec<HistoryFrame> = serde_json::from_value(
        serde_json::from_str::<serde_json::Value>(include_str!("../delayed_physics.json")).unwrap()["frames"].clone(),
    )
    .unwrap();
    let mut first = None;
    let mut cleared = false;
    let mut trace = Vec::new();
    for HistoryFrame { frame, inputs } in history {

        let at = now + Duration::from_micros(frame.at_us);
        engine.auto_parry.humanizer_rng_state = capture.humanizer_seed.unwrap();
        let players = apply_frame(&process, &mut engine, &frame, at);
        if !compensation && frame.at_us >= return_us && !cleared {

            let previous = engine.auto_parry.tracked_ball.unwrap();
            engine.auto_parry.sync_ball(0x17000, at);
            engine.auto_parry.command.reset();
            engine.auto_parry.sync_ball(previous, at);
            cleared = true;

        }
        let activity = CombatActivity {
            auto_parry: frame.at_us >= return_us,
            humanizer: true,
            ..Default::default()
        };
        let before = calls.lock().unwrap().external2_single;
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                frame.ping_ms,
                frame.game_fps,
                &settings,
                activity,
                CombatGuards::default(),
                &players,
                frame.closest,
                true,
                4.0,
                at,
            )
            .unwrap();
        let submitted = calls.lock().unwrap().external2_single - before;
        if frame.at_us < return_us {

            // only recorded positive native receipts own the calibration history.
            let previous = engine.auto_parry.tracked_ball.unwrap();
            for RecordedInput { id, mut telemetry } in inputs {

                let address = 0x7000 + id * 0x10000;
                let mut receipt = telemetry.input_receipt.unwrap();
                assert!(receipt.sent > 0 && receipt.sent == receipt.requested && !receipt.partial);
                receipt.completed_at = Some(at);
                telemetry.deadline_retry = telemetry.input_ack_state == "input_retry_fired";
                telemetry.deadline_forced |= telemetry.deadline_retry;
                let auto = &mut engine.auto_parry;
                auto.sync_ball(address, at);
                auto.record_dispatch(telemetry, Ok(receipt), at, true);
                auto.last_dispatch_at = Some(at);
                auto.last_primary_ball = Some(address);

            }
            engine.auto_parry.sync_ball(previous, at);

        }
        if submitted > 0
            && frame.at_us >= return_us
            && result.ball.ball_id.as_deref() == Some("0000000000017000")
            && first.is_none()
        {

            first = Some((frame.at_us, result.ball.source_age_compensation_ms));
            assert_eq!(result.combat.primary_ledger_state, "submitted");

        }
        if std::env::var_os("FATOMIC_TEST_DELAYED_PHYSICS_TRACE").is_some() {
            trace.push(serde_json::json!({"at_us": frame.at_us, "submitted": submitted,
                "ball": result.ball, "balls": engine.diagnostic_balls()}));
        }

    }
    if let Some(path) = std::env::var_os("FATOMIC_TEST_DELAYED_PHYSICS_TRACE") {

        let path = std::path::PathBuf::from(path);
        let path = if compensation {
            path
        } else {
            path.with_extension("baseline.json")
        };
        std::fs::write(path, serde_json::to_vec(&trace).unwrap()).unwrap();

    }
    (first, latest_primary)

}
