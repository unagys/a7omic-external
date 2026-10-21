use super::*;

fn threat(tti: f32, lead: f32) -> BallTelemetryDto {

    BallTelemetryDto {
        real_ball: true,
        snapshot_consistent: true,
        local_target: true,
        target: Some("local".into()),
        conservative_tti_ms: Some(tti),
        send_deadline_ms: Some(lead),
        ..Default::default()
    }

}

#[test]
fn the_earliest_send_deadline_wins_between_eligible_balls() {

    assert!(prefer_ball(&threat(170.0, 150.0), true, &threat(150.0, 100.0), true));
    assert!(!prefer_ball(&threat(150.0, 100.0), true, &threat(170.0, 150.0), true));

}

#[test]
fn a_curve_hold_on_one_ball_does_not_hide_an_eligible_ball() {

    let mut held = threat(10.0, 100.0);
    held.curve_hold = Some(true);
    assert!(prefer_ball(&threat(80.0, 100.0), true, &held, false));

}

#[test]
fn invalid_or_other_target_balls_cannot_hide_a_local_threat() {

    let local = threat(150.0, 100.0);
    let mut invalid = threat(1.0, 100.0);
    invalid.snapshot_consistent = false;
    assert!(!prefer_ball(&invalid, true, &local, false));
    invalid.snapshot_consistent = true;
    invalid.local_target = false;
    assert!(!prefer_ball(&invalid, false, &local, false));

}

#[test]
fn missing_or_invalid_timing_cannot_replace_finite_timing() {

    let mut invalid = threat(f32::NAN, f32::INFINITY);
    invalid.physical_tti_ms = Some(50.0);
    assert!(!prefer_ball(&invalid, false, &threat(20.0, 0.0), false));
    invalid.physical_tti_ms = None;
    assert!(!prefer_ball(&invalid, false, &threat(20.0, 0.0), false));

}

#[test]
fn a_recorded_primary_does_not_wait_behind_an_early_retry() {

    let capture: serde_json::Value = serde_json::from_str(include_str!("competing_inputs.json")).unwrap();
    let mut retry: BallTelemetryDto = serde_json::from_value(capture["retry"].clone()).unwrap();
    let mut primary: BallTelemetryDto = serde_json::from_value(capture["primary"].clone()).unwrap();
    for parrying in [Some(false), None, Some(true)] {

        retry.block_input_active = parrying;
        primary.block_input_active = parrying;
        assert!(prefer_ball(&primary, true, &retry, true), "the unsent ball needs the free input slot: {parrying:?}");
        assert!(!prefer_ball(&retry, true, &primary, true));
        assert!(!prefer_ball(&primary, false, &retry, true), "a held primary cannot hide an eligible retry");

    }
    retry.distance = Some(12.0);
    retry.relative_position = retry.relative_position.map(|relative| scale(relative, 12.0 / length(relative)));
    assert!(prefer_ball(&retry, true, &primary, true), "a physically due retry keeps its deadline priority");
    assert!(!prefer_ball(&primary, true, &retry, true));

}

#[test]
fn equal_threats_do_not_force_a_selection_change() {

    assert!(!prefer_ball(&threat(100.0, 100.0), true, &threat(100.0, 100.0), true));

}
