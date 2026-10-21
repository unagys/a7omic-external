use super::*;

#[cfg(test)]
pub(crate) fn class_spam_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    clash_recent: bool,
) -> bool {

    clash_recent
        && ball.local_alive
        && ball.real_ball
        && ball.local_target
        && ball.snapshot_consistent
        && matches!(ball.pass_phase.as_str(), "committed" | "outbound_proof")
        && windows.is_some_and(|(ball_window, target_window)| {
            ball.distance.is_some_and(|distance| distance.is_finite() && distance <= ball_window)
                && closest_player_distance.is_some_and(|distance| distance.is_finite() && distance <= target_window)
        })

}

#[cfg(test)]
pub(crate) fn clash_rescue_ready(
    rescue: ClashRescue,
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    physical_clash: bool,
    now: Instant,
) -> bool {

    clash_rescue_ready_with_tuning(
        rescue,
        ball,
        closest_player_distance,
        physical_clash,
        now,
        &AutoSpamTuningSettings::default(),
    )

}
