use super::*;

#[derive(Default)]
struct CameraInput {
    calls: Vec<&'static str>,
    moves: Vec<(i32, i32)>,
    sent: u32,
    camera_error: bool,
}

impl InputSink for CameraInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let receipt = InputReceipt {
            sequence: 19,
            requested: 2,
            sent: self.sent,
            started_at_ms: 1,
            completed_at_ms: 2,
            completed_at: None,
            dispatch_ms: 1.0,
            permit_us: 0,
            ownership_us: 0,
            send_us: 0,
            partial: self.sent == 1,
        };
        match request {

            InputRequest::Parry { .. } => {

                self.calls.push("parry");
                Ok(InputDispatchReceipt::Parry(receipt))

            }
            InputRequest::MoveMouse { x, y } => {

                self.calls.push("camera");
                if self.camera_error {
                    Err("camera unavailable".to_string())
                } else {

                    self.moves.push((x, y));
                    Ok(InputDispatchReceipt::MouseMoved)

                }

            }
            _ => panic!("unexpected input"),

        }

    }
}

#[test]
fn curve_direction_follows_the_selected_target_in_every_mode() {

    let mut settings = AutoParrySettings::default();
    let mut distances = std::collections::HashSet::new();
    for mode in [CurveMode::Random, CurveMode::Accelerated, CurveMode::Backwards, CurveMode::High] {

        settings.curve_mode = mode;
        for seed in 1..32 {

            let mut left = AutoParryEngine { rng_state: (seed << 40) | 1, ..Default::default() };
            let mut right = AutoParryEngine { rng_state: (seed << 40) | 1, ..Default::default() };
            let left_x = left.curve_delta(&settings, Some(-1)).0;
            assert!(left_x < 0, "mode={mode:?}");
            if mode == CurveMode::Random {
                distances.insert(left_x);
            }
            assert!(right.curve_delta(&settings, Some(1)).0 > 0, "mode={mode:?}");

        }

    }
    assert!(distances.len() >= 3);

}

#[test]
fn curve_preparation_is_bounded_and_primary_is_separate_in_both_modes() {

    for external2_mode in [false, true] {

        let now = Instant::now();
        let mut engine = AutoParryEngine::default();
        engine.pass_generation = 7;
        let mut input = CameraInput { sent: 2, ..Default::default() };
        let activity = FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            external2_mode,
            input_allowed: true,
            ..Default::default()
        };
        let mut telemetry = BallTelemetryDto {
            conservative_tti_ms: Some(400.0),
            preferred_lead_ms: Some(200.0),
            ..Default::default()
        };
        for elapsed in [0, 20, 40, 60, 80, 100, 120, 140] {

            telemetry.conservative_tti_ms = Some(400.0 - elapsed as f32 * 1.35);
            engine.prepare_curve(
                &mut telemetry,
                &AutoParrySettings::default(),
                &mut input,
                Some((1, 1, -1)),
                true,
                now + Duration::from_millis(elapsed),
            );

        }
        let result = engine.dispatch_ready(
            telemetry,
            &AutoParrySettings::default(),
            activity,
            &mut input,
            now + Duration::from_millis(150),
        );
        assert_eq!(input.calls.last(), Some(&"parry"));
        assert!(
            input.calls[..input.calls.len() - 1]
                .iter()
                .all(|call| *call == "camera")
        );
        assert!(input.moves.len() >= 3);
        assert!(
            input
                .moves
                .iter()
                .all(|(x, y)| x.abs() <= 16 && y.abs() <= 16)
        );
        let moved_x = input.moves.iter().map(|(x, _)| x).sum::<i32>();
        assert!((-96..=-65).contains(&moved_x));
        assert_eq!(
            result.auto_curve_result.as_deref(),
            Some("camera_prepared_before_parry")
        );
        assert_eq!(result.auto_curve_delta, Some([moved_x, 0]));
        assert_eq!(result.input_receipt.unwrap().sequence, 19);
        assert_eq!(engine.fired_generation, Some(7));
        let dispatched_at = now + Duration::from_millis(150);
        assert!(engine.take_restore(dispatched_at).is_none());
        engine.pass_phase = PassPhase::OutboundProof;
        assert!(
            engine
                .take_restore(dispatched_at + restore_delay + Duration::from_millis(10))
                .is_none()
        );
        assert!(
            engine
                .take_restore(dispatched_at + restore_delay + Duration::from_millis(20))
                .is_some()
        );

    }

}

#[test]
fn camera_preparation_tracks_the_inbound_deadline() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput::default();
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    for elapsed in [0, 20, 40, 60] {
        engine.prepare_curve(
            &mut telemetry,
            &AutoParrySettings::default(),
            &mut input,
            Some((1, 1, -1)),
            true,
            now + Duration::from_millis(elapsed),
        );
    }
    assert!(input.moves.is_empty());
    telemetry.conservative_tti_ms = Some(330.0);
    engine.prepare_curve(
        &mut telemetry,
        &AutoParrySettings::default(),
        &mut input,
        Some((1, 1, -1)),
        true,
        now + Duration::from_millis(70),
    );
    assert_eq!(input.moves.len(), 1);
    telemetry.conservative_tti_ms = Some(320.0);
    engine.prepare_curve(
        &mut telemetry,
        &AutoParrySettings::default(),
        &mut input,
        Some((2, 1, 1)),
        true,
        now + Duration::from_millis(80),
    );
    assert!(engine.pending_curve.is_none());
    assert!(engine.pending_restore.is_some());

}

#[test]
fn curve_preparation_limits_a_collapsing_impact_estimate() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput::default();
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    for (elapsed, tti) in [(0, 400.0), (10, 300.0), (20, 220.0), (31, 200.0)] {

        telemetry.conservative_tti_ms = Some(tti);
        engine.prepare_curve(
            &mut telemetry,
            &AutoParrySettings::default(),
            &mut input,
            Some((1, 1, 1)),
            true,
            now + Duration::from_millis(elapsed),
        );

    }
    let moved = input.moves.iter().map(|(x, _)| x.abs()).sum::<i32>();
    assert!(moved <= 24, "camera moved {moved} pixels in 31 ms");

}

#[test]
fn camera_failure_cannot_cancel_a_submitted_primary() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput { sent: 2, camera_error: true, ..Default::default() };
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    engine.prepare_curve(&mut telemetry, &AutoParrySettings::default(), &mut input, Some((1, 1, -1)), true, now);
    telemetry.conservative_tti_ms = Some(346.0);
    engine.prepare_curve(
        &mut telemetry,
        &AutoParrySettings::default(),
        &mut input,
        Some((1, 1, -1)),
        true,
        now + Duration::from_millis(40),
    );
    let result = engine.dispatch_ready(
        telemetry,
        &AutoParrySettings::default(),
        FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            input_allowed: true,
            ..Default::default()
        },
        &mut input,
        now + Duration::from_millis(50),
    );
    assert_eq!(input.calls, ["camera", "parry"]);
    assert_eq!(result.decision, "fired");
    assert_eq!(
        result.auto_curve_result.as_deref(),
        Some("camera_skipped_for_parry")
    );
    assert_eq!(result.input_receipt.unwrap().sent, 2);
    assert_eq!(engine.fired_generation, Some(7));
    assert!(engine.take_restore(now + restore_delay).is_none());

}

#[test]
fn aborted_preparation_restores_without_sending_a_parry() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput::default();
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    for elapsed in [0, 30, 60] {

        telemetry.conservative_tti_ms = Some(400.0 - elapsed as f32 * 1.35);
        engine.prepare_curve(
            &mut telemetry,
            &AutoParrySettings::default(),
            &mut input,
            Some((1, 1, -1)),
            true,
            now + Duration::from_millis(elapsed),
        );

    }
    assert!(!input.moves.is_empty());
    engine.prepare_curve(
        &mut telemetry,
        &AutoParrySettings::default(),
        &mut input,
        Some((1, 1, -1)),
        false,
        now + Duration::from_millis(70),
    );
    assert!(engine.pending_curve.is_none());
    assert!(engine.pending_restore.is_some());
    assert_eq!(engine.take_restore(now + Duration::from_millis(70)), None);
    assert!(
        engine
            .take_restore(now + Duration::from_millis(80))
            .is_some()
    );
    assert!(!input.calls.contains(&"parry"));

}

#[test]
fn zero_event_primary_never_moves_camera() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput::default();
    let result = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &AutoParrySettings::default(),
        FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            input_allowed: true,
            ..Default::default()
        },
        &mut input,
        now,
    );
    assert_eq!(input.calls, ["parry"]);
    assert_eq!(result.decision, "input_busy");
    assert_eq!(
        result.auto_curve_result.as_deref(),
        Some("camera_skipped_for_parry")
    );
    assert_eq!(engine.fired_generation, None);

}

#[test]
fn urgent_primary_fires_without_waiting_for_curve_preparation() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput { sent: 2, ..Default::default() };
    let result = engine.dispatch_ready(
        BallTelemetryDto::default(),
        &AutoParrySettings::default(),
        FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            input_allowed: true,
            ..Default::default()
        },
        &mut input,
        now,
    );
    assert_eq!(input.calls, ["parry"]);
    assert_eq!(result.decision, "fired");
    assert_eq!(result.auto_curve_delta, None);
    assert_eq!(
        result.auto_curve_result.as_deref(),
        Some("camera_skipped_for_parry")
    );

}

#[test]
fn camera_restore_eases_across_control_updates() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_phase = PassPhase::OutboundProof;
    engine.pending_restore = Some(PendingRestore {
        at: now,
        generation: engine.pass_generation,
        await_outbound: true,
        started_at: None,
        last_step_at: None,
        x: -180,
        y: 0,
        restored_x: 0,
        restored_y: 0,
    });
    let mut steps = Vec::new();
    for ms in (0..=300).step_by(10) {
        if let Some(step) = engine.take_restore(now + Duration::from_millis(ms)) {
            steps.push(step);
        }
    }
    assert!(steps.len() >= 5);
    assert_eq!(steps.iter().map(|step| step.0).sum::<i32>(), -180);
    assert!(steps.iter().all(|step| step.0.abs() < 180));
    assert!(engine.pending_restore.is_none());

}

#[test]
fn camera_restore_limits_the_midpoint_burst() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_phase = PassPhase::OutboundProof;
    engine.pending_restore = Some(PendingRestore {
        at: now,
        generation: engine.pass_generation,
        await_outbound: false,
        started_at: Some(now),
        last_step_at: None,
        x: -96,
        y: 0,
        restored_x: 0,
        restored_y: 0,
    });
    let moved = [10, 20, 30, 40, 50]
        .into_iter()
        .filter_map(|elapsed| engine.take_restore(now + Duration::from_millis(elapsed)))
        .map(|(x, _)| x.abs())
        .sum::<i32>();
    assert!(moved <= 35, "camera restored {moved} pixels in 50 ms");

}

#[test]
fn camera_restore_waits_for_outbound_evidence_before_easing() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    engine.pass_phase = PassPhase::Committed;
    engine.pending_restore = Some(PendingRestore {
        at: now,
        generation: engine.pass_generation,
        await_outbound: true,
        started_at: None,
        last_step_at: None,
        x: -160,
        y: 0,
        restored_x: 0,
        restored_y: 0,
    });

    assert_eq!(engine.take_restore(now + Duration::from_millis(50)), None);
    engine.pass_phase = PassPhase::OutboundProof;
    assert_eq!(engine.take_restore(now + Duration::from_millis(60)), None);
    assert!(
        engine
            .take_restore(now + Duration::from_millis(70))
            .is_some()
    );

}

#[test]
fn camera_restore_has_a_bounded_fallback_without_outbound_evidence() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    engine.pass_phase = PassPhase::Committed;
    engine.pending_restore = Some(PendingRestore {
        at: now,
        generation: 7,
        await_outbound: true,
        started_at: None,
        last_step_at: None,
        x: -120,
        y: 0,
        restored_x: 0,
        restored_y: 0,
    });

    assert_eq!(
        engine.take_restore(now + restore_max_wait - Duration::from_millis(1)),
        None
    );
    assert_eq!(engine.take_restore(now + restore_max_wait), None);
    assert!(
        engine
            .take_restore(now + restore_max_wait + Duration::from_millis(10))
            .is_some()
    );

}

#[test]
fn unsent_primary_restores_prepared_camera_without_consuming_the_primary() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_generation = 7;
    let mut input = CameraInput::default();
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    engine.prepare_curve(&mut telemetry, &AutoParrySettings::default(), &mut input, Some((1, 1, -1)), true, now);
    telemetry.conservative_tti_ms = Some(346.0);
    engine.prepare_curve(
        &mut telemetry,
        &AutoParrySettings::default(),
        &mut input,
        Some((1, 1, -1)),
        true,
        now + Duration::from_millis(40),
    );
    let result = engine.dispatch_ready(
        telemetry,
        &AutoParrySettings::default(),
        FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            input_allowed: true,
            ..Default::default()
        },
        &mut input,
        now + Duration::from_millis(50),
    );
    assert_eq!(result.decision, "input_busy");
    assert_eq!(result.input_receipt.unwrap().sent, 0);
    assert_eq!(
        result.auto_curve_result.as_deref(),
        Some("camera_prepared_before_parry")
    );
    assert_eq!(engine.fired_generation, None);
    engine.cancel_pending();
    assert!(engine.pending_restore.is_some());
    assert_eq!(engine.take_restore(now + Duration::from_millis(50)), None);
    assert!(
        engine
            .take_restore(now + Duration::from_millis(70))
            .is_some()
    );

}

#[test]
fn failed_restore_step_can_be_retried() {

    let now = Instant::now();
    let mut engine = AutoParryEngine::default();
    engine.pass_phase = PassPhase::OutboundProof;
    engine.pending_restore = Some(PendingRestore {
        at: now,
        generation: engine.pass_generation,
        await_outbound: true,
        started_at: None,
        last_step_at: None,
        x: -120,
        y: 0,
        restored_x: 0,
        restored_y: 0,
    });
    let at = now + Duration::from_millis(40);
    assert!(engine.take_restore(now).is_none());
    let step = engine.take_restore(at).unwrap();
    engine.retry_restore(step.0, step.1, at);
    assert_eq!(engine.take_restore(at), Some(step));

}
