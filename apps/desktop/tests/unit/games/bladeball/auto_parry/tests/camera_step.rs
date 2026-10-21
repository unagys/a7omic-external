use super::*;

fn curve_engine(now: Instant) -> AutoParryEngine {

    AutoParryEngine {
        pass_generation: 7,
        pending_curve: Some(PendingCurve {
            generation: 7,
            target_player: 11,
            target_generation: 3,
            started_at: now,
            last_step_at: now,
            start_tti_ms: 400.0,
            lead_ms: 200.0,
            progress: 0.0,
            target_x: 100,
            target_y: 0,
            sent_x: 0,
            sent_y: 0,
        }),
        ..Default::default()
    }

}

fn prepare(engine: &mut AutoParryEngine, now: Instant) -> CameraStep {

    engine
        .prepare_curve_step(
            &BallTelemetryDto { conservative_tti_ms: Some(300.0), ..Default::default() },
            &AutoParrySettings::default(),
            Some((11, 3, 1)),
            true,
            now,
        )
        .unwrap()

}

fn restore_engine(now: Instant, x: i32) -> AutoParryEngine {

    AutoParryEngine {
        pass_generation: 7,
        pending_restore: Some(PendingRestore {
            at: now,
            generation: 7,
            await_outbound: false,
            started_at: Some(now),
            last_step_at: Some(now),
            x,
            y: 0,
            restored_x: 0,
            restored_y: 0,
        }),
        ..Default::default()
    }

}

#[test]
fn prepared_curve_does_not_count_unsent_movement_or_advance_its_clock() {

    let now = Instant::now();
    let mut engine = curve_engine(now);
    let before = engine.pending_curve;
    let step = prepare(&mut engine, now + Duration::from_millis(20));
    assert_eq!(step.movement(), (14, 0));
    assert!(engine.pending_curve == before);
    let completed = now + Duration::from_millis(30);
    let mut telemetry = BallTelemetryDto::default();
    assert!(engine.complete_curve_step(&mut telemetry, step, true, completed));
    let curve = engine.pending_curve.unwrap();
    assert_eq!((curve.sent_x, curve.sent_y), step.movement());
    assert_eq!(curve.last_step_at, completed);
    assert_eq!(telemetry.auto_curve_delta, Some([14, 0]));
    assert!(!engine.complete_curve_step(&mut telemetry, step, true, completed));
    assert_eq!(engine.pending_curve.unwrap().sent_x, 14);

}

#[test]
fn prepared_curve_cannot_commit_after_generation_or_target_replacement() {

    let now = Instant::now();
    for replacement in 0..3 {

        let mut engine = curve_engine(now);
        let step = prepare(&mut engine, now + Duration::from_millis(20));
        match replacement {

            0 => engine.pass_generation = 8,
            1 => engine.pending_curve.as_mut().unwrap().target_player = 12,
            _ => engine.pending_curve.as_mut().unwrap().target_generation = 4,

        }
        let before = engine.pending_curve;
        let mut telemetry = BallTelemetryDto::default();
        assert!(!engine.complete_curve_step(&mut telemetry, step, true, now));
        assert!(engine.pending_curve == before);
        assert!(telemetry.auto_curve_delta.is_none());
        assert!(telemetry.auto_curve_result.is_none());

    }

}

#[test]
fn failed_curve_step_restores_only_previously_confirmed_movement() {

    let now = Instant::now();
    let mut engine = curve_engine(now);
    engine.pending_curve.as_mut().unwrap().sent_x = 5;
    let step = prepare(&mut engine, now + Duration::from_millis(20));
    let mut telemetry = BallTelemetryDto::default();
    assert!(engine.complete_curve_step(&mut telemetry, step, false, now));
    assert!(engine.pending_curve.is_none());
    let restore = engine.pending_restore.unwrap();
    assert_eq!((restore.x, restore.y), (-5, 0));
    assert_eq!(telemetry.auto_curve_result.as_deref(), Some("camera_prepare_failed"));

}

#[test]
fn prepared_restore_waits_for_acceptance_and_rejects_duplicate_completion() {

    let now = Instant::now();
    let mut engine = restore_engine(now, -100);
    let before = engine.pending_restore;
    let step = engine.prepare_restore_step(now + Duration::from_millis(20)).unwrap();
    assert!(engine.pending_restore == before);
    assert!(step.movement().0 < 0 && step.movement().0 >= -14);
    assert!(engine.accept_restore_step(step));
    assert_eq!(engine.pending_restore.unwrap().restored_x, step.movement().0);
    let after = engine.pending_restore;
    assert!(!engine.accept_restore_step(step));
    assert!(engine.pending_restore == after);

}

#[test]
fn final_restore_step_is_owned_until_accepted_and_cannot_touch_a_replacement() {

    let now = Instant::now();
    let mut engine = restore_engine(now, -5);
    let step = engine.prepare_restore_step(now + restore_duration).unwrap();
    assert_eq!(step.movement(), (-5, 0));
    assert!(engine.pending_restore.is_some());
    engine.pending_restore.as_mut().unwrap().x = -10;
    let replacement = engine.pending_restore;
    assert!(!engine.accept_restore_step(step));
    assert!(engine.pending_restore == replacement);
    let next = engine.prepare_restore_step(now + restore_duration).unwrap();
    assert_eq!(next.movement(), (-10, 0));
    assert!(engine.accept_restore_step(next));
    assert!(engine.pending_restore.is_none());

}

#[test]
fn legacy_restore_sequence_matches_prepared_steps_and_still_supports_retry() {

    let now = Instant::now();
    let mut legacy = restore_engine(now, -100);
    let mut prepared = restore_engine(now, -100);
    for elapsed in 1..=300 {

        let at = now + Duration::from_millis(elapsed);
        let expected = legacy.take_restore(at);
        let actual = prepared.prepare_restore_step(at).map(|step| {

            assert!(prepared.accept_restore_step(step));
            step.movement()

        });
        assert_eq!(expected, actual);
        assert!(legacy.pending_restore == prepared.pending_restore);
        if elapsed == 50 {
            if let Some((x, y)) = expected {

                legacy.retry_restore(x, y, at);
                prepared.retry_restore(x, y, at);

            }
        }

    }
    assert!(legacy.pending_restore.is_none());

}
