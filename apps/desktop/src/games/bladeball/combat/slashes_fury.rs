#![allow(non_upper_case_globals)]

use super::*;

mod input;
mod lifecycle;
mod signals;
use signals::*;
pub(super) use signals::slashes_fury_input_valid;

pub(super) const slashes_fury_rps: u16 = 500;
pub(super) const slashes_fury_start_burst: u32 = 1;

pub(super) fn slashes_fury_rate(requested: u16, _game_fps: Option<f32>) -> u16 {

    requested.clamp(1, slashes_fury_rps)

}

const slashes_fury_arm_limit: Duration = Duration::from_secs(3);
const slashes_fury_charge_limit: Duration = Duration::from_secs(10);
const slashes_fury_handoff_limit: Duration = Duration::from_secs(3);
const slashes_fury_catch_distance: f32 = 10.0;
const slashes_fury_catch_speed: f32 = 2.5;
const slashes_fury_release_distance: f32 = 7.5;
const slashes_fury_release_speed: f32 = 5.0;
const slashes_fury_catch_samples: u8 = 2;
const slashes_fury_fallback_catch_samples: u8 = 3;
const slashes_fury_trigger_grace: Duration = Duration::from_millis(600);
const slashes_fury_counter_grace: Duration = Duration::from_millis(120);
const slashes_fury_tail_count: u8 = 32;
const slashes_fury_brake_arm: u8 = 30;
const slashes_fury_terminal_count: u8 = 35;
const slashes_fury_handoff_departure_distance: f32 = 18.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SlashesFuryPhase {
    #[default]
    Idle,
    Armed,
    Charging,
    Handoff,
}

#[derive(Debug, Default)]
pub(super) struct SlashesFurySpam {
    phase: SlashesFuryPhase,
    ball_id: Option<String>,
    phase_started_at: Option<Instant>,
    catch_samples: u8,
    counter: Option<u8>,
    counter_observed_at: Option<Instant>,
    trigger_grace_until: Option<Instant>,
    captured: bool,
    handoff_departed: bool,
    handoff_returned: bool,
    handoff_min_distance: Option<f32>,
    start_burst_remaining: u32,
    pending_counter: Option<u8>,
    input_counter: Option<u8>,
    input_at: Option<Instant>,
    tail_input_at: Option<Instant>,
    trigger_seen: bool,
    armed_confirmed: bool,
}

impl SlashesFurySpam {
    pub(super) fn charge_started_at(&self) -> Option<Instant> {

        self.charging().then_some(self.phase_started_at).flatten()

    }

    pub(super) fn observe(
        &mut self,
        enabled: bool,
        input_allowed: bool,
        ball: &BallTelemetryDto,
        now: Instant,
    ) -> bool {

        if !enabled || !input_allowed || !ball.local_alive || !ball.real_ball {

            self.reset();
            return false;

        }
        if self.ball_changed(ball) {

            self.reset();
            return false;

        }
        if self.expired(now) {
            if self.phase == SlashesFuryPhase::Handoff {

                // remember the consumed terminal label until a new charge replaces it.
                self.phase = SlashesFuryPhase::Idle;
                self.phase_started_at = None;

            } else {

                self.reset();
                return false;

            }
        }
        let trigger_rising = ball.slashes_fury_triggered && !self.trigger_seen;
        self.trigger_seen = ball.slashes_fury_triggered;

        match self.phase {

            SlashesFuryPhase::Idle => {

                if ball.slashes_fury_counter == Some(slashes_fury_terminal_count) {

                    if self.counter == Some(slashes_fury_terminal_count) {
                        return false;
                    }
                    self.ball_id = ball.ball_id.clone();
                    self.counter = ball.slashes_fury_counter;
                    self.finish(ball, now, false);
                    return false;

                } else if slashes_fury_counter_active(ball) {

                    self.phase = SlashesFuryPhase::Charging;
                    self.ball_id = ball.ball_id.clone();
                    self.phase_started_at = Some(now);
                    self.catch_samples = 0;
                    self.counter = ball.slashes_fury_counter;
                    self.counter_observed_at = Some(now);
                    self.pending_counter = None;
                    self.input_counter = None;
                    self.input_at = None;
                    self.tail_input_at = None;
                    self.trigger_grace_until = None;
                    self.captured = true;
                    self.start_burst_remaining = slashes_fury_start_burst;
                    return true;

                } else if ball.slashes_fury_triggered || slashes_fury_armed(ball) {

                    self.start_armed(ball, now, ball.slashes_fury_triggered);
                    if self.armed_confirmed && ball.local_target && slashes_fury_caught(ball) {

                        self.start_charging(ball, now);
                        return slashes_fury_input_valid(ball);

                    }
                    return false;

                }
                if !slashes_fury_candidate(ball) || !slashes_fury_caught(ball) {

                    self.ball_id = None;
                    self.catch_samples = 0;
                    return false;

                }
                self.ball_id = ball.ball_id.clone();
                self.catch_samples = self.catch_samples.saturating_add(1);
                if self.catch_samples < slashes_fury_fallback_catch_samples {
                    return false;
                }
                self.phase = SlashesFuryPhase::Charging;
                self.phase_started_at = Some(now);
                self.counter = ball.slashes_fury_counter;
                self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
                self.pending_counter = None;
                self.input_counter = None;
                self.input_at = None;
                self.tail_input_at = None;
                self.trigger_grace_until = None;
                self.captured = true;
                self.start_burst_remaining = slashes_fury_start_burst;

            }
            SlashesFuryPhase::Armed => {

                if slashes_fury_counter_active(ball) {

                    self.start_charging(ball, now);
                    return true;

                }
                if self.armed_confirmed
                    && ball.ability_cooldown_component.is_some_and(|value| value.is_finite() && value >= 0.5)
                {

                    self.reset();
                    return false;

                }
                self.armed_confirmed |= slashes_fury_confirmed(ball);
                if ball.slashes_fury_triggered {
                    self.trigger_grace_until = Some(now + slashes_fury_trigger_grace);
                }
                let trigger_grace = self.trigger_grace_until.is_some_and(|until| now <= until);
                if !self.armed_confirmed && !slashes_fury_session_present(ball) && !trigger_grace {

                    self.reset();
                    return false;

                }
                let caught = slashes_fury_caught(ball);
                self.catch_samples = if caught {
                    self.catch_samples.saturating_add(1)
                } else {
                    0
                };
                // confirmed local activation needs no extra stationary sample.
                let confirmed_catch = self.armed_confirmed && caught && ball.local_target;
                if self.catch_samples < slashes_fury_catch_samples && !confirmed_catch {
                    return false;
                }
                self.start_charging(ball, now);

            }
            SlashesFuryPhase::Charging => {

                self.observe_counter(ball.slashes_fury_counter, now);
                self.captured |= slashes_fury_counter_active(ball) || slashes_fury_caught(ball);
                if self.captured
                    && self.counter.is_some_and(|counter| counter >= slashes_fury_brake_arm)
                    && finite_distance(ball).is_some_and(|distance| distance > slashes_fury_catch_distance)
                    && slashes_fury_returned(ball)
                {

                    // a stale charge label cannot own a physically confirmed returning ball.
                    self.finish(ball, now, true);
                    self.handoff_returned = true;
                    return false;

                }
                if self.counter.is_some_and(|counter| counter >= slashes_fury_terminal_count) {

                    self.finish(ball, now, false);
                    return false;

                }
                if self.captured && slashes_fury_released(ball) {

                    self.finish(ball, now, true);
                    return false;

                }
                let trigger_grace = self.trigger_grace_until.is_some_and(|until| now <= until);
                let counter_recent = self.counter_observed_at.is_some_and(|observed_at| {
                    now.saturating_duration_since(observed_at) <= slashes_fury_counter_grace
                });
                if !self.captured && !slashes_fury_session_present(ball) && !counter_recent && !trigger_grace {

                    self.reset();
                    return false;

                }

            }
            SlashesFuryPhase::Handoff => {

                let counter_restarted = ball.slashes_fury_counter.is_some_and(|counter| {
                    counter < slashes_fury_terminal_count && self.counter.is_some_and(|previous| counter < previous)
                });
                let caught_again = self.handoff_returned && slashes_fury_caught(ball);
                // a fresh counter can arrive after the short trigger edge was consumed.
                if (counter_restarted || (trigger_rising && caught_again)) && !slashes_fury_released(ball) {

                    if slashes_fury_counter_active(ball) {

                        self.start_charging(ball, now);
                        return true;

                    }
                    self.start_armed(ball, now, true);
                    return false;

                }
                self.observe_handoff(ball);
                return false;

            }

        }

        slashes_fury_input_valid(ball)

    }

    pub(super) fn blocks_normal_spam(&self) -> bool {

        let active_phase = matches!(self.phase, SlashesFuryPhase::Armed | SlashesFuryPhase::Charging);
        active_phase || (self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned)

    }

    pub(super) fn blocks_auto_parry(&self) -> bool {

        (self.phase == SlashesFuryPhase::Armed && (self.armed_confirmed || self.catch_samples > 0))
            || self.phase == SlashesFuryPhase::Charging
            || (self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned)

    }

    pub(super) fn released_handoff(&self) -> bool {

        self.phase == SlashesFuryPhase::Handoff && self.handoff_returned

    }

    pub(super) fn release_preclick(&mut self, physical_return: bool) -> bool {

        if self.phase != SlashesFuryPhase::Handoff || !self.handoff_departed || !physical_return {
            return false;
        }
        self.handoff_returned = true;
        true

    }

    pub(super) fn spam_player_distance(
        &self,
        selected_target_distance: Option<f32>,
        closest_player_distance: Option<f32>,
    ) -> Option<f32> {

        if !self.released_handoff() {
            return closest_player_distance;
        }
        selected_target_distance.filter(|distance| distance.is_finite()).or(Some(f32::MAX))

    }

    pub(super) fn handoff_rate(&self, rps: u16) -> Option<u16> {

        let active_phase = matches!(self.phase, SlashesFuryPhase::Armed | SlashesFuryPhase::Charging);
        let awaiting_return = self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned;
        (active_phase || awaiting_return).then_some(rps.clamp(1, slashes_fury_rps))

    }

    pub(super) fn wait_reason(&self) -> &'static str {

        match self.phase {

            SlashesFuryPhase::Idle => "inactive",
            SlashesFuryPhase::Armed => "slashes_fury_waiting_for_catch",
            SlashesFuryPhase::Charging => "slashes_fury_charge",
            SlashesFuryPhase::Handoff => "slashes_fury_handoff",

        }

    }

    pub(super) fn reset(&mut self) {

        *self = Self::default();

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/slashes_fury/inline_tests.rs"]
mod tests;
