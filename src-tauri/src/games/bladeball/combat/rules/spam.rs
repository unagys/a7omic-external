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
    let upper = settings.auto_spam.max_spam_distance;
    let ball_window = ((source_window * 5.0 / settings.auto_spam.min_spam_distance_speed_divisor)
        .clamp(lower, upper)
        * settings.auto_spam.spam_threshold)
        .min(upper);
    let target_window =
        (source_window * 5.0 / settings.auto_spam.max_speed_divisor).clamp(lower, upper);
    Some((ball_window, target_window))
}

pub(crate) fn auto_spam_distance_ready(
    ball: &BallTelemetryDto,
    player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
) -> bool {
    windows.is_some_and(|(ball_window, target_window)| {
        ball.distance
            .is_some_and(|distance| distance.is_finite() && (0.0..=ball_window).contains(&distance))
            && player_distance.is_some_and(|distance| {
                distance.is_finite() && (0.0..=target_window).contains(&distance)
            })
    })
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

pub(crate) fn cooldown_clash_return_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    recent_parries: usize,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    let prior_input = recent_parries > 0
        || ball.input_receipt.is_some_and(|receipt| {
            receipt.sent > 0 && ball.action_sequence == Some(receipt.sequence)
        });
    if !ball.block_cooldown_known
        || !ball.block_cooldown_active
        || ball.cooldown_rescue_available
        || ball.pulse_active
        || !prior_input
        || !auto_spam_can_own_with_cooldown(true, true, true, ball)
        || !inbound_clash_ready(ball)
        || !spatial_clash_ready(ball, closest_player_distance, windows)
    {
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
    let imminent = ball
        .conservative_tti_ms
        .or(ball.time_to_impact_ms)
        .is_some()
        && [ball.conservative_tti_ms, ball.time_to_impact_ms]
            .into_iter()
            .flatten()
            .all(|time| time.is_finite() && time >= 0.0 && time <= tuning.clash_maximum_tti_ms);
    speed >= tuning.clash_minimum_speed && imminent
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
    let command_ready = if !ball.command_velocity_valid {
        true
    } else if let (Some(relative), Some(command)) = (ball.relative_position, ball.command_velocity)
    {
        let relative_length =
            (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let command_speed =
            (command.x * command.x + command.y * command.y + command.z * command.z).sqrt();
        let command_closing = if relative_length > f32::EPSILON {
            -(relative.x * command.x + relative.y * command.y + relative.z * command.z)
                / relative_length
        } else {
            f32::NEG_INFINITY
        };
        let outbound_limit = (command_speed * 0.08).max(12.0);
        let trusted_physical_return = ball.reported_velocity_trusted
            && ball
                .closing_speed
                .is_some_and(|closing| closing.is_finite() && closing >= (speed * 0.65).max(40.0));
        relative_length.is_finite()
            && command_speed.is_finite()
            && command_closing.is_finite()
            && (command_closing >= -outbound_limit || trusted_physical_return)
    } else {
        false
    };
    command_ready
        && ball
            .closing_speed
            .is_some_and(|closing| closing.is_finite() && closing >= minimum_closing)
        && ball
            .approach_dot
            .is_none_or(|approach| approach.is_finite() && approach > 0.05)
}

pub(crate) fn terminal_spam_ready(
    ball: &BallTelemetryDto,
    now: Instant,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    let Some(receipt) = ball.input_receipt else {
        return false;
    };
    let input_grace_elapsed = receipt.sent > 0
        && ball.action_sequence == Some(receipt.sequence)
        && receipt
            .completed_at
            .and_then(|completed| now.checked_duration_since(completed))
            .is_some_and(|elapsed| {
                elapsed >= Duration::from_millis(u64::from(tuning.post_parry_grace_ms))
            });
    let origin_still_inbound = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_some_and(|(from, local)| from != local);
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
    let closing_reference = ball
        .command_speed
        .filter(|value| value.is_finite() && *value >= 0.0)
        .or(ball
            .speed
            .filter(|value| value.is_finite() && *value >= 0.0))
        .unwrap_or(speed);
    let strongly_inbound = ball.closing_speed.is_some_and(|closing| {
        closing.is_finite() && closing >= (closing_reference * 0.65).max(40.0)
    }) && ball
        .approach_dot
        .is_some_and(|approach| approach.is_finite() && approach >= 0.7)
        && (ball.reported_velocity_valid || ball.command_velocity_valid);
    let imminent = ball
        .conservative_tti_ms
        .or(ball.time_to_impact_ms)
        .is_some()
        && [ball.conservative_tti_ms, ball.time_to_impact_ms]
            .into_iter()
            .flatten()
            .all(|time| time.is_finite() && time >= 0.0 && time <= tuning.clash_maximum_tti_ms);
    let terminal_window = (speed >= tuning.clash_minimum_speed && imminent)
        || contact_deadline_with_tuning(ball, tuning);

    ball.local_alive
        && ball.real_ball
        && ball.local_target
        && ball.snapshot_consistent
        && !ball.pulse_active
        && !ball.cooldown_rescue_available
        && matches!(ball.pass_phase.as_str(), "committed" | "outbound_proof")
        && input_grace_elapsed
        && origin_still_inbound
        && strongly_inbound
        && terminal_window
}

pub(crate) fn outbound_overlap_ready(
    ball: &BallTelemetryDto,
    closest_player_distance: Option<f32>,
    windows: Option<(f32, f32)>,
    recent_parries: usize,
    tuning: &AutoSpamTuningSettings,
) -> bool {
    let acknowledged_outbound =
        ball.pass_phase == "outbound_proof" && ball.input_ack_state == "input_acknowledged";
    let proven_target_departure = ball.pass_phase == "outbound_proof"
        && ball.outbound_motion_seen
        && !ball.local_target
        && ball
            .from
            .as_deref()
            .zip(ball.local_player.as_deref())
            .is_some_and(|(from, local)| from == local)
        && matches!(
            ball.input_ack_state.as_str(),
            "input_unconfirmed"
                | "input_retry_fired"
                | "input_acknowledged"
                | "input_recovery_cancelled"
        );
    if !ball.local_alive
        || !ball.real_ball
        || !ball.snapshot_consistent
        || (!acknowledged_outbound && !proven_target_departure)
        || !ball.block_cooldown_known
        || ball.block_cooldown_active
        || ball.pulse_active
        || recent_parries <= 1
    {
        return false;
    }
    let Some((ball_window, target_window)) = windows else {
        return false;
    };
    let Some(relative) = ball.relative_position else {
        return false;
    };
    let Some(command) = ball
        .command_velocity
        .filter(|_| ball.command_velocity_valid)
    else {
        return false;
    };
    let relative_length =
        (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
    let command_speed =
        (command.x * command.x + command.y * command.y + command.z * command.z).sqrt();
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
    let urgent_return = ball
        .conservative_tti_ms
        .or(ball.time_to_impact_ms)
        .is_some_and(|tti| tti.is_finite() && (0.0..=tuning.clash_maximum_tti_ms).contains(&tti));
    let close_player = closest_player_distance
        .is_some_and(|distance| distance.is_finite() && distance <= target_window);
    let close_contact = relative_length <= ball_window.min(tuning.contact_rescue_distance);
    if !relative_length.is_finite()
        || relative_length <= f32::EPSILON
        || !command_speed.is_finite()
        || command_speed < 5.0
        || (speed < tuning.clash_confirm_speed && !urgent_return)
    {
        return false;
    }
    let command_closing =
        -(relative.x * command.x + relative.y * command.y + relative.z * command.z)
            / relative_length;
    let outbound_limit = (command_speed * 0.08).max(12.0);
    let smoothed_inbound = ball
        .approach_dot
        .is_some_and(|approach| approach.is_finite() && approach >= 0.7)
        && ball.closing_speed.is_some_and(|closing| {
            closing.is_finite() && closing >= (command_speed * 0.65).max(40.0)
        });
    let direct_inbound = if urgent_return && ball.swept_contact && ball.reported_velocity_valid {
        ball.observed_ball_velocity
            .zip(ball.player_velocity)
            .is_some_and(|(observed, player)| {
                let x = observed.x - player.x;
                let y = observed.y - player.y;
                let z = observed.z - player.z;
                let physical_speed = (x * x + y * y + z * z).sqrt();
                let physical_closing =
                    -(relative.x * x + relative.y * y + relative.z * z) / relative_length;
                physical_speed.is_finite()
                    && physical_speed >= 5.0
                    && physical_closing.is_finite()
                    && physical_closing >= (physical_speed * 0.65).max(40.0)
            })
    } else {
        false
    };
    command_closing <= -outbound_limit
        && (smoothed_inbound || direct_inbound)
        && close_contact
        && close_player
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
