use super::*;

fn ball() -> BallTelemetryDto {
    BallTelemetryDto {
        ball_id: Some("fixture-ball".to_string()),
        ball_name: Some("TrainingBall".to_string()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        pass_generation: 1,
        command_speed: Some(200.0),
        distance: Some(10.0),
        approach_dot: Some(1.0),
        ..Default::default()
    }
}

#[test]
fn returning_passes_on_the_same_ball_enter_and_leave_the_spam_window() {
    let now = Instant::now();
    let mut state = SourceSpamState::default();
    let settings = AutoSpamSettings {
        spam_threshold: 2.0,
        ..Default::default()
    };
    let mut ball = ball();
    let first = state.evaluate(0x500, &ball, Some(10.0), &settings, false, now);
    assert_eq!(first.targeted_ball_counter, 1);
    assert!(!first.ready);
    let duplicate = state.evaluate(
        0x500,
        &ball,
        Some(10.0),
        &settings,
        false,
        now + Duration::from_millis(100),
    );
    assert_eq!(duplicate.targeted_ball_counter, 1);
    ball.pass_generation = 2;
    let returned = state.evaluate(
        0x500,
        &ball,
        Some(10.0),
        &settings,
        false,
        now + Duration::from_millis(150),
    );
    assert_eq!(returned.targeted_ball_counter, 2);
    assert!(returned.ready);
    let partial = state.evaluate(
        0x500,
        &ball,
        Some(10.0),
        &settings,
        false,
        now + Duration::from_millis(500),
    );
    assert_eq!(partial.targeted_ball_counter, 1);
    let expired = state.evaluate(
        0x500,
        &ball,
        Some(10.0),
        &settings,
        false,
        now + Duration::from_secs(10),
    );
    assert_eq!(expired.targeted_ball_counter, 0);
    assert!(!expired.ready);
}

#[test]
fn invalid_or_other_targets_do_not_add_passes() {
    let now = Instant::now();
    for case in 0..6 {
        let mut state = SourceSpamState::default();
        let mut invalid = ball();
        match case {
            0 => invalid.real_ball = false,
            1 => invalid.snapshot_consistent = false,
            2 => invalid.local_target = false,
            3 => invalid.local_alive = false,
            4 => invalid.ball_id = None,
            _ => invalid.pass_generation = 0,
        }
        state.update_counter(0x500, &invalid, now);
        assert!(state.recent_passes.is_empty(), "invalid case {case}");
        state.update_counter(0x500, &ball(), now + Duration::from_millis(1));
        assert_eq!(state.recent_passes.len(), 1);
        state.update_counter(0x500, &invalid, now + Duration::from_secs(2));
        assert!(state.recent_passes.is_empty());
    }
}

#[test]
fn a_new_ball_or_workspace_cannot_inherit_a_clash_count() {
    let now = Instant::now();
    let mut state = SourceSpamState::default();
    let mut ball = ball();
    state.update_counter(0x500, &ball, now);
    ball.pass_generation += 1;
    state.update_counter(0x500, &ball, now);
    assert_eq!(state.recent_passes.len(), 2);
    ball.ball_id = Some("next-ball".to_string());
    state.update_counter(0x500, &ball, now);
    assert_eq!(state.recent_passes.len(), 1);
    ball.pass_generation += 1;
    state.update_counter(0x500, &ball, now);
    state.update_counter(0x600, &ball, now);
    assert_eq!(state.recent_passes.len(), 1);
    state.update_counter(0, &ball, now);
    assert!(state.recent_passes.is_empty());
}

#[test]
fn verified_real_balls_do_not_need_a_literal_display_name() {
    let now = Instant::now();
    let mut state = SourceSpamState::default();
    let mut ball = ball();
    let settings = AutoSpamSettings {
        spam_threshold: 1.0,
        ..Default::default()
    };
    assert!(
        state
            .evaluate(0x500, &ball, Some(10.0), &settings, false, now)
            .ready
    );
    ball.real_ball = false;
    ball.ball_name = Some("RealBall".to_string());
    let rejected = state.evaluate(0x500, &ball, Some(10.0), &settings, false, now);
    assert!(!rejected.ready);
    assert_eq!(rejected.reason, "no_real_ball");
}
