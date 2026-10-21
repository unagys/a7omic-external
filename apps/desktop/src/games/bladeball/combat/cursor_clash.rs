use super::*;

mod engine_adapter;
mod outbound;
mod tracking;
use crate::games::bladeball::target::CursorTarget;
use crate::shared::math::Vec3;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum CursorStage {
    #[default]
    Waiting,
    Local,
    Opponent,
    Predicted,
    Prepared,
    Clash,
}

impl CursorStage {
    fn as_str(self) -> &'static str {

        match self {

            Self::Waiting => "waiting",
            Self::Local => "local",
            Self::Opponent => "opponent",
            Self::Predicted => "predicted_return",
            Self::Prepared => "preparry_sent",
            Self::Clash => "clash",

        }

    }
}

#[derive(Default)]
pub(super) struct CursorClash {
    context: (usize, usize),
    selected: Option<CursorTarget>,
    ball_id: Option<String>,
    ball_generation: u64,
    local_name: Option<String>,
    opponent_at: Option<Instant>,
    handoff_at: Option<Instant>,
    predicted_at: Option<Instant>,
    last_input_at: Option<Instant>,
    return_deadline_at: Option<Instant>,
    turn_generation: u64,
    outbound_seen: bool,
    preparry_sent: bool,
    close_preclick: bool,
    preclick_position: Option<Vec3>,
    deadline_advanced: bool,
    stage: CursorStage,
    spacing_sample: Option<(f32, Instant)>,
    separation_speed: f32,
    separating: bool,
}

impl CursorClash {
    pub(super) fn physical_return(&self, ball: &BallTelemetryDto, return_window: Duration) -> bool {

        let deadline = ball.required_lead_ms.filter(|value| value.is_finite() && *value >= 0.0);
        let deadline_return = ball.local_target
            && ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && ball.target.is_some()
            && ball.target == ball.local_player
            && self.selected.as_ref().is_some_and(|target| ball.from.as_deref() == Some(target.name.as_str()))
            && ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age))
            && ball
                .physical_tti_ms
                .zip(deadline)
                .is_some_and(|(tti, lead)| {
                    tti.is_finite() && tti >= 0.0 && lead > 0.0 && tti <= lead
                })
            && ball.command_velocity_valid
            && ball.relative_position.zip(ball.command_velocity).is_some_and(|(position, velocity)| {

                let distance = (position.x * position.x + position.y * position.y + position.z * position.z).sqrt();
                let speed = (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
                distance.is_finite()
                    && distance > f32::EPSILON
                    && speed.is_finite()
                    && speed >= 5.0
                    && -(position.x * velocity.x + position.y * velocity.y + position.z * velocity.z) / distance
                        >= speed * 0.75

            });
        let contact_return = ball.local_target
            && ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && ball.target.is_some()
            && ball.target == ball.local_player
            && self.selected.as_ref().is_some_and(|target| ball.from.as_deref() == Some(target.name.as_str()))
            && ball.current_contact
            && ball.physical_tti_ms == Some(0.0)
            && !ball.curve_rejected
            && ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age));
        let curve_return = ball.local_target
            && ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && ball.curve_rejected
            && ball.curve_override
            && ball.curve_hold == Some(false)
            && ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age))
            && ball.curve_sample_age_ms.is_some_and(|age| (0.0..=25.0).contains(&age))
            && ball.curve_dot.is_some_and(|dot| dot.is_finite() && dot >= 0.55)
            && ball.conservative_tti_ms.zip(ball.send_deadline_ms).is_some_and(|(tti, lead)| {
                tti.is_finite() && lead.is_finite() && (0.0..=lead.min(140.0)).contains(&tti)
            });
        let tti = ball
            .conservative_tti_ms
            .or(ball.time_to_impact_ms)
            .filter(|value| value.is_finite() && *value >= 0.0);
        ball.reported_velocity_valid
            && (!ball.curve_rejected || ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age)))
            && ball.relative_position.zip(ball.observed_ball_velocity).is_some_and(|(position, velocity)| {

                let distance = (position.x * position.x + position.y * position.y + position.z * position.z).sqrt();
                -(position.x * velocity.x + position.y * velocity.y + position.z * velocity.z) > distance * 5.0

            })
            && ball.from.as_deref().is_some_and(|from| {
                ball.local_player.as_deref() == Some(from)
                    || self.selected.as_ref().is_some_and(|selected| selected.name == from)
            })
            && (deadline_return
                || curve_return
                || ball.approach_dot.is_none_or(|approach| approach.is_finite() && approach >= 0.7)
                || (!ball.curve_rejected
                    && ball.curve_sample_age_ms.is_some_and(|age| (0.0..=25.0).contains(&age))
                    && ball.curve_dot.is_some_and(|dot| dot >= 0.7)))
            && self.physical_closing(ball).is_some_and(|(closing, speed)| {
                closing
                    >= if deadline_return {
                        (speed * 0.75).max(5.0)
                    } else if curve_return {
                        (speed * 0.55).max(5.0)
                    } else if contact_return {
                        // physical contact does not need the fast return speed floor.
                        (speed * 0.65).max(5.0)
                    } else {
                        (speed * 0.65).max(40.0)
                    }
            })
            && tti.zip(deadline).is_some_and(|(tti, _)| tti <= return_window.as_secs_f32() * 1_000.0)
            && (curve_return
                || ball.current_contact
                || ball.physical_tti_ms.is_some_and(|time| {
                    time.is_finite() && (0.0..=return_window.as_secs_f32() * 1_000.0).contains(&time)
                })
                || ball.predicted_miss.is_some_and(|miss| miss <= 0.0))

    }

    pub(super) fn predictive_return(&self) -> bool {

        matches!(self.stage, CursorStage::Predicted | CursorStage::Prepared)

    }

    pub(super) fn preparry_pending(&self) -> bool {

        self.stage == CursorStage::Predicted && !self.preparry_sent

    }

    pub(super) fn first_clash(&self) -> bool {

        self.stage == CursorStage::Clash && !self.preparry_sent

    }

    pub(super) fn preclick_pending(&self) -> bool {

        self.close_preclick && self.preparry_pending()

    }

    pub(super) fn fresh_turn(&self, now: Instant, window_ms: f32) -> bool {

        self.turn_age_ms(now).is_some_and(|age| age <= window_ms)

    }

    pub(super) fn turn_age_ms(&self, now: Instant) -> Option<f32> {

        self.opponent_at
            .and_then(|at| now.checked_duration_since(at))
            .map(|age| age.as_secs_f32() * 1_000.0)

    }

    pub(super) fn turn_handled(&self, ball: &BallTelemetryDto) -> bool {

        self.preparry_sent && self.ball_id == ball.ball_id

    }

    pub(super) fn close_spam_age_ms(&self, now: Instant) -> Option<f32> {

        self.predicted_at
            .into_iter()
            .chain(self.handoff_at)
            .max()
            .and_then(|at| now.checked_duration_since(at))
            .map(|age| age.as_secs_f32() * 1_000.0)

    }

    pub(super) fn continuing(&self, ball: &BallTelemetryDto, tuning: &AutoSpamTuningSettings, now: Instant) -> bool {

        (self.preparry_sent
            || self.last_input_at.is_some_and(|at| {
                now.checked_duration_since(at)
                    .is_some_and(|age| age <= Duration::from_millis(u64::from(tuning.clash_latch_ms)))
            }))
            && ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && ball.reported_velocity_valid
            && ball.speed.is_some_and(|speed| speed.is_finite() && speed >= 5.0)

    }

    fn incoming_handoff(&self, ball: &BallTelemetryDto, tuning: &AutoSpamTuningSettings) -> bool {

        let contact = ball.current_contact
            && ball.distance.is_some_and(|distance| {
                distance.is_finite() && (0.0..=tuning.contact_rescue_distance).contains(&distance)
            });
        let fast = ball.speed.is_some_and(|speed| {
            speed.is_finite() && speed >= tuning.clash_minimum_speed
        })
            && ball.distance.is_some_and(|distance| {
                distance.is_finite() && (0.0..=tuning.clash_player_distance).contains(&distance)
            })
            && ball
                .conservative_tti_ms
                .or(ball.time_to_impact_ms)
                .is_some_and(|tti| {
            tti.is_finite() && (0.0..=tuning.clash_maximum_tti_ms).contains(&tti)
        })
            && ball.reported_velocity_valid
            && self.physical_closing(ball).is_some_and(|(closing, speed)| {
            closing >= (speed * 0.65).max(40.0)
        });

        self.stage == CursorStage::Clash
            && ball.local_target
            && ball.target.is_some()
            && ball.target == ball.local_player
            && ball.from.as_deref() == self.selected.as_ref().map(|target| target.name.as_str())
            && (contact || fast)
            && !ball.slashes_fury_active
            && !ball.ability_takeover_active
            && ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && ball.command_velocity_valid
            && ball.relative_position.zip(ball.command_velocity).is_some_and(|(relative, command)| {

                let distance = (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
                let speed = (command.x * command.x + command.y * command.y + command.z * command.z).sqrt();
                distance.is_finite()
                    && distance > f32::EPSILON
                    && speed.is_finite()
                    && speed >= 5.0
                    && -(relative.x * command.x + relative.y * command.y + relative.z * command.z) / distance
                        >= (speed * 0.65).max(5.0)

            })

    }

    pub(super) fn close_spam(
        &self,
        ball: &BallTelemetryDto,
        opponent_distance: Option<f32>,
        tuning: &AutoSpamTuningSettings,
        target_window: f32,
        now: Instant,
    ) -> bool {

        let Some((local, selected)) = ball.local_player.as_deref().zip(self.selected.as_ref()) else {
            return false;
        };
        let pair = (ball.target.as_deref() == Some(selected.name.as_str()) && ball.from.as_deref() == Some(local))
            || (ball.local_target
                && ball.target.as_deref() == Some(local)
                && ball.from.as_deref() == Some(selected.name.as_str()));
        let continuing = self.continuing(ball, tuning, now);
        if !continuing
            && ball.from.as_deref() == Some(local)
            && (self.preclick_speed(ball, tuning).is_none()
                || (ball.curve_rejected && self.outbound_position(ball, opponent_distance, tuning, now).is_none()))
        {
            return false;
        }
        let distance_limit = if continuing {
            target_window
        } else if self.incoming_handoff(ball, tuning) {
            tuning.clash_player_distance.min(target_window)
        } else {
            tuning.contact_rescue_distance.min(tuning.clash_player_distance).min(target_window)
        };
        matches!(
            self.stage,
            CursorStage::Opponent
                | CursorStage::Predicted
                | CursorStage::Prepared
                | CursorStage::Clash
        ) && self.ball_id == ball.ball_id
            && ball.local_alive
            && ball.real_ball
            && ball.snapshot_consistent
            && pair
            && tuning.clash_latch_ms > 0
            && tuning.contact_rescue_window_ms > 0
            && (continuing
                || self.close_spam_age_ms(now).is_some_and(|age| {
                    age <= f32::from(if self.preparry_sent {
                        tuning.clash_latch_ms
                    } else {
                        tuning.contact_rescue_window_ms.min(tuning.clash_latch_ms)
                    })
                }))
            && opponent_distance.is_some_and(|distance| {
                distance.is_finite() && distance_limit.is_finite() && (0.0..=distance_limit).contains(&distance)
            })
            && self.spacing_ready(ball, opponent_distance, tuning, target_window, now)

    }

    pub(super) fn record_input(&mut self, now: Instant, deadline_advanced: bool) {

        if self.stage == CursorStage::Opponent {
            self.last_input_at = Some(now);
        }
        if matches!(
            self.stage,
            CursorStage::Predicted | CursorStage::Prepared | CursorStage::Clash
        ) {

            self.preparry_sent = true;
            self.deadline_advanced |= deadline_advanced;
            self.last_input_at = Some(now);
            if self.stage == CursorStage::Predicted {
                self.stage = CursorStage::Prepared;
            }

        }

    }

    #[cfg(test)]
    pub(super) fn force_predicted(&mut self, ball_id: &str) {

        self.ball_id = Some(ball_id.to_string());
        self.stage = CursorStage::Predicted;

    }

    #[cfg(test)]
    pub(super) fn force_predicted_deadline(&mut self, ball_id: &str, now: Instant, deadline_ms: f32) {

        self.force_predicted(ball_id);
        self.return_deadline_at = now.checked_add(Duration::from_secs_f32(deadline_ms / 1_000.0));

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/cursor_clash/inline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/cursor_clash/multi_ball.rs"]
mod multi_ball_tests;
