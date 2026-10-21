use crate::games::bladeball::auto_parry::{BallTelemetryDto, timing};
use crate::settings::AssistSettings;

use super::{Cue, Scope};

#[derive(Default)]
pub(super) struct PassWatch {
    scope: Option<(Scope, String)>,
    departed: bool,
    generation: u64,
}

impl PassWatch {
    pub(super) fn observe(&mut self, scope: Scope, ball: &BallTelemetryDto) -> u64 {

        if scope.0 == 0
            || scope.1 == 0
            || !ball.local_alive
            || !ball.real_ball
            || !ball.snapshot_consistent
            || !ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
        {
            return self.generation;
        }

        let Some(id) = &ball.ball_id else {
            return self.generation;
        };

        if self.scope.as_ref().is_none_or(|(current, ball)| *current != scope || ball != id) {

            self.scope = Some((scope, id.clone()));
            self.generation = self.generation.wrapping_add(1).max(1);
            self.departed = false;

        }

        let other = !ball.local_target && ball.target.as_deref().is_some_and(|target| !target.is_empty());
        let outward = ball
            .relative_position
            .zip(ball.observed_ball_velocity.zip(ball.velocity))
            .filter(|_| {
                ball.reported_velocity_valid
                    && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
            })
            .is_some_and(|(relative, (observed, reported))| {

                let player = ball.player_velocity.unwrap_or_default();
                let distance = relative.distance(Default::default());
                distance.is_finite()
                    && distance > 0.0
                    && [observed, reported].into_iter().all(|velocity| {

                        let radial = (relative.x * (velocity.x - player.x)
                            + relative.y * (velocity.y - player.y)
                            + relative.z * (velocity.z - player.z))
                            / distance;
                        radial.is_finite() && radial > 5.0

                    })

            });

        if other || outward {
            self.departed = true;
        } else if self.departed
            && ball.local_target
            && !ball.predictive_return
            && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
            && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
        {

            self.generation = self.generation.wrapping_add(1).max(1);
            self.departed = false;

        }

        self.generation

    }
}

pub(super) fn input_clear(ability_key: u16, parry_key: u16, manual_down: bool) -> bool {

    ability_key != 0 && ability_key != parry_key && !manual_down

}

pub(super) fn decision(
    ball: &BallTelemetryDto,
    settings: &AssistSettings,
    ready: Option<bool>,
    frame_ms: f32,
) -> (Cue, Option<u16>, &'static str) {

    if !ball.local_alive || (!ball.local_target && ball.target.as_deref().is_some_and(|target| !target.is_empty())) {
        return (Cue::Idle, None, "not_targeted");
    }
    if !frame_ms.is_finite() || frame_ms <= 0.0 {
        return (Cue::Unknown, None, "display_unknown");
    }

    let valid = ball.real_ball
        && ball.local_target
        && !ball.predictive_return
        && ball.snapshot_consistent
        && ball.observation_age_ms.is_some_and(|age| age.is_finite() && (0.0..=50.0).contains(&age))
        && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
        && !ball.curve_rejected
        && ball.curve_hold != Some(true)
        && ball.physical_turn_hold != Some(true)
        && ball.timing_candidate == Some(true)
        && ball.block_cooldown_known;
    let Some((tti, deadline)) = ball
        .conservative_tti_ms
        .zip(ball.send_deadline_ms)
        .filter(|(tti, deadline)| tti.is_finite() && *tti >= 0.0 && deadline.is_finite() && *deadline >= 0.0)
    else {
        return (Cue::Unknown, None, "timing_unknown");
    };
    if !valid {
        return (Cue::Unknown, None, "observation_unknown");
    }

    if settings.cooldown_protection && (ready.is_none() || ball.cooldown_rescue_key.is_none()) {
        return (Cue::Unknown, None, "ability_unknown");
    }
    if ball.block_cooldown_active {

        let Some((remaining, lead)) = ball
            .block_cooldown_remaining_ms
            .zip(ball.required_lead_ms)
            .filter(|(remaining, lead)| remaining.is_finite() && *remaining >= 0.0 && lead.is_finite() && *lead >= 0.0)
        else {
            return (Cue::Unknown, None, "cooldown_unknown");
        };

        let margin = lead + frame_ms;
        let rescue = settings.cooldown_protection
            && remaining + margin >= tti
            && tti <= f32::from(settings.rescue_lead_ms).max(margin)
            && ready == Some(true)
            && ball.block_input_active == Some(false);
        return (Cue::Cooldown, rescue.then_some(ball.cooldown_rescue_key).flatten(), "cooldown");

    }
    if tti > deadline + 900.0 {
        return (Cue::Idle, None, "outside_cue_window");
    }
    if tti <= deadline {
        return (Cue::Parry, None, "parry_window");
    }
    if tti <= deadline + 250.0 {
        return (Cue::Prepare, None, "prepare");
    }
    (Cue::Wait, None, "tracking")

}

pub(crate) fn cue_deadline(envelope: timing::TimingEnvelope, advance_ms: u16) -> f32 {

    (envelope.preferred_lead + f32::from(advance_ms) / 1000.0).clamp(envelope.hard_lead, envelope.acceptance_lead)

}

pub(crate) fn same_threat(
    previous: &BallTelemetryDto,
    ball: &crate::games::bladeball::auto_parry::BallState,
    player: crate::shared::math::Vec3,
) -> bool {

    let relative = crate::shared::math::Vec3 {
        x: ball.position.x - player.x,
        y: ball.position.y - player.y,
        z: ball.position.z - player.z,
    };
    let velocity = ball.reported_velocity;
    let distance = relative.distance(Default::default());
    let radial = -(relative.x * velocity.x + relative.y * velocity.y + relative.z * velocity.z) / distance.max(0.001);

    previous.ball_id.as_deref() == Some(format!("{:016x}", ball.address).as_str())
        && previous.local_alive
        && previous.real_ball
        && previous.local_target
        && previous.local_player.as_deref() == Some(ball.target.as_str())
        && previous.target.as_deref() == Some(ball.target.as_str())
        && ball.snapshot_consistent
        && ball.reported_velocity_valid
        && distance.is_finite()
        && radial.is_finite()
        && radial > 5.0

}
