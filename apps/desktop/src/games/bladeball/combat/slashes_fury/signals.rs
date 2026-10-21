use super::*;

pub(super) fn slashes_fury_selected(ball: &BallTelemetryDto) -> bool {

    ball.ability_takeover_name
        .as_deref()
        .map(normalize_ability_name)
        .is_some_and(|name| name == "slashesoffury")

}

pub(super) fn slashes_fury_armed(ball: &BallTelemetryDto) -> bool {

    ball.ability_takeover_active
        && ball.ability_takeover_policy == "ball_control"
        && slashes_fury_selected(ball)
        && ball.snapshot_consistent
        && ball.ball_id.is_some()

}

pub(super) fn slashes_fury_counter_active(ball: &BallTelemetryDto) -> bool {

    ball.slashes_fury_counter.is_some_and(|counter| counter < 35) && ball.real_ball && ball.ball_id.is_some()

}

pub(in crate::games::bladeball::combat) fn slashes_fury_input_valid(ball: &BallTelemetryDto) -> bool {

    ball.real_ball
        && ball.ball_id.is_some()
        && ball.slashes_fury_counter.is_none_or(|counter| counter < slashes_fury_terminal_count)
        && (ball.snapshot_consistent || ball.slashes_fury_triggered || slashes_fury_counter_active(ball))

}

pub(super) fn slashes_fury_session_present(ball: &BallTelemetryDto) -> bool {

    ball.slashes_fury_triggered
        || slashes_fury_counter_active(ball)
        || (slashes_fury_selected(ball) && (ball.ability_takeover_active || slashes_fury_caught(ball)))

}

pub(super) fn slashes_fury_confirmed(ball: &BallTelemetryDto) -> bool {

    // a pre-catch curve turn cannot end an observed local ability activation.
    slashes_fury_candidate(ball)
        && ball.ability_takeover_active
        && matches!(
            ball.ability_takeover_reason.as_str(),
            "ability_trigger_confirmed" | "ability_outbound_observed"
        )
        && ball.ability_cooldown_component.is_some_and(|value| value.is_finite() && value < 0.5)

}

pub(super) fn slashes_fury_candidate(ball: &BallTelemetryDto) -> bool {

    ball.ability_takeover_policy == "ball_control"
        && slashes_fury_selected(ball)
        && ball.snapshot_consistent
        && ball.ball_id.is_some()

}

pub(super) fn slashes_fury_caught(ball: &BallTelemetryDto) -> bool {

    ball.snapshot_consistent
        && ball
            .distance
            .is_some_and(|distance| distance.is_finite() && distance <= slashes_fury_catch_distance)
        && slashes_fury_relative_speed(ball).is_some_and(|speed| speed.is_finite() && speed <= slashes_fury_catch_speed)

}

pub(super) fn slashes_fury_released(ball: &BallTelemetryDto) -> bool {

    let local_departure = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_some_and(|(from, local)| from == local && !ball.local_target);
    let ball_speed = slashes_fury_ball_speed(ball);
    let measured_departure = slashes_fury_outward(ball)
        && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed <= -slashes_fury_release_speed);
    if slashes_fury_counter_active(ball) && !local_departure && !measured_departure {
        return false;
    }
    let physical_departure = ball_speed.is_some_and(|speed| speed >= slashes_fury_release_speed)
        && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed <= -slashes_fury_release_speed);
    let separated = ball
        .distance
        .is_some_and(|distance| distance.is_finite() && distance >= slashes_fury_release_distance)
        && ball_speed.is_some_and(|speed| speed.is_finite() && speed >= slashes_fury_release_speed)
        && (!ball.local_target || ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed < 0.0));
    local_departure || measured_departure || physical_departure || separated

}

pub(super) fn slashes_fury_departed(ball: &BallTelemetryDto) -> bool {

    let local_departure = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_some_and(|(from, local)| from == local && !ball.local_target);
    let physical_departure = finite_distance(ball)
        .is_some_and(|distance| distance >= slashes_fury_handoff_departure_distance)
        && !ball.local_target
        && slashes_fury_ball_speed(ball).is_some_and(|speed| speed >= slashes_fury_release_speed);
    local_departure || physical_departure

}

pub(super) fn slashes_fury_outward(ball: &BallTelemetryDto) -> bool {

    if !ball.snapshot_consistent {
        return false;
    }
    let Some((position, (velocity, player))) =
        ball.relative_position.zip(ball.observed_ball_velocity.zip(ball.player_velocity))
    else {
        return false;
    };
    let distance = (position.x * position.x + position.y * position.y + position.z * position.z).sqrt();
    let world_radial = (position.x * velocity.x + position.y * velocity.y + position.z * velocity.z) / distance;
    let relative_radial = (position.x * (velocity.x - player.x)
        + position.y * (velocity.y - player.y)
        + position.z * (velocity.z - player.z))
        / distance;
    // walking away from a caught ball is not a release.
    distance.is_finite()
        && distance > 0.0
        && world_radial.is_finite()
        && world_radial > slashes_fury_release_speed
        && relative_radial.is_finite()
        && relative_radial > slashes_fury_release_speed

}

pub(super) fn slashes_fury_returned(ball: &BallTelemetryDto) -> bool {

    // command closing can flip before the released ball physically turns.
    let physical_inbound = ball
        .relative_position
        .zip(ball.observed_ball_velocity.zip(ball.player_velocity))
        .is_some_and(|(position, (velocity, player))| {

            let distance = (position.x * position.x + position.y * position.y + position.z * position.z).sqrt();
            let closing = -(position.x * (velocity.x - player.x)
                + position.y * (velocity.y - player.y)
                + position.z * (velocity.z - player.z))
                / distance;
            let world_closing =
                -(position.x * velocity.x + position.y * velocity.y + position.z * velocity.z) / distance;
            let relative_speed =
                ((velocity.x - player.x).powi(2) + (velocity.y - player.y).powi(2) + (velocity.z - player.z).powi(2))
                    .sqrt();
            distance.is_finite()
                && distance > 0.0
                && closing.is_finite()
                && relative_speed.is_finite()
                && world_closing > slashes_fury_release_speed
                && closing > slashes_fury_release_speed
                && closing >= relative_speed * 0.35

        });
    let different_origin =
        ball.from.as_deref().zip(ball.local_player.as_deref()).is_none_or(|(from, local)| from != local);
    let inbound_phase = matches!(ball.pass_phase.as_str(), "armed" | "committed")
        || ball.conservative_tti_ms.is_some_and(|tti| tti.is_finite() && tti >= 0.0);
    ball.snapshot_consistent
        && physical_inbound
        && ball.local_target
        && different_origin
        && inbound_phase
        && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > slashes_fury_release_speed)

}

pub(super) fn finite_distance(ball: &BallTelemetryDto) -> Option<f32> {

    ball.distance.filter(|distance| distance.is_finite())

}

pub(super) fn slashes_fury_relative_speed(ball: &BallTelemetryDto) -> Option<f32> {

    slashes_fury_measured_relative_speed(ball).or(ball.speed.filter(|speed| speed.is_finite()))

}

pub(super) fn slashes_fury_measured_relative_speed(ball: &BallTelemetryDto) -> Option<f32> {

    ball.observed_ball_velocity
        .zip(ball.player_velocity)
        .or_else(|| ball.dribble_position_velocity.zip(ball.dribble_local_velocity))
        .map(|(ball_velocity, player_velocity)| {

            let x = ball_velocity.x - player_velocity.x;
            let y = ball_velocity.y - player_velocity.y;
            let z = ball_velocity.z - player_velocity.z;
            (x * x + y * y + z * z).sqrt()

        })
        .filter(|speed| speed.is_finite())

}

pub(super) fn slashes_fury_ball_speed(ball: &BallTelemetryDto) -> Option<f32> {

    ball.observed_ball_velocity
        .or(ball.dribble_position_velocity)
        .map(|velocity| (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt())
        .filter(|speed| speed.is_finite())

}

pub(super) fn normalize_ability_name(name: &str) -> String {

    name.chars().filter(|value| value.is_ascii_alphanumeric()).flat_map(char::to_lowercase).collect()

}
