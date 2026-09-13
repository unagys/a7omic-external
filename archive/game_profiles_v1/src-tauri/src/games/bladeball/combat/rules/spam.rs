pub(crate) fn auto_spam_windows(
    ball: &BallTelemetryDto,
    settings: &AppSettings,
) -> Option<(f32, f32)> {
    let speed = [
        ball.stable_speed,
        ball.derived_speed,
        ball.speed,
        ball.command_speed,
    ]
    .into_iter()
    .flatten()
    .filter(|value| value.is_finite() && *value >= 0.0)
    .fold(0.0, f32::max);
    let source_window = source_logic::auto_spam_target_check(speed, ball.ping_ms);
    let lower = settings
        .auto_spam
        .min_spam_distance
        .min(settings.auto_spam.max_spam_distance);
    let upper = settings
        .auto_spam
        .min_spam_distance
        .max(settings.auto_spam.max_spam_distance);
    let ball_window = (source_window * 5.0 / settings.auto_spam.min_spam_distance_speed_divisor)
        .clamp(lower, upper)
        * settings.auto_spam.spam_threshold;
    let target_window =
        (source_window * 5.0 / settings.auto_spam.max_speed_divisor).clamp(lower, upper);
    Some((ball_window, target_window))
}

pub(crate) fn source_auto_spam_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    recent_parries: usize,
) -> bool {
    ball.local_alive
        && ball.real_ball
        && ball.local_target
        && ball.snapshot_consistent
        && recent_parries > 1
        && windows.is_some_and(|(ball_window, target_window)| {
            ball.distance
                .is_some_and(|distance| distance.is_finite() && distance <= ball_window)
                && closest_player_distance
                    .is_some_and(|distance| distance.is_finite() && distance <= target_window)
        })
}

pub(crate) fn source_spam_ready(
    source_ready: bool,
    recent_ready: bool,
    external2_mode: bool,
) -> bool {
    source_ready || (external2_mode && recent_ready)
}

pub(crate) fn spatial_clash_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
) -> bool {
    ball.local_target
        && ball.snapshot_consistent
        && windows.is_some_and(|(ball_window, target_window)| {
            ball.distance
                .is_some_and(|distance| distance.is_finite() && distance <= ball_window)
                && closest_player_distance
                    .is_some_and(|distance| distance.is_finite() && distance <= target_window)
        })
}

pub(crate) fn physical_clash_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    physical_clash: bool,
) -> bool {
    closest_player_distance.is_none()
        && physical_clash
        && ball.local_target
        && ball.snapshot_consistent
        && windows.is_some_and(|(ball_window, _)| {
            ball.distance
                .is_some_and(|distance| distance.is_finite() && distance <= ball_window)
        })
}

pub(crate) fn inbound_clash_ready(ball: &BallTelemetryDto) -> bool {
    if !matches!(ball.pass_phase.as_str(), "armed" | "committed") {
        return false;
    }
    let speed = [
        ball.stable_speed,
        ball.derived_speed,
        ball.speed,
        ball.command_speed,
    ]
    .into_iter()
    .flatten()
    .filter(|value| value.is_finite() && *value >= 0.0)
    .fold(0.0, f32::max);
    let minimum_closing = (speed * 0.08).max(12.0);
    ball.closing_speed
        .is_some_and(|closing| closing.is_finite() && closing >= minimum_closing)
        && ball
            .approach_dot
            .is_none_or(|approach| approach.is_finite() && approach > 0.05)
}

#[cfg(test)]
pub(crate) fn clash_signal_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    physical_clash: bool,
) -> bool {
    clash_signal_ready_with_tuning(
        ball,
        closest_player_distance,
        windows,
        physical_clash,
        &AutoSpamTuningSettings::default(),
    )
}

pub(crate) fn clash_signal_ready_with_tuning(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    physical_clash: bool,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    if !ball.local_alive
        || !ball.local_target
        || !ball.snapshot_consistent
        || !inbound_clash_ready(ball)
    {
        return false;
    }
    let Some((ball_window, target_window)) = windows else {
        return false;
    };
    let close_ball = ball
        .distance
        .is_some_and(|distance| distance.is_finite() && distance <= ball_window);
    if !close_ball {
        return false;
    }
    if closest_player_distance.is_none() {
        return physical_clash;
    }
    let close_player = closest_player_distance
        .is_some_and(|distance| distance.is_finite() && distance <= target_window);
    if !close_player {
        return false;
    }
    let speed = [
        ball.stable_speed,
        ball.derived_speed,
        ball.speed,
        ball.command_speed,
    ]
    .into_iter()
    .flatten()
    .filter(|value| value.is_finite() && *value >= 0.0)
    .fold(0.0, f32::max);
    physical_clash || speed >= tuning.clash_confirm_speed
}

pub(crate) fn auto_spam_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    clash_signal: bool,
) -> bool {
    clash_signal
        && inbound_clash_ready(ball)
        && (spatial_clash_ready(ball, closest_player_distance, windows)
            || physical_clash_ready(ball, closest_player_distance, windows, clash_signal))
}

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
            ball.distance
                .is_some_and(|distance| distance.is_finite() && distance <= ball_window)
                && closest_player_distance
                    .is_some_and(|distance| distance.is_finite() && distance <= target_window)
        })
}

pub(crate) fn contact_deadline_with_tuning(
    ball: &BallTelemetryDto,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    ball.swept_contact
        || ball
            .conservative_tti_ms
            .is_some_and(|tti| tti.is_finite() && tti <= 1.0)
        || ball.distance.is_some_and(|distance| {
            distance.is_finite()
                && distance <= tuning.contact_rescue_distance
                && ball.geometry_mode == "target_contact"
        })
}

#[cfg(test)]
pub(crate) fn clash_rescue_seed(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
) -> bool {
    clash_rescue_seed_with_tuning(
        ball,
        closest_player_distance,
        &AutoSpamTuningSettings::default(),
    )
}

pub(crate) fn clash_rescue_seed_with_tuning(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    let close_player = closest_player_distance
        .is_none_or(|distance| distance.is_finite() && distance <= tuning.clash_player_distance);
    if !close_player {
        return false;
    }
    if contact_deadline_with_tuning(ball, tuning) {
        return true;
    }
    let speed = [
        ball.stable_speed,
        ball.derived_speed,
        ball.speed,
        ball.command_speed,
    ]
    .into_iter()
    .flatten()
    .filter(|value| value.is_finite() && *value >= 0.0)
    .fold(0.0, f32::max);
    ball.conservative_tti_ms.is_some_and(|tti| {
        tti.is_finite()
            && (tti <= 20.0
                || (speed >= tuning.clash_minimum_speed && tti <= tuning.clash_maximum_tti_ms))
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

pub(crate) fn clash_rescue_ready_with_tuning(
    rescue: ClashRescue,
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    physical_clash: bool,
    now: Instant,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    let contact_now = ball
        .distance
        .is_some_and(|distance| distance.is_finite() && distance <= tuning.contact_rescue_distance)
        && ball
            .conservative_tti_ms
            .is_some_and(|tti| tti.is_finite() && tti <= 1.0);
    let close_fast_now = closest_player_distance
        .is_some_and(|distance| distance.is_finite() && distance <= tuning.clash_player_distance)
        && ball.conservative_tti_ms.is_some_and(|tti| {
            tti.is_finite() && (0.0..=tuning.clash_maximum_tti_ms).contains(&tti)
        });
    if !rescue.seeded
        || rescue.generation != Some(ball.pass_generation)
        || !physical_clash
        || !ball.local_alive
        || !ball.local_target
        || !ball.snapshot_consistent
        || ball.pass_phase != "committed"
        || (!contact_now && !close_fast_now)
    {
        return false;
    }
    rescue
        .action_at
        .and_then(|action_at| now.checked_duration_since(action_at))
        .is_some_and(|elapsed| {
            elapsed >= Duration::from_millis(u64::from(tuning.contact_rescue_delay_ms))
                && elapsed <= Duration::from_millis(u64::from(tuning.contact_rescue_window_ms))
        })
}
use super::*;
