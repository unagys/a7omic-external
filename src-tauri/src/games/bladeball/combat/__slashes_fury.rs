use super::*;

pub(super) const __SLASHES_FURY_RPS: u16 = 500;
pub(super) const __SLASHES_FURY_START_BURST: u32 = 1;

const __SLASHES_FURY_ARM_LIMIT: Duration = Duration::from_secs(3);
const __SLASHES_FURY_CHARGE_LIMIT: Duration = Duration::from_secs(10);
const __SLASHES_FURY_HANDOFF_LIMIT: Duration = Duration::from_secs(3);
const __SLASHES_FURY_CATCH_DISTANCE: f32 = 6.0;
const __SLASHES_FURY_CATCH_SPEED: f32 = 2.5;
const __SLASHES_FURY_RELEASE_DISTANCE: f32 = 7.5;
const __SLASHES_FURY_RELEASE_SPEED: f32 = 5.0;
const __SLASHES_FURY_CATCH_SAMPLES: u8 = 2;
const __SLASHES_FURY_FALLBACK_CATCH_SAMPLES: u8 = 3;
const __SLASHES_FURY_TRIGGER_GRACE: Duration = Duration::from_millis(600);
const __SLASHES_FURY_COUNTER_GRACE: Duration = Duration::from_millis(120);
const __SLASHES_FURY_BRAKE_START: u8 = 33;
const __SLASHES_FURY_TERMINAL_COUNT: u8 = 35;
const __SLASHES_FURY_HANDOFF_DEPARTURE_DISTANCE: f32 = 18.0;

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
    counter_changed_at: Option<Instant>,
    burst_observed: bool,
    terminal_counter_sent: Option<u8>,
    trigger_grace_until: Option<Instant>,
    captured: bool,
    handoff_departed: bool,
    handoff_returned: bool,
    handoff_min_distance: Option<f32>,
    start_burst_remaining: u32,
    trigger_seen: bool,
}

impl SlashesFurySpam {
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
                if ball.slashes_fury_counter == Some(__SLASHES_FURY_TERMINAL_COUNT) {
                    if self.counter == Some(__SLASHES_FURY_TERMINAL_COUNT) {
                        return false;
                    }
                    self.ball_id = ball.ball_id.clone();
                    self.counter = ball.slashes_fury_counter;
                    self.counter_changed_at = ball.slashes_fury_counter.map(|_| now);
                    self.burst_observed = false;
                    self.finish(ball, now, false);
                    return false;
                } else if slashes_fury_counter_active(ball) {
                    self.phase = SlashesFuryPhase::Charging;
                    self.ball_id = ball.ball_id.clone();
                    self.phase_started_at = Some(now);
                    self.catch_samples = 0;
                    self.counter = ball.slashes_fury_counter;
                    self.counter_changed_at = ball.slashes_fury_counter.map(|_| now);
                    self.burst_observed = false;
                    self.counter_observed_at = Some(now);
                    self.terminal_counter_sent = None;
                    self.trigger_grace_until = None;
                    self.captured = true;
                    self.start_burst_remaining = __SLASHES_FURY_START_BURST;
                    return true;
                } else if ball.slashes_fury_triggered {
                    self.start_armed(ball, now, true);
                    return false;
                } else if slashes_fury_armed(ball) {
                    self.start_armed(ball, now, false);
                    return false;
                }
                if !slashes_fury_candidate(ball) || !slashes_fury_caught(ball) {
                    self.ball_id = None;
                    self.catch_samples = 0;
                    return false;
                }
                self.ball_id = ball.ball_id.clone();
                self.catch_samples = self.catch_samples.saturating_add(1);
                if self.catch_samples < __SLASHES_FURY_FALLBACK_CATCH_SAMPLES {
                    return false;
                }
                self.phase = SlashesFuryPhase::Charging;
                self.phase_started_at = Some(now);
                self.counter = ball.slashes_fury_counter;
                self.counter_changed_at = ball.slashes_fury_counter.map(|_| now);
                self.burst_observed = false;
                self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
                self.terminal_counter_sent = None;
                self.trigger_grace_until = None;
                self.captured = true;
                self.start_burst_remaining = __SLASHES_FURY_START_BURST;
            }
            SlashesFuryPhase::Armed => {
                if slashes_fury_counter_active(ball) {
                    self.start_charging(ball, now);
                    return true;
                }
                if ball.slashes_fury_triggered {
                    self.trigger_grace_until = Some(now + __SLASHES_FURY_TRIGGER_GRACE);
                }
                let trigger_grace = self.trigger_grace_until.is_some_and(|until| now <= until);
                if !slashes_fury_session_present(ball) && !trigger_grace {
                    self.reset();
                    return false;
                }
                self.catch_samples = if slashes_fury_caught(ball) {
                    self.catch_samples.saturating_add(1)
                } else {
                    0
                };
                if self.catch_samples < __SLASHES_FURY_CATCH_SAMPLES {
                    return false;
                }
                self.start_charging(ball, now);
            }
            SlashesFuryPhase::Charging => {
                self.observe_counter(ball.slashes_fury_counter, now);
                self.captured |= slashes_fury_counter_active(ball) || slashes_fury_caught(ball);
                if self
                    .counter
                    .is_some_and(|counter| counter >= __SLASHES_FURY_TERMINAL_COUNT)
                {
                    self.finish(ball, now, false);
                    return false;
                }
                if self.captured && slashes_fury_released(ball) {
                    self.finish(ball, now, true);
                    return false;
                }
                let trigger_grace = self.trigger_grace_until.is_some_and(|until| now <= until);
                let counter_recent = self.counter_observed_at.is_some_and(|observed_at| {
                    now.saturating_duration_since(observed_at) <= __SLASHES_FURY_COUNTER_GRACE
                });
                if !self.captured
                    && !slashes_fury_session_present(ball)
                    && !counter_recent
                    && !trigger_grace
                {
                    self.reset();
                    return false;
                }
            }
            SlashesFuryPhase::Handoff => {
                let counter_restarted = ball.slashes_fury_counter == Some(0)
                    && self.counter.is_some_and(|counter| counter > 0);
                let caught_again = self.handoff_returned && slashes_fury_caught(ball);
                if trigger_rising
                    && (counter_restarted || caught_again)
                    && !slashes_fury_released(ball)
                {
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

    pub(super) fn limit(&mut self, requested: u32, now: Instant) -> u32 {
        if self.phase != SlashesFuryPhase::Charging {
            return 0;
        }
        if requested == 0 {
            return 0;
        }
        let Some(counter) = self.counter else {
            return requested;
        };
        if counter >= __SLASHES_FURY_TERMINAL_COUNT {
            return 0;
        }
        if counter < __SLASHES_FURY_BRAKE_START.saturating_sub(1) {
            return requested.min(u32::from(__SLASHES_FURY_BRAKE_START - counter));
        }
        if self.terminal_counter_sent == Some(counter) {
            return 0;
        }
        if self.burst_observed
            && self.counter_changed_at.is_none_or(|changed| {
                now.saturating_duration_since(changed) < __SLASHES_FURY_COUNTER_GRACE
            })
        {
            return 0;
        }
        // one completed press must be acknowledged before another terminal press.
        1
    }

    pub(super) fn record_input(&mut self, completed: u32) {
        if self.charging() && completed > 1 {
            self.burst_observed = true;
        }
        if completed > 0
            && self.charging()
            && self
                .counter
                .is_some_and(|counter| counter >= __SLASHES_FURY_BRAKE_START - 1)
        {
            self.terminal_counter_sent = self.counter;
        }
    }

    pub(super) fn charging(&self) -> bool {
        self.phase == SlashesFuryPhase::Charging
    }

    pub(super) fn start_burst_pulses(&self) -> u32 {
        if self.phase == SlashesFuryPhase::Charging {
            self.start_burst_remaining
        } else {
            0
        }
    }

    pub(super) fn commit_start_burst(&mut self, completed: u32) {
        if self.phase == SlashesFuryPhase::Charging {
            self.start_burst_remaining = self.start_burst_remaining.saturating_sub(completed);
        }
    }

    pub(super) fn blocks_normal_spam(&self) -> bool {
        matches!(
            self.phase,
            SlashesFuryPhase::Armed | SlashesFuryPhase::Charging
        ) || (self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned)
    }

    pub(super) fn blocks_auto_parry(&self) -> bool {
        matches!(
            self.phase,
            SlashesFuryPhase::Armed | SlashesFuryPhase::Charging
        ) || (self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned)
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
        selected_target_distance
            .filter(|distance| distance.is_finite())
            .or(Some(f32::MAX))
    }

    pub(super) fn handoff_rate(&self, rps: u16) -> Option<u16> {
        (matches!(
            self.phase,
            SlashesFuryPhase::Armed | SlashesFuryPhase::Charging
        ) || (self.phase == SlashesFuryPhase::Handoff && !self.handoff_returned))
            .then_some(rps.clamp(1, __SLASHES_FURY_RPS))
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

    fn ball_changed(&self, ball: &BallTelemetryDto) -> bool {
        self.ball_id
            .as_deref()
            .is_some_and(|current| ball.ball_id.as_deref() != Some(current))
    }

    fn expired(&self, now: Instant) -> bool {
        let Some(started_at) = self.phase_started_at else {
            return false;
        };
        let limit = match self.phase {
            SlashesFuryPhase::Idle => return false,
            SlashesFuryPhase::Armed => __SLASHES_FURY_ARM_LIMIT,
            SlashesFuryPhase::Charging => __SLASHES_FURY_CHARGE_LIMIT,
            SlashesFuryPhase::Handoff if self.handoff_returned => __SLASHES_FURY_HANDOFF_LIMIT,
            // elapsed time is not evidence that the released ball came back.
            SlashesFuryPhase::Handoff => return false,
        };
        now.saturating_duration_since(started_at) > limit
    }

    fn finish(&mut self, ball: &BallTelemetryDto, now: Instant, departed: bool) {
        self.phase = SlashesFuryPhase::Handoff;
        self.phase_started_at = Some(now);
        self.trigger_grace_until = None;
        self.handoff_departed = departed || slashes_fury_departed(ball);
        self.handoff_returned = false;
        self.handoff_min_distance = ball
            .snapshot_consistent
            .then(|| finite_distance(ball))
            .flatten();
        self.start_burst_remaining = 0;
    }

    fn observe_handoff(&mut self, ball: &BallTelemetryDto) {
        let was_departed = self.handoff_departed;
        self.handoff_departed |= slashes_fury_departed(ball)
            || self.handoff_min_distance.is_some_and(|minimum| {
                finite_distance(ball).is_some_and(|distance| distance > minimum + 0.75)
                    && slashes_fury_outward(ball)
            });
        if ball.snapshot_consistent
            && let Some(distance) = finite_distance(ball)
        {
            self.handoff_min_distance = Some(
                self.handoff_min_distance
                    .map_or(distance, |minimum| minimum.min(distance)),
            );
        }
        if was_departed && slashes_fury_returned(ball) {
            self.handoff_returned = true;
        }
    }

    fn start_armed(&mut self, ball: &BallTelemetryDto, now: Instant, triggered: bool) {
        self.phase = SlashesFuryPhase::Armed;
        self.ball_id = ball.ball_id.clone();
        self.phase_started_at = Some(now);
        self.catch_samples = 0;
        self.counter = ball.slashes_fury_counter;
        self.counter_changed_at = ball.slashes_fury_counter.map(|_| now);
        self.burst_observed = false;
        self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
        self.terminal_counter_sent = None;
        self.trigger_grace_until = triggered.then_some(now + __SLASHES_FURY_TRIGGER_GRACE);
        self.captured = false;
    }

    fn start_charging(&mut self, ball: &BallTelemetryDto, now: Instant) {
        self.phase = SlashesFuryPhase::Charging;
        self.ball_id = ball.ball_id.clone();
        self.phase_started_at = Some(now);
        self.catch_samples = 0;
        self.counter = ball.slashes_fury_counter;
        self.counter_changed_at = ball.slashes_fury_counter.map(|_| now);
        self.burst_observed = false;
        self.counter_observed_at = ball.slashes_fury_counter.map(|_| now);
        self.terminal_counter_sent = None;
        self.trigger_grace_until = None;
        self.captured = slashes_fury_counter_active(ball) || slashes_fury_caught(ball);
        self.start_burst_remaining = __SLASHES_FURY_START_BURST;
    }

    fn observe_counter(&mut self, counter: Option<u8>, now: Instant) {
        let Some(counter) = counter else {
            return;
        };
        if self.counter.is_none_or(|previous| counter >= previous) {
            if self.counter != Some(counter) {
                self.counter_changed_at = Some(now);
            }
            self.counter = Some(counter);
            self.counter_observed_at = Some(now);
        }
    }
}

fn slashes_fury_selected(ball: &BallTelemetryDto) -> bool {
    ball.ability_takeover_name
        .as_deref()
        .map(normalize_ability_name)
        .is_some_and(|name| name == "slashesoffury")
}

fn slashes_fury_armed(ball: &BallTelemetryDto) -> bool {
    ball.ability_takeover_active
        && ball.ability_takeover_policy == "ball_control"
        && slashes_fury_selected(ball)
        && ball.snapshot_consistent
        && ball.ball_id.is_some()
}

fn slashes_fury_counter_active(ball: &BallTelemetryDto) -> bool {
    ball.slashes_fury_counter
        .is_some_and(|counter| counter < 35)
        && ball.real_ball
        && ball.ball_id.is_some()
}

pub(super) fn slashes_fury_input_valid(ball: &BallTelemetryDto) -> bool {
    ball.real_ball
        && ball.ball_id.is_some()
        && ball
            .slashes_fury_counter
            .is_none_or(|counter| counter < __SLASHES_FURY_TERMINAL_COUNT)
        && (ball.snapshot_consistent
            || ball.slashes_fury_triggered
            || slashes_fury_counter_active(ball))
}

fn slashes_fury_session_present(ball: &BallTelemetryDto) -> bool {
    ball.slashes_fury_triggered
        || slashes_fury_counter_active(ball)
        || (slashes_fury_selected(ball)
            && (ball.ability_takeover_active || slashes_fury_caught(ball)))
}

fn slashes_fury_candidate(ball: &BallTelemetryDto) -> bool {
    ball.ability_takeover_policy == "ball_control"
        && slashes_fury_selected(ball)
        && ball.snapshot_consistent
        && ball.ball_id.is_some()
}

fn slashes_fury_caught(ball: &BallTelemetryDto) -> bool {
    ball.snapshot_consistent
        && ball.distance.is_some_and(|distance| {
            distance.is_finite() && distance <= __SLASHES_FURY_CATCH_DISTANCE
        })
        && slashes_fury_relative_speed(ball)
            .is_some_and(|speed| speed.is_finite() && speed <= __SLASHES_FURY_CATCH_SPEED)
}

fn slashes_fury_released(ball: &BallTelemetryDto) -> bool {
    let local_departure = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_some_and(|(from, local)| from == local && !ball.local_target);
    let ball_speed = slashes_fury_ball_speed(ball);
    let measured_departure = slashes_fury_outward(ball)
        && ball
            .closing_speed
            .is_some_and(|speed| speed.is_finite() && speed <= -__SLASHES_FURY_RELEASE_SPEED);
    if slashes_fury_counter_active(ball) && !local_departure && !measured_departure {
        return false;
    }
    let physical_departure = ball_speed.is_some_and(|speed| speed >= __SLASHES_FURY_RELEASE_SPEED)
        && ball
            .closing_speed
            .is_some_and(|speed| speed.is_finite() && speed <= -__SLASHES_FURY_RELEASE_SPEED);
    let separated = ball.distance.is_some_and(|distance| {
        distance.is_finite() && distance >= __SLASHES_FURY_RELEASE_DISTANCE
    }) && ball_speed
        .is_some_and(|speed| speed.is_finite() && speed >= __SLASHES_FURY_RELEASE_SPEED)
        && (!ball.local_target
            || ball
                .closing_speed
                .is_some_and(|speed| speed.is_finite() && speed < 0.0));
    local_departure || measured_departure || physical_departure || separated
}

fn slashes_fury_departed(ball: &BallTelemetryDto) -> bool {
    let local_departure = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_some_and(|(from, local)| from == local && !ball.local_target);
    let physical_departure = finite_distance(ball)
        .is_some_and(|distance| distance >= __SLASHES_FURY_HANDOFF_DEPARTURE_DISTANCE)
        && !ball.local_target
        && slashes_fury_ball_speed(ball).is_some_and(|speed| speed >= __SLASHES_FURY_RELEASE_SPEED);
    local_departure || physical_departure
}

fn slashes_fury_outward(ball: &BallTelemetryDto) -> bool {
    if !ball.snapshot_consistent {
        return false;
    }
    let Some((position, (velocity, player))) = ball
        .relative_position
        .zip(ball.observed_ball_velocity.zip(ball.player_velocity))
    else {
        return false;
    };
    let distance =
        (position.x * position.x + position.y * position.y + position.z * position.z).sqrt();
    let world_radial =
        (position.x * velocity.x + position.y * velocity.y + position.z * velocity.z) / distance;
    let relative_radial = (position.x * (velocity.x - player.x)
        + position.y * (velocity.y - player.y)
        + position.z * (velocity.z - player.z))
        / distance;
    // walking away from a caught ball is not a release.
    distance.is_finite()
        && distance > 0.0
        && world_radial.is_finite()
        && world_radial > __SLASHES_FURY_RELEASE_SPEED
        && relative_radial.is_finite()
        && relative_radial > __SLASHES_FURY_RELEASE_SPEED
}

fn slashes_fury_returned(ball: &BallTelemetryDto) -> bool {
    // command closing can flip before the released ball physically turns.
    let physical_inbound = ball
        .relative_position
        .zip(ball.observed_ball_velocity.zip(ball.player_velocity))
        .is_some_and(|(position, (velocity, player))| {
            let distance =
                (position.x * position.x + position.y * position.y + position.z * position.z)
                    .sqrt();
            let closing = -(position.x * (velocity.x - player.x)
                + position.y * (velocity.y - player.y)
                + position.z * (velocity.z - player.z))
                / distance;
            let world_closing =
                -(position.x * velocity.x + position.y * velocity.y + position.z * velocity.z)
                    / distance;
            let relative_speed = ((velocity.x - player.x).powi(2)
                + (velocity.y - player.y).powi(2)
                + (velocity.z - player.z).powi(2))
            .sqrt();
            distance.is_finite()
                && distance > 0.0
                && closing.is_finite()
                && relative_speed.is_finite()
                && world_closing > __SLASHES_FURY_RELEASE_SPEED
                && closing > __SLASHES_FURY_RELEASE_SPEED
                && closing >= relative_speed * 0.35
        });
    let different_origin = ball
        .from
        .as_deref()
        .zip(ball.local_player.as_deref())
        .is_none_or(|(from, local)| from != local);
    let inbound_phase = matches!(ball.pass_phase.as_str(), "armed" | "committed")
        || ball
            .conservative_tti_ms
            .is_some_and(|tti| tti.is_finite() && tti >= 0.0);
    ball.snapshot_consistent
        && physical_inbound
        && ball.local_target
        && different_origin
        && inbound_phase
        && ball
            .closing_speed
            .is_some_and(|speed| speed.is_finite() && speed > __SLASHES_FURY_RELEASE_SPEED)
}

fn finite_distance(ball: &BallTelemetryDto) -> Option<f32> {
    ball.distance.filter(|distance| distance.is_finite())
}

fn slashes_fury_relative_speed(ball: &BallTelemetryDto) -> Option<f32> {
    slashes_fury_measured_relative_speed(ball).or(ball.speed.filter(|speed| speed.is_finite()))
}

fn slashes_fury_measured_relative_speed(ball: &BallTelemetryDto) -> Option<f32> {
    ball.observed_ball_velocity
        .zip(ball.player_velocity)
        .or_else(|| {
            ball.dribble_position_velocity
                .zip(ball.dribble_local_velocity)
        })
        .map(|(ball_velocity, player_velocity)| {
            let x = ball_velocity.x - player_velocity.x;
            let y = ball_velocity.y - player_velocity.y;
            let z = ball_velocity.z - player_velocity.z;
            (x * x + y * y + z * z).sqrt()
        })
        .filter(|speed| speed.is_finite())
}

fn slashes_fury_ball_speed(ball: &BallTelemetryDto) -> Option<f32> {
    ball.observed_ball_velocity
        .or(ball.dribble_position_velocity)
        .map(|velocity| {
            (velocity.x * velocity.x + velocity.y * velocity.y + velocity.z * velocity.z).sqrt()
        })
        .filter(|speed| speed.is_finite())
}

fn normalize_ability_name(name: &str) -> String {
    name.chars()
        .filter(|value| value.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::games::bladeball::combat::tests::{FakeCalls, FakeInput};

    fn fury_ball() -> BallTelemetryDto {
        BallTelemetryDto {
            ball_id: Some("ball".to_string()),
            real_ball: true,
            local_alive: true,
            local_target: true,
            snapshot_consistent: true,
            distance: Some(30.0),
            speed: Some(20.0),
            ability_takeover_active: true,
            ability_takeover_name: Some("Slashes of Fury".to_string()),
            ability_takeover_policy: "ball_control".to_string(),
            ability_takeover_reason: "ability_trigger_confirmed".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn fury_charges_with_auto_parry_when_general_spam_is_off() {
        let mut settings = AppSettings::default();
        let activity = CombatActivity {
            auto_parry: true,
            ..Default::default()
        };
        assert!(slashes_fury_enabled(&settings, activity));
        let feature =
            CombatEngine::auto_activity(&settings, activity, CombatGuards::default(), None, true);
        assert!(feature.slashes_fury);

        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(1);
        assert!(SlashesFurySpam::default().observe(true, true, &ball, Instant::now()));

        assert!(!slashes_fury_enabled(&settings, CombatActivity::default()));
        settings.auto_spam.slashes_fury = false;
        assert!(!slashes_fury_enabled(&settings, activity));
    }

    #[test]
    fn moving_visible_counter_does_not_release_after_one_click() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(0);
        assert!(state.observe(true, true, &ball, now));
        ball.slashes_fury_counter = Some(1);
        ball.distance = Some(8.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 16.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = ball.observed_ball_velocity;
        ball.closing_speed = Some(-16.0);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(8)));
        assert!(state.charging());
    }

    #[test]
    fn terminal_dispatch_never_exceeds_one_requested_pulse() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(32);
        assert!(state.observe(true, true, &ball, now));
        assert_eq!(state.limit(1, now), 1);
    }

    #[test]
    fn terminal_handoff_recognizes_a_short_physical_return_without_target_edges() {
        let now = Instant::now();
        for case in 0..4 {
            let mut state = SlashesFurySpam::default();
            let mut ball = fury_ball();
            ball.local_player = Some("local".into());
            ball.from = Some("other".into());
            ball.slashes_fury_counter = Some(35);
            ball.distance = Some(2.919267);
            ball.ability_takeover_active = false;
            assert!(!state.observe(true, true, &ball, now));
            assert!(state.blocks_auto_parry());

            ball.distance = Some(7.994594);
            ball.relative_position = Some(crate::shared::math::Vec3 {
                x: 7.6708374,
                y: -1.4596901,
                z: 1.714962,
            });
            ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: 130.51085,
                y: -26.343542,
                z: 119.16977,
            });
            ball.player_velocity = Some(crate::shared::math::Vec3::default());
            match case {
                1 => ball.snapshot_consistent = false,
                2 => {
                    ball.player_velocity = Some(crate::shared::math::Vec3 {
                        x: -130.51085,
                        y: 26.343542,
                        z: -119.16977,
                    });
                    ball.observed_ball_velocity = Some(crate::shared::math::Vec3::default());
                }
                3 => ball.distance = Some(2.919267),
                _ => {}
            }
            assert!(!state.observe(true, true, &ball, now + Duration::from_millis(175)));
            assert!(state.blocks_auto_parry());

            ball.snapshot_consistent = true;
            ball.distance = Some(12.507957);
            ball.relative_position = Some(crate::shared::math::Vec3 {
                x: 9.070297,
                y: -1.783598,
                z: 8.426001,
            });
            ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
                x: -26.35915,
                y: 30.69208,
                z: 8.836474,
            });
            ball.player_velocity = Some(crate::shared::math::Vec3::default());
            ball.closing_speed = Some(17.65623);
            ball.pass_phase = "armed".into();
            ball.conservative_tti_ms = Some(83.62985);
            assert!(!state.observe(true, true, &ball, now + Duration::from_millis(277)));
            assert_eq!(state.blocks_auto_parry(), case != 0, "case {case}");
            assert_eq!(state.blocks_normal_spam(), case != 0, "case {case}");
        }
    }

    #[test]
    fn terminal_counter_seen_first_blocks_automatic_input() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(35);
        ball.ability_takeover_active = false;
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());
        assert!(!state.charging());
    }

    #[test]
    fn brake_waits_for_prior_burst_counter_updates_before_finishing() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(31);
        assert!(state.observe(true, true, &ball, now));
        state.record_input(2);
        for (ms, count) in [(12, 32), (31, 33), (58, 34)] {
            ball.slashes_fury_counter = Some(count);
            let at = now + Duration::from_millis(ms);
            assert!(state.observe(true, true, &ball, at));
            assert_eq!(state.limit(4, at), 0);
        }
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(91)));
        assert_eq!(state.limit(4, now + Duration::from_millis(200)), 0);
        assert!(state.blocks_auto_parry());
    }

    #[test]
    fn settled_counter_still_allows_one_final_click() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(31);
        assert!(state.observe(true, true, &ball, now));
        state.record_input(2);
        ball.slashes_fury_counter = Some(34);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(10)));
        assert_eq!(state.limit(4, now + Duration::from_millis(129)), 0);
        assert_eq!(state.limit(4, now + Duration::from_millis(130)), 1);
        state.record_input(1);
        assert_eq!(state.limit(4, now + Duration::from_secs(1)), 0);
    }

    #[test]
    fn refine_fury_return_rejects_sideways_motion_and_player_chase() {
        let mut ball = fury_ball();
        ball.local_player = Some("local".into());
        ball.from = Some("other".into());
        ball.local_target = true;
        ball.pass_phase = "armed".into();
        ball.closing_speed = Some(46.5474);
        ball.conservative_tti_ms = Some(154.64876);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: -6.181732,
            y: -0.20732689,
            z: 8.851946,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 6.112587,
            y: -40.697033,
            z: -3.7501695,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        assert!(
            !slashes_fury_returned(&ball),
            "vertical motion is not a returned shot"
        );
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3 {
            x: 40.0,
            y: 0.0,
            z: 0.0,
        });
        assert!(
            !slashes_fury_returned(&ball),
            "chasing an outgoing ball is not a return"
        );
        ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
        assert!(slashes_fury_returned(&ball));
    }

    #[test]
    fn terminal_retarget_does_not_accept_outgoing_physical_motion() {
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(35);
        ball.local_player = Some("local".into());
        ball.from = Some("other".into());
        ball.local_target = true;
        ball.pass_phase = "armed".into();
        ball.conservative_tti_ms = Some(63.43925);
        ball.closing_speed = Some(73.90619);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: -6.3936462,
            y: 0.023490906,
            z: 7.423973,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -30.515312,
            y: 0.0,
            z: 40.28078,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        assert!(!slashes_fury_returned(&ball));
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 30.515312,
            y: 0.0,
            z: -40.28078,
        });
        assert!(slashes_fury_returned(&ball));
    }

    #[test]
    fn brake_starts_at_33_and_terminal_holds_until_a_new_return() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        ball.slashes_fury_counter = Some(31);
        assert!(state.observe(true, true, &ball, now));
        assert_eq!(state.limit(4, now), 2);

        ball.slashes_fury_counter = Some(32);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(4)));
        assert_eq!(state.limit(4, now + Duration::from_millis(4)), 1);
        state.record_input(1);
        assert_eq!(state.limit(4, now + Duration::from_millis(5)), 0);

        ball.slashes_fury_counter = Some(33);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(8)));
        assert_eq!(state.limit(4, now + Duration::from_millis(8)), 1);
        state.record_input(1);
        assert_eq!(state.limit(4, now + Duration::from_millis(9)), 0);

        ball.slashes_fury_counter = Some(34);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
        assert_eq!(state.limit(4, now + Duration::from_millis(16)), 1);
        state.record_input(1);

        ball.slashes_fury_counter = Some(35);
        ball.local_player = Some("local".to_string());
        ball.from = Some("local".to_string());
        ball.local_target = false;
        ball.pass_phase = "outbound_proof".to_string();
        ball.distance = Some(30.0);
        ball.closing_speed = Some(-100.0);
        ball.reported_velocity_valid = true;
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.blocks_auto_parry());
        assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);

        ball.from = Some("other".to_string());
        ball.local_target = true;
        ball.pass_phase = "armed".to_string();
        ball.closing_speed = Some(100.0);
        ball.conservative_tti_ms = Some(100.0);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: ball.distance.unwrap(),
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        });
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
        assert!(state.released_handoff());
        assert!(!state.blocks_auto_parry());
    }

    #[test]
    fn released_fury_return_cannot_fire_either_triggerbot() {
        let now = Instant::now();
        let mut engine = CombatEngine::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(34);
        assert!(engine.slashes_fury.observe(true, true, &ball, now));
        ball.slashes_fury_counter = Some(35);
        assert!(
            !engine
                .slashes_fury
                .observe(true, true, &ball, now + Duration::from_millis(40))
        );
        ball.local_player = Some("local".into());
        ball.from = Some("local".into());
        ball.local_target = false;
        assert!(
            !engine
                .slashes_fury
                .observe(true, true, &ball, now + Duration::from_millis(80))
        );
        assert!(!engine.slashes_fury.released_handoff());
        assert!(engine.slashes_fury.blocks_auto_parry());
        for trigger in [&mut engine.triggerbot, &mut engine.ability_triggerbot] {
            assert!(
                !trigger
                    .observe(
                        true,
                        true,
                        ball.ball_id.as_deref(),
                        false,
                        true,
                        true,
                        false,
                        Duration::ZERO,
                        now
                    )
                    .fire
            );
        }
        // captured return: target changed while the ball was still 272 ms from contact.
        ball.local_target = true;
        ball.from = Some("other".into());
        ball.distance = Some(131.49239);
        ball.conservative_tti_ms = Some(272.2712);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: ball.distance.unwrap(),
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(100.0);
        ball.pass_phase = "armed".to_string();
        assert!(
            !engine
                .slashes_fury
                .observe(true, true, &ball, now + Duration::from_millis(432))
        );
        engine.prime_fury_handoff(&ball);
        assert!(!engine.slashes_fury.blocks_auto_parry());
        assert!(!engine.slashes_fury.blocks_normal_spam());
        for trigger in [&mut engine.triggerbot, &mut engine.ability_triggerbot] {
            assert!(
                !trigger
                    .observe(
                        true,
                        true,
                        ball.ball_id.as_deref(),
                        true,
                        true,
                        true,
                        false,
                        Duration::ZERO,
                        now
                    )
                    .fire
            );
            // ending handoff must not replay the consumed target edge later.
            assert!(
                !trigger
                    .observe(
                        true,
                        true,
                        ball.ball_id.as_deref(),
                        true,
                        true,
                        true,
                        false,
                        Duration::ZERO,
                        now + Duration::from_secs(4)
                    )
                    .fire
            );
        }
    }

    #[test]
    fn handoff_timeout_cannot_release_a_slow_outward_ball() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.ability_takeover_active = false;
        ball.slashes_fury_counter = Some(35);
        ball.local_player = Some("local".into());
        ball.from = Some("local".into());
        ball.local_target = false;
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        ball.distance = Some(20.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 50.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());

        ball.slashes_fury_counter = None;
        ball.local_target = true;
        ball.from = Some("opponent".into());
        ball.pass_phase = "armed".into();
        ball.closing_speed = Some(420.0);
        ball.conservative_tti_ms = Some(10.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(4)));
        assert!(state.blocks_auto_parry());
        assert!(state.blocks_normal_spam());

        ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
        ball.closing_speed = Some(50.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(5)));
        assert!(state.released_handoff());
        assert!(!state.blocks_auto_parry());
        assert!(!state.blocks_normal_spam());
    }

    #[test]
    fn lingering_35_keeps_handoff_until_a_return_or_a_new_trigger() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(4)));
        assert!(state.blocks_auto_parry());
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(5)));
        assert!(state.blocks_auto_parry());
        ball.slashes_fury_counter = Some(0);
        ball.slashes_fury_triggered = true;
        assert!(state.observe(true, true, &ball, now + Duration::from_secs(6)));
    }

    fn catch_ball(ball: &mut BallTelemetryDto) {
        ball.distance = Some(3.191_054);
        ball.speed = Some(0.000_930_749_6);
        ball.closing_speed = Some(0.0);
        ball.ability_takeover_active = false;
        ball.ability_takeover_reason = "repeated_sample".to_string();
    }

    fn arm_and_catch(state: &mut SlashesFurySpam, ball: &mut BallTelemetryDto, now: Instant) {
        assert!(!state.observe(true, true, ball, now));
        assert!(state.blocks_auto_parry());
        catch_ball(ball);
        assert!(!state.observe(true, true, ball, now + Duration::from_millis(8)));
        assert!(state.observe(true, true, ball, now + Duration::from_millis(16)));
        assert!(state.charging());
    }

    #[test]
    fn dispatched_inputs_do_not_end_charge_before_release() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        assert_eq!(state.limit(100, now + Duration::from_millis(16)), 100);
        assert!(state.charging());
        assert!(state.observe(true, true, &ball, now + Duration::from_secs(1)));
        assert_eq!(state.limit(100, now + Duration::from_secs(1)), 100);

        ball.local_player = Some("local".to_string());
        ball.from = Some("local".to_string());
        ball.local_target = false;
        ball.slashes_fury_counter = Some(34);
        ball.speed = Some(12.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(1)));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());
    }

    #[test]
    fn terminal_counter_acknowledges_one_completed_pulse_at_a_time() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        for counter in 32..35 {
            ball.slashes_fury_counter = Some(counter);
            let at = now + Duration::from_millis(u64::from(counter) * 40);
            assert!(state.observe(true, true, &ball, at));
            assert_eq!(state.limit(4, at), 1);
            state.record_input(1);
            assert_eq!(state.limit(4, at + Duration::from_millis(39)), 0);
        }
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, now + Duration::from_secs(2)));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());
        assert_eq!(state.limit(4, now + Duration::from_secs(2)), 0);
    }

    #[test]
    fn blocked_terminal_input_does_not_consume_the_last_click() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls {
            partial_events: Some(0),
            ..Default::default()
        }));
        let mut engine = CombatEngine::default();
        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(34);
        assert!(engine.slashes_fury.observe(true, true, &ball, now));
        let pulses = engine.slashes_fury.limit(4, now);
        assert!(
            engine
                .dispatch_spam(
                    CombatOwner::AutoSpam,
                    pulses,
                    ParryType::Keyboard,
                    70,
                    true,
                    1,
                    now,
                    Duration::from_millis(500)
                )
                .is_none()
        );
        assert_eq!(engine.slashes_fury.limit(4, now), 1);
        calls.lock().unwrap().partial_events = None;
        assert!(
            engine
                .dispatch_spam(
                    CombatOwner::AutoSpam,
                    1,
                    ParryType::Keyboard,
                    70,
                    true,
                    1,
                    now,
                    Duration::from_millis(500)
                )
                .is_some()
        );
        assert_eq!(engine.slashes_fury.limit(4, now), 0);
        assert_eq!(calls.lock().unwrap().external2_spam, vec![1, 1]);
    }

    #[test]
    fn exact_ability_edge_waits_for_the_counter_or_physical_catch() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        ball.ability_takeover_active = false;
        ball.slashes_fury_triggered = true;
        assert!(!state.observe(true, true, &ball, now));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());
        assert_eq!(state.limit(4, now), 0);

        ball.slashes_fury_triggered = false;
        ball.local_player = Some("local".to_string());
        ball.from = Some("other".to_string());
        ball.local_target = true;
        ball.distance = Some(20.0);
        ball.speed = Some(100.0);
        ball.closing_speed = Some(100.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(300)));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());

        ball.slashes_fury_counter = Some(10);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(350)));
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(900)));
        assert!(state.charging());
    }

    #[test]
    fn incoming_ball_does_not_look_released_before_the_capture() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        ball.ability_takeover_active = false;
        ball.slashes_fury_triggered = true;
        ball.distance = Some(30.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(100.0);
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());
        assert!(!state.charging());

        ball.slashes_fury_triggered = false;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(300)));
        assert!(!state.charging());
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(601)));
        assert!(!state.blocks_auto_parry());
    }

    #[test]
    fn local_movement_does_not_end_a_captured_fury_ball() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.distance = Some(10.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3::default());
        ball.player_velocity = Some(crate::shared::math::Vec3 {
            x: 16.0,
            y: 0.0,
            z: 0.0,
        });
        ball.closing_speed = Some(-16.0);

        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.charging());
    }

    #[test]
    fn exact_ability_edge_never_dispatches_before_counter_or_catch() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        let mut ball = fury_ball();

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        ball.ability_takeover_active = false;
        ball.slashes_fury_triggered = true;
        assert!(!engine.slashes_fury.observe(true, true, &ball, now));
        assert!(!engine.slashes_fury.charging());
        assert!(engine.slashes_fury.blocks_auto_parry());
        assert_eq!(engine.slashes_fury.limit(4, now), 0);

        ball.slashes_fury_triggered = false;
        ball.slashes_fury_counter = Some(0);
        assert!(
            engine
                .slashes_fury
                .observe(true, true, &ball, now + Duration::from_millis(1))
        );
        ball.slashes_fury_active = true;

        engine.dispatch_cps_spam(
            ball,
            &settings,
            FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            },
            now + Duration::from_millis(1),
            Duration::from_millis(500),
        );

        assert_eq!(
            calls.lock().unwrap().external2_spam,
            vec![__SLASHES_FURY_START_BURST]
        );
    }

    #[test]
    fn visible_counter_arms_when_the_ability_edge_was_missed() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        ball.ability_takeover_active = false;
        ball.ability_takeover_reason = "inactive".to_string();
        ball.snapshot_consistent = false;
        ball.slashes_fury_counter = Some(0);

        assert!(state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());
        assert!(state.charging());
        assert_eq!(state.limit(4, now), 4);
    }

    #[test]
    fn visible_counter_dispatches_before_the_catch_snapshot_settles() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        let settings = AppSettings::default();
        let mut ball = fury_ball();

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        ball.snapshot_consistent = false;
        ball.slashes_fury_counter = Some(0);
        assert!(engine.slashes_fury.observe(true, true, &ball, now));
        ball.slashes_fury_active = true;

        engine.dispatch_cps_spam(
            ball,
            &settings,
            FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            },
            now,
            Duration::from_millis(500),
        );

        assert_eq!(
            calls.lock().unwrap().external2_spam,
            vec![__SLASHES_FURY_START_BURST]
        );
    }

    #[test]
    fn enabled_fury_spam_keeps_the_counter_probe_live_before_the_catch() {
        let mut settings = AppSettings::default();
        settings.auto_spam.slashes_fury = true;

        let activity = CombatEngine::auto_activity(
            &settings,
            CombatActivity {
                auto_spam: true,
                ..Default::default()
            },
            CombatGuards::default(),
            None,
            true,
        );

        assert!(activity.slashes_fury);
        assert!(activity.input_allowed);
    }

    #[test]
    fn missing_counter_keeps_the_physical_release_fallback() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        assert_eq!(state.limit(4, now + Duration::from_millis(20)), 4);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.charging());
    }

    #[test]
    fn q_without_a_catch_or_an_unrelated_ability_never_starts_fury_spam() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut pending = fury_ball();

        assert!(!state.observe(true, true, &pending, now));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());

        assert!(!state.observe(true, true, &pending, now + Duration::from_millis(50)));
        assert!(!state.charging());

        state.reset();
        pending.ability_takeover_name = Some("Infinity".to_string());
        assert!(!state.observe(true, true, &pending, now));
        assert!(!state.blocks_auto_parry());
    }

    #[test]
    fn live_trace_catch_starts_after_two_stationary_samples() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        assert!(!state.observe(true, true, &ball, now));
        catch_ball(&mut ball);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
        assert!(state.blocks_auto_parry());
    }

    #[test]
    fn moving_with_the_caught_ball_still_starts_fury_spam() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        assert!(!state.observe(true, true, &ball, now));
        catch_ball(&mut ball);
        ball.speed = Some(16.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 16.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = ball.observed_ball_velocity;

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
        assert!(state.charging());
    }

    #[test]
    fn moving_after_the_catch_does_not_look_like_a_release() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.speed = Some(16.0);
        ball.observed_ball_velocity = None;
        ball.player_velocity = None;
        ball.dribble_position_velocity = None;
        ball.dribble_local_velocity = None;

        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.charging());
    }

    #[test]
    fn outbound_motion_stops_before_target_replication_changes() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.distance = Some(3.5);
        ball.speed = Some(20.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(-20.0);

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());
        assert!(state.blocks_normal_spam());
        assert!(!state.released_handoff());
        assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);
    }

    #[test]
    fn visible_counter_stops_when_ball_leaves_before_target_changes() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.slashes_fury_counter = Some(1);
        ball.distance = Some(3.5);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 3.5,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(-20.0);

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(!state.charging());
        assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);

        ball.slashes_fury_triggered = true;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(28)));
        assert!(!state.charging());
        assert_eq!(state.limit(4, now + Duration::from_millis(28)), 0);
    }

    #[test]
    fn moving_with_caught_ball_keeps_visible_counter_charging() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.slashes_fury_counter = Some(1);
        ball.distance = Some(3.5);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 3.5,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 20.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = ball.observed_ball_velocity;
        ball.closing_speed = Some(0.0);

        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.charging());
    }

    #[test]
    fn outward_motion_during_charge_does_not_stop_at_29() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.slashes_fury_counter = Some(29);
        ball.distance = Some(4.8);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 4.8,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 11.1,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3 {
            x: -12.1,
            y: 0.0,
            z: 0.0,
        });
        ball.closing_speed = Some(0.0);

        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.charging());
    }

    #[test]
    fn local_departure_stops_before_the_first_released_ball_batch() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.local_player = Some("local".to_string());
        ball.from = Some("local".to_string());
        ball.local_target = false;
        ball.distance = Some(3.1);
        ball.speed = Some(420.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 420.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(0.0);
        ball.slashes_fury_counter = None;

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(!state.charging());
        assert!(state.blocks_auto_parry());
        assert!(!state.released_handoff());
        assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);
    }

    #[test]
    fn stable_physical_catch_recovers_when_the_local_q_edge_is_missed() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        catch_ball(&mut ball);
        ball.ability_takeover_active = false;
        ball.ability_takeover_reason = "motion_observed".to_string();

        assert!(!state.observe(true, true, &ball, now));
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
        assert!(!state.blocks_auto_parry());
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
        assert!(state.charging());
        assert!(state.blocks_auto_parry());
    }

    #[test]
    fn brief_contact_without_a_local_q_edge_does_not_start() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        catch_ball(&mut ball);
        assert!(!state.observe(true, true, &ball, now));
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
        ball.speed = Some(20.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(16)));
        assert!(!state.charging());
        assert!(!state.blocks_auto_parry());
    }

    #[test]
    fn disabling_fury_clears_an_active_transaction() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        assert!(!state.observe(false, true, &ball, now + Duration::from_millis(20)));
        assert!(!state.charging());
        assert!(!state.blocks_normal_spam());
    }

    #[test]
    fn catch_survives_takeover_expiry_and_stops_on_launch() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.local_target = false;
        ball.local_player = Some("local".to_string());

        assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
        ball.from = ball
            .local_player
            .clone()
            .or_else(|| Some("local".to_string()));
        ball.slashes_fury_counter = Some(34);
        ball.speed = Some(12.68);

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
        assert!(state.blocks_auto_parry());
        assert!(state.blocks_normal_spam());
        assert_eq!(state.limit(100, now + Duration::from_millis(32)), 0);
    }

    #[test]
    fn refine_early_fury_release_waits_for_the_physical_return() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        arm_and_catch(&mut state, &mut ball, now);
        ball.local_player = Some("local".into());
        ball.from = Some("local".into());
        ball.local_target = false;
        ball.slashes_fury_counter = Some(34);
        ball.distance = Some(10.0);
        ball.speed = Some(50.0);
        ball.closing_speed = Some(-50.0);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 50.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
        assert!(state.blocks_auto_parry());
        assert!(state.blocks_normal_spam());
        ball.local_target = true;
        ball.from = Some("opponent".into());
        ball.pass_phase = "armed".into();
        ball.closing_speed = Some(420.0);
        ball.conservative_tti_ms = Some(10.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
        assert!(state.blocks_auto_parry());
        ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(50)));
        assert!(state.released_handoff());
        assert!(!state.blocks_auto_parry());
    }

    #[test]
    fn released_handoff_returns_ownership_to_normal_combat() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.local_player = Some("local".to_string());
        ball.from = Some("local".to_string());
        ball.local_target = false;
        ball.speed = Some(180.0);
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: 180.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(-175.0);
        ball.approach_dot = Some(-0.97);
        ball.pass_phase = "outbound_proof".to_string();

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.blocks_auto_parry());
        assert!(state.blocks_normal_spam());
        assert!(!state.released_handoff());

        ball.distance = Some(210.0);
        ball.local_target = true;
        ball.from = Some("other".to_string());
        ball.closing_speed = Some(170.0);
        ball.conservative_tti_ms = Some(260.0);
        ball.pass_phase = "armed".to_string();
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
        assert!(state.blocks_auto_parry());
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: 210.0,
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity.as_mut().unwrap().x = -170.0;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(36)));
        assert!(!state.blocks_auto_parry());
        assert!(!state.blocks_normal_spam());
        assert!(state.released_handoff());
        assert_eq!(
            state.spam_player_distance(Some(18.0), Some(2.0)),
            Some(18.0)
        );
        assert_eq!(state.spam_player_distance(None, Some(2.0)), Some(f32::MAX));

        ball.distance = Some(198.0);
        ball.conservative_tti_ms = Some(186.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
        assert!(!state.blocks_auto_parry());

        ball.distance = Some(62.0);
        ball.conservative_tti_ms = Some(82.0);
        ball.block_cooldown_known = true;
        ball.block_cooldown_active = true;
        ball.cooldown_rescue_available = false;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(48)));
        assert!(!state.blocks_auto_parry());

        ball.distance = Some(52.0);
        ball.conservative_tti_ms = Some(83.0);
        ball.block_cooldown_active = false;
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(56)));
        assert!(!state.blocks_auto_parry());
        assert!(!state.blocks_normal_spam());
    }

    #[test]
    fn terminal_counter_does_not_treat_the_caught_ball_as_returned() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();

        arm_and_catch(&mut state, &mut ball, now);
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
        assert!(state.blocks_auto_parry());

        ball.local_player = Some("local".to_string());
        ball.from = Some("other".to_string());
        ball.local_target = true;
        ball.closing_speed = Some(80.0);
        ball.conservative_tti_ms = Some(48.0);
        ball.approach_dot = Some(0.8);
        ball.pass_phase = "committed".to_string();

        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
        assert!(state.blocks_auto_parry());

        ball.from = Some("local".to_string());
        ball.local_target = false;
        ball.distance = Some(80.0);
        ball.speed = Some(500.0);
        ball.closing_speed = Some(-400.0);
        ball.conservative_tti_ms = None;
        ball.pass_phase = "outbound_proof".to_string();
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
        assert!(state.blocks_auto_parry());
        assert!(!state.released_handoff());

        ball.from = Some("other".to_string());
        ball.local_target = true;
        ball.distance = Some(160.0);
        ball.closing_speed = Some(450.0);
        ball.conservative_tti_ms = Some(190.0);
        ball.relative_position = Some(crate::shared::math::Vec3 {
            x: ball.distance.unwrap(),
            y: 0.0,
            z: 0.0,
        });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.pass_phase = "armed".to_string();
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(48)));
        assert!(!state.blocks_auto_parry());

        ball.distance = Some(55.0);
        ball.conservative_tti_ms = Some(75.0);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(56)));
        assert!(!state.blocks_auto_parry());
        assert!(!state.blocks_normal_spam());
    }

    #[test]
    fn death_focus_loss_and_ball_change_clear_the_transaction() {
        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut changed = fury_ball();

        assert!(!state.observe(true, true, &changed, now));
        changed.ball_id = Some("next-ball".to_string());
        assert!(!state.observe(true, true, &changed, now + Duration::from_millis(1)));
        assert!(!state.blocks_normal_spam());

        let mut state = SlashesFurySpam::default();
        let mut dead = fury_ball();
        assert!(!state.observe(true, true, &dead, now));
        dead.local_alive = false;
        assert!(!state.observe(true, true, &dead, now + Duration::from_millis(1)));
        assert!(!state.blocks_normal_spam());

        let mut state = SlashesFurySpam::default();
        assert!(!state.observe(true, true, &fury_ball(), now));
        assert!(!state.observe(true, false, &fury_ball(), now + Duration::from_millis(1)));
        assert!(!state.blocks_normal_spam());
    }

    #[test]
    fn external2_starts_the_frame_batch_without_using_receipts_as_the_game_counter() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        let mut ball = fury_ball();

        ball.local_target = false;

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        settings.auto_spam.rps = 50;
        settings.auto_spam.slashes_fury_rps = 500;
        engine.auto_spam.rate = settings.auto_spam.rps;
        engine.auto_spam.last_tick = Some(now);
        engine.auto_spam.debt_nanos = 750_000_000;
        arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
        ball.slashes_fury_active = true;

        for tick in 0..20 {
            engine.dispatch_cps_spam(
                ball.clone(),
                &settings,
                FeatureActivity {
                    input_allowed: true,
                    external2_mode: true,
                    ..Default::default()
                },
                now + Duration::from_millis(tick * 16),
                Duration::from_millis(500),
            );
        }

        let calls = calls.lock().unwrap();
        assert_eq!(
            calls.external2_spam.first(),
            Some(&__SLASHES_FURY_START_BURST)
        );
        assert_eq!(calls.external2_spam.len(), 20);
        assert!(calls.external2_spam_holds.iter().all(|hold| *hold == 0));
        assert!(
            calls
                .external2_spam
                .iter()
                .all(|pulses| *pulses == __SLASHES_FURY_START_BURST)
        );
        assert!(
            calls
                .external2_spam_alternating
                .iter()
                .all(|alternate| !alternate)
        );
        assert!(engine.slashes_fury.charging());
    }

    #[test]
    fn fury_does_not_burst_after_a_slow_frame_or_override_the_input_setting() {
        for parry_type in [ParryType::Keyboard, ParryType::Mouse] {
            for rate in [10, 100, 500] {
                let now = Instant::now();
                let calls = Arc::new(Mutex::new(FakeCalls::default()));
                let mut engine = CombatEngine::default();
                engine.input = InputDispatcher::with_sink(
                    Box::new(FakeInput {
                        calls: calls.clone(),
                    }),
                    now,
                );
                let mut settings = AppSettings::default();
                settings.auto_spam.parry_type = parry_type;
                settings.auto_spam.slashes_fury_rps = rate;
                let mut ball = fury_ball();
                arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
                ball.slashes_fury_active = true;
                for elapsed in [0, 2, 16, 18, 20] {
                    engine.dispatch_cps_spam(
                        ball.clone(),
                        &settings,
                        FeatureActivity {
                            input_allowed: true,
                            external2_mode: true,
                            ..Default::default()
                        },
                        now + Duration::from_millis(elapsed),
                        Duration::from_millis(500),
                    );
                }
                let calls = calls.lock().unwrap();
                assert!(
                    calls.external2_spam.iter().all(|pulses| *pulses == 1),
                    "{:?}",
                    calls.external2_spam
                );
                assert!(
                    calls
                        .external2_spam_alternating
                        .iter()
                        .all(|alternate| !alternate)
                );
                assert!(
                    calls
                        .external2_spam_types
                        .iter()
                        .all(|kind| *kind == parry_type)
                );
                assert_eq!(
                    calls.external2_spam.len(),
                    match rate {
                        10 => 1,
                        100 => 3,
                        _ => 5,
                    }
                );
            }
        }
    }

    #[test]
    fn normal_mode_also_starts_with_the_frame_batch() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        let mut ball = fury_ball();

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        settings.auto_spam.slashes_fury_rps = 500;
        arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
        ball.slashes_fury_active = true;

        engine.dispatch_owner(
            ball,
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings,
            FeatureActivity::default(),
            None,
            now + Duration::from_millis(24),
        );

        assert_eq!(calls.lock().unwrap().spam, vec![__SLASHES_FURY_START_BURST]);
    }

    #[test]
    fn failed_start_batch_stays_pending_until_a_batch_is_submitted() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls {
            fail: true,
            ..Default::default()
        }));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        let mut ball = fury_ball();

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        settings.auto_spam.slashes_fury_rps = 500;
        arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
        ball.slashes_fury_active = true;

        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings,
            FeatureActivity::default(),
            None,
            now + Duration::from_millis(24),
        );
        assert_eq!(
            engine.slashes_fury.start_burst_pulses(),
            __SLASHES_FURY_START_BURST
        );

        calls.lock().unwrap().fail = false;
        engine.input.begin_tick(now + Duration::from_millis(124));
        engine.dispatch_owner(
            ball,
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings,
            FeatureActivity::default(),
            None,
            now + Duration::from_millis(124),
        );

        assert_eq!(engine.slashes_fury.start_burst_pulses(), 0);
        assert_eq!(
            calls.lock().unwrap().spam,
            vec![__SLASHES_FURY_START_BURST, __SLASHES_FURY_START_BURST]
        );
    }

    #[test]
    fn partial_start_press_retries_only_after_an_incomplete_click() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls {
            partial_events: Some(1),
            ..Default::default()
        }));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        let mut ball = fury_ball();

        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        settings.auto_spam.slashes_fury_rps = 500;
        arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
        ball.slashes_fury_active = true;

        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings,
            FeatureActivity::default(),
            None,
            now + Duration::from_millis(24),
        );
        assert_eq!(engine.slashes_fury.start_burst_pulses(), 1);

        calls.lock().unwrap().partial_events = None;
        engine.input.begin_tick(now + Duration::from_millis(124));
        engine.dispatch_owner(
            ball,
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            Duration::from_millis(500),
            &settings,
            FeatureActivity::default(),
            None,
            now + Duration::from_millis(124),
        );

        assert_eq!(engine.slashes_fury.start_burst_pulses(), 0);
        assert_eq!(calls.lock().unwrap().spam, vec![1, 1]);
    }

    #[test]
    fn partial_frame_batches_keep_running_without_a_game_counter() {
        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls {
            partial_events: Some(1),
            ..Default::default()
        }));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        let mut ball = fury_ball();

        ball.local_target = false;
        engine.input = InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: calls.clone(),
            }),
            now,
        );
        settings.auto_spam.slashes_fury_rps = 500;
        arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
        ball.slashes_fury_active = true;

        for tick in 0..30 {
            engine.dispatch_cps_spam(
                ball.clone(),
                &settings,
                FeatureActivity {
                    input_allowed: true,
                    external2_mode: true,
                    ..Default::default()
                },
                now + Duration::from_millis(tick * 16),
                Duration::from_millis(500),
            );
        }

        let (requested, completed) = {
            let calls = calls.lock().unwrap();
            let requested = calls.external2_spam.iter().sum::<u32>();
            let completed = calls
                .external2_spam
                .iter()
                .map(|pulses| calls.partial_events.unwrap_or(pulses * 2).min(pulses * 2) / 2)
                .sum::<u32>();
            (requested, completed)
        };
        assert_eq!(requested, 30 * __SLASHES_FURY_START_BURST);
        assert_eq!(completed, 0);
        assert!(engine.slashes_fury.charging());
    }
}
