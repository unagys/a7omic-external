use super::*;
use crate::games::bladeball::auto_parry::{InputAckState, PassPhase};
use crate::shared::math::Vec3;

pub(super) fn next_cps_slot_ms(accumulator: &PulseAccumulator, rate: u16, now: Instant) -> Option<f32> {

    accumulator
        .next_input(rate, now)
        .map(|at| at.saturating_duration_since(now).as_secs_f32() * 1_000.0)

}

impl CombatEngine {
    pub(crate) fn next_spam_input(
        &self,
        settings: &AppSettings,
        activity: CombatActivity,
        now: Instant,
    ) -> Option<Instant> {

        if settings.assist.binding.enabled || self.input.backoff_until.is_some_and(|until| now < until) {
            return None;
        }
        if self.pending_spam.is_some() {
            return self.input.service.spam_ready().then_some(now);
        }
        match self.state.owner {

            CombatOwner::ManualSpam if activity.manual_spam && self.manual_spam.active => self.manual_spam.next_input,
            CombatOwner::AutoSpam if self.slashes_fury.charging() && slashes_fury_enabled(settings, activity) => {

                let rate = slashes_fury_rate(settings.auto_spam.slashes_fury_rps, None);
                let due = if self.slashes_fury.start_burst_pulses() > 0 {
                    now
                } else {
                    self.auto_spam.next_input(rate, now)?
                };
                self.slashes_fury.next_input(due)

            }
            CombatOwner::AutoSpam if activity.auto_spam && !self.slashes_fury.blocks_normal_spam() => {

                let rate = if activity.humanizer {
                    self.auto_spam.rate.min(settings.auto_spam.rps)
                } else {
                    settings.auto_spam.rps
                };
                self.auto_spam.next_input(rate, now)

            }
            _ => None,

        }

    }

    fn pending_contact_spam(&self, ball: &BallTelemetryDto, settings: &AppSettings) -> bool {

        let radius = settings.auto_spam.tuning.contact_rescue_distance;

        // predicted contact can precede the fixed stopped-ball rescue radius.
        let inbound = ball.return_confirmed
            && ball.deadline_ready == Some(true)
            && ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed > 5.0)
            && ball
                .physical_tti_ms
                .zip(ball.required_lead_ms)
                .is_some_and(|(tti, lead)| {
                    tti.is_finite() && lead.is_finite() && tti >= 0.0 && tti <= lead
                });

        self.auto_parry.input_ack_state == InputAckState::PendingPrimary
            && radius.is_finite()
            && radius > 0.0
            && ball.distance.is_some_and(|distance| {
                distance.is_finite()
                    && distance >= 0.0
                    && ((ball.current_contact && distance <= radius)
                        || (inbound && auto_spam_windows(ball, settings).is_some_and(|(window, _)| distance <= window)))
            })
            && ball.block_input_active == Some(false)
            && ball.block_input_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && self.auto_parry.last_action_at.zip(self.auto_parry.parry_sample).is_some_and(|(action, sample)| {
                self.auto_parry.tracked_player_model == Some(sample.model)
                    && sample.started > action
                    && sample.observed >= sample.started
                    && sample.parrying == Some(false)
            })

    }

    pub(super) fn parry_received(&self, ball: &BallTelemetryDto) -> bool {

        self.auto_parry.pass_generation == ball.pass_generation
            && self.auto_parry.fired_generation == Some(ball.pass_generation)
            && (self.auto_parry.input_ack_state == InputAckState::Acknowledged
                // character feedback belongs to every ball; only departure identifies its owner.
                || (ball.active_ball_count <= 1
                    && ((ball.block_input_active == Some(true) && !ball.return_confirmed)
                        || self.auto_parry.last_action_sequence.is_some_and(|sequence| {
                            self.auto_parry.parry_accepted_sequence == Some(sequence)
                        }))))

    }

    pub(super) fn pending_spam_window(&self, ball: &BallTelemetryDto, settings: &AppSettings) -> bool {

        if self.pending_contact_spam(ball, settings) {
            return true;
        }

        // a returning ball can arrive before a real cooldown ends, far outside the clash radius.
        let waiting = self.auto_parry.input_ack_state == InputAckState::PendingPrimary
            && ball.return_confirmed
            && !ball.predictive_return
            && ball.block_cooldown_known
            && ball.block_cooldown_active
            && ball.block_cooldown_progress_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && ball.block_input_active == Some(false)
            && ball.block_input_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age))
            && self.auto_parry.last_action_at.zip(self.auto_parry.parry_sample).is_some_and(|(action, sample)| {
                self.auto_parry.tracked_player_model == Some(sample.model)
                    && sample.started > action
                    && sample.observed >= sample.started
                    && sample.parrying == Some(false)
            })
            && ball.observation_age_ms.is_some_and(|age| (0.0..=35.0).contains(&age))
            && ball.deadline_ready == Some(true)
            && (!ball.curve_rejected || ball.curve_override)
            && ball
                .conservative_tti_ms
                .zip(ball.send_deadline_ms)
                .zip(ball.block_cooldown_remaining_ms)
                .is_some_and(|((tti, deadline), remaining)| {
                    tti.is_finite()
                        && deadline.is_finite()
                        && remaining.is_finite()
                        && tti >= 0.0
                        && tti <= deadline
                        && remaining > tti
                });
        if !waiting {
            return false;
        }

        let (Some(relative), Some(observed), Some(command)) =
            (ball.relative_position, ball.observed_ball_velocity, ball.command_velocity)
        else {
            return false;
        };

        let player = ball.player_velocity.unwrap_or_default();
        let distance = (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        [observed, command].into_iter().all(|velocity| {

            let velocity = Vec3 {
                x: velocity.x - player.x,
                y: velocity.y - player.y,
                z: velocity.z - player.z,
            };
            let speed = (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt();
            let radial = -(relative.x * velocity.x + relative.y * velocity.y + relative.z * velocity.z) / distance;
            distance.is_finite()
                && distance > 0.0
                && speed.is_finite()
                && radial.is_finite()
                && radial >= 50.0
                && radial >= speed * 0.5

        })

    }

    pub(crate) fn pending_parry_spam(&self, ball: &BallTelemetryDto, settings: &AppSettings) -> bool {

        let contact = self.pending_contact_spam(ball, settings);
        let pending = match self.auto_parry.input_ack_state {

            InputAckState::PendingPrimary => {
                self.auto_parry.last_input_key == Some(settings.auto_parry.game_parry_key)
            }
            InputAckState::PendingRescue => {
                self.auto_parry.cooldown_rescue_generation == Some(ball.pass_generation)
                    && self.auto_parry.cooldown_rescue_key.is_some()
                    && self.auto_parry.last_input_key == self.auto_parry.cooldown_rescue_key
            }
            _ => false,

        };

        if settings.combat_logic_mode != CombatLogicMode::External2
            || !ball.local_alive
            || automatic_target_guard(ball).is_some()
            || ball.predictive_return
            || self.auto_parry.predictive_return
            || ball.slashes_fury_active
            || ball.ability_takeover_active
            || self.slashes_fury.blocks_normal_spam()
            || !matches!(
                self.auto_parry.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof
            )
            || self.auto_parry.pass_generation != ball.pass_generation
            || self.auto_parry.fired_generation != Some(ball.pass_generation)
            || !pending
            || self.parry_received(ball)
            || self.auto_parry.tracked_ball.is_none()
            || ball.ball_id.as_deref().and_then(|id| usize::from_str_radix(id, 16).ok()) != self.auto_parry.tracked_ball
            || (!contact && !ball.observation_age_ms.is_some_and(|age| (0.0..=50.0).contains(&age)))
            || !self.auto_parry.last_input_receipt.is_some_and(|receipt| {
                receipt.sent > 0
                    && receipt.sent == receipt.requested
                    && Some(receipt.sequence) == self.auto_parry.last_action_sequence
                    && ball.action_sequence == Some(receipt.sequence)
            })
        {
            return false;
        }
        // motion age measures movement, not the position read used for current contact.
        if contact {
            return true;
        }
        // retry unaccepted input; the close-clash path owns deliberate repeated parries.
        let (Some(relative), Some(velocity)) = (ball.relative_position, ball.observed_ball_velocity) else {
            return false;
        };
        let player = ball.player_velocity.unwrap_or_default();
        let distance = (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let closing = -(relative.x * (velocity.x - player.x)
            + relative.y * (velocity.y - player.y)
            + relative.z * (velocity.z - player.z))
            / distance;
        distance.is_finite() && distance > 0.0 && closing.is_finite() && closing > 5.0

    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spam_decision(
        &mut self,
        workspace: usize,
        ball: &mut BallTelemetryDto,
        closest_player_distance: Option<f32>,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        recent_source_spam: bool,
        now: Instant,
    ) -> SourceSpamDecision {

        let modern_mode = settings.combat_logic_mode == CombatLogicMode::Modern;
        let external2_mode = settings.combat_logic_mode == CombatLogicMode::External2;
        let mut source_decision = if !modern_mode && !external2_mode && activity.auto_spam {
            self.source_spam.evaluate(
                workspace,
                ball,
                closest_player_distance,
                &settings.auto_spam,
                guards.auto_spam.singularity_check && ball.singularity_active,
                now,
            )
        } else {
            SourceSpamDecision::default()
        };

        if !source_decision.ready && source_spam_ready(source_decision.ready, recent_source_spam, external2_mode) {

            source_decision.ready = true;
            source_decision.reason = "recent_parries";

        }
        if external2_mode && activity.auto_spam {

            source_decision = self.cursor_spam(ball, closest_player_distance, settings, now);
            let spam_windows = auto_spam_windows(ball, settings);
            let target_window = spam_windows.map_or(0.0, |(_, target)| target);
            if !auto_spam_distance_ready(ball, closest_player_distance, spam_windows) {

                source_decision.ready = false;
                source_decision.reason = "spam_out_of_range";

            }
            if self.pending_parry_spam(ball, settings) {

                let close = self.pending_spam_window(ball, settings)
                    || (auto_spam_distance_ready(ball, closest_player_distance, spam_windows)
                        && (self.cursor_clash.preparry_pending()
                            || self.cursor_clash.close_spam(
                                ball,
                                closest_player_distance,
                                &settings.auto_spam.tuning,
                                target_window,
                                now,
                            )));
                source_decision = SourceSpamDecision {
                    ready: close,
                    physical_return: true,
                    close_spam: close,
                    reason: if !close {
                        "spam_waiting_for_next_pass"
                    } else if self.auto_parry.input_ack_state == InputAckState::PendingRescue {
                        "pending_rescue_spam"
                    } else {
                        "pending_primary_spam"
                    },
                    ..Default::default()
                };
                if !close {
                    ball.decision = "spam_waiting_for_next_pass".to_string();
                }

            }
            if source_decision.ready
                && !self.pending_spam_window(ball, settings)
                && !self.cursor_clash.spacing_ready(
                    ball,
                    closest_player_distance,
                    &settings.auto_spam.tuning,
                    target_window,
                    now,
                )
            {

                source_decision.ready = false;
                source_decision.reason = "cursor_spacing_hold";

            }
            if source_decision.ready
                && source_decision.predictive_return
                && self.slashes_fury.release_preclick(
                    self.cursor_clash.physical_return(
                        ball,
                        Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
                    ),
                )
            {
                ball.slashes_fury_active = false;
            }
            if let Some((reason, _)) = auto_parry_guard(ball, guards.auto_parry) {

                source_decision.ready = false;
                source_decision.reason = reason;

            }

        } else {

            self.cursor_clash = CursorClash::default();
            self.cursor_turns.clear();
            self.state.cursor_clash_reason = "inactive".to_string();

        }

        source_decision

    }

    pub(super) fn spam_pass(&self, ball: &BallTelemetryDto) -> bool {

        // pass numbers repeat across balls; the lifecycle owns the receipt.
        self.last_auto_spam_pass == Some((self.auto_parry.ball_generation, ball.pass_generation))

    }

    pub(crate) fn spam_departing(&self, ball: &BallTelemetryDto) -> bool {

        if !self.spam_pass(ball) {
            return false;
        }

        let (Some(relative), Some(velocity), Some(distance), Some(minimum)) =
            (ball.relative_position, ball.observed_ball_velocity, ball.distance, ball.pass_min_distance)
        else {
            return false;
        };

        let length = (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let player = ball.player_velocity.unwrap_or_default();
        let radial = (relative.x * (velocity.x - player.x)
            + relative.y * (velocity.y - player.y)
            + relative.z * (velocity.z - player.z))
            / length;
        radial.is_finite() && radial > 40.0 && distance > minimum + 1.0

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/combat/engine/auto_spam/test_support.rs"]
mod test_support;
