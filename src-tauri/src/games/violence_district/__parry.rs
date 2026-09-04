use std::time::{Duration, Instant};

const __REACTION_START_LIMIT: f32 = 0.16;
const __REACTION_EXPIRY: Duration = Duration::from_millis(50);

type AttackGeneration = (usize, u64, u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AttackAnimation {
    pub(crate) id: u64,
    pub(crate) playing: bool,
    pub(crate) time_position: f32,
    pub(crate) speed: f32,
    pub(crate) started_generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ParryFrame {
    pub(crate) animation: Option<AttackAnimation>,
    pub(crate) closing_speed: f32,
    pub(crate) contact_time: Option<f32>,
    pub(crate) dagger_equipped: bool,
    pub(crate) distance: f32,
    pub(crate) facing_dot: f32,
    pub(crate) input_allowed: bool,
    pub(crate) local_is_survivor: bool,
    pub(crate) max_distance: f32,
    pub(crate) network_lead_ms: f32,
    pub(crate) now: Instant,
    pub(crate) reaction_delay_ms: f32,
    pub(crate) threat: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ParryDecision {
    Fire,
    #[default]
    Hold,
}

#[derive(Default)]
pub(crate) struct ParryEngine {
    consumed: Option<AttackGeneration>,
    cancelled: Option<AttackGeneration>,
    current: Option<AttackGeneration>,
    latest_generation: u64,
    pending: Option<Reaction>,
}

struct Reaction {
    due: Instant,
    delay_ms: f32,
    start_position: f32,
    wait_for_motion: bool,
}

impl ParryEngine {
    pub(crate) fn update(&mut self, frame: ParryFrame) -> ParryDecision {
        let Some(animation) = frame.animation else {
            self.cancel();
            return ParryDecision::Hold;
        };
        let generation = (frame.threat, animation.id, animation.started_generation);
        if animation.started_generation < self.latest_generation
            || (animation.started_generation == self.latest_generation
                && self.current.is_some_and(|current| current != generation))
        {
            return ParryDecision::Hold;
        }
        self.latest_generation = animation.started_generation;
        if self.current != Some(generation) {
            self.pending = None;
            self.current = Some(generation);
        }
        if self.consumed == Some(generation) || self.cancelled == Some(generation) {
            return ParryDecision::Hold;
        }
        if !frame.input_allowed
            || !frame.local_is_survivor
            || !frame.dagger_equipped
            || frame.threat == 0
            || animation.id == 0
            || animation.started_generation == 0
            || !animation.playing
            || !animation.time_position.is_finite()
            || animation.time_position < 0.0
            || !animation.speed.is_finite()
            || animation.speed <= 0.0
            || !frame.reaction_delay_ms.is_finite()
            || frame.reaction_delay_ms < 0.0
            || frame.reaction_delay_ms > 500.0
            || !frame.network_lead_ms.is_finite()
            || frame.network_lead_ms < 0.0
            || !frame.distance.is_finite()
            || !frame.max_distance.is_finite()
            || frame.distance <= 0.0
            || frame.distance > frame.max_distance
            || !frame.facing_dot.is_finite()
            || frame.facing_dot < 0.35
        {
            self.cancel();
            return ParryDecision::Hold;
        }

        let Some(contact_time) = frame.contact_time else {
            return self.react(frame, animation);
        };

        if !contact_time.is_finite()
            || contact_time <= 0.0
            || !frame.closing_speed.is_finite()
            || (frame.closing_speed <= 0.5 && frame.distance > frame.max_distance * 0.55)
        {
            self.cancel();
            return ParryDecision::Hold;
        }
        let remaining_ms = (contact_time - animation.time_position) / animation.speed * 1_000.0;
        let lead_ms = (frame.network_lead_ms - frame.reaction_delay_ms).max(0.0);
        if !remaining_ms.is_finite() || remaining_ms > lead_ms || remaining_ms < -45.0 {
            return ParryDecision::Hold;
        }

        ParryDecision::Fire
    }

    fn react(&mut self, frame: ParryFrame, animation: AttackAnimation) -> ParryDecision {
        if self.pending.is_none() {
            if animation.time_position > __REACTION_START_LIMIT {
                self.cancel();
                return ParryDecision::Hold;
            }
            let delay_ms = (frame.reaction_delay_ms - frame.network_lead_ms).max(0.0);
            // latch the lead once; a later ping sample must not keep moving this swing's deadline.
            self.pending = Some(Reaction {
                due: frame.now + Duration::from_secs_f32(delay_ms / 1_000.0),
                delay_ms: frame.reaction_delay_ms,
                start_position: animation.time_position,
                wait_for_motion: delay_ms > 0.0,
            });
        }
        let pending = self.pending.as_ref().unwrap();
        if pending.delay_ms != frame.reaction_delay_ms
            || frame.now > pending.due + __REACTION_EXPIRY
        {
            self.cancel();
            return ParryDecision::Hold;
        }
        if frame.now < pending.due
            || (pending.wait_for_motion && animation.time_position <= pending.start_position)
        {
            return ParryDecision::Hold;
        }
        ParryDecision::Fire
    }

    pub(crate) fn commit(&mut self, threat: usize, animation: AttackAnimation) {
        self.consumed = Some((threat, animation.id, animation.started_generation));
        self.pending = None;
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn cancel(&mut self) {
        self.cancelled = self.current;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_attack_cannot_rearm_after_a_newer_swing() {
        let mut engine = ParryEngine::default();
        let mut first = frame(0.02);
        first.contact_time = None;
        assert_eq!(engine.update(first), ParryDecision::Fire);
        engine.commit(first.threat, first.animation.unwrap());
        let mut next = first;
        next.animation.as_mut().unwrap().started_generation += 1;
        assert_eq!(engine.update(next), ParryDecision::Fire);
        engine.commit(next.threat, next.animation.unwrap());
        assert_eq!(engine.update(first), ParryDecision::Hold);
    }

    #[test]
    fn uncalibrated_swing_reacts_once_after_the_configured_delay() {
        let mut engine = ParryEngine::default();
        let mut current = frame(0.02);
        current.contact_time = None;
        current.closing_speed = 0.0;
        current.distance = 15.0;
        current.reaction_delay_ms = 40.0;
        current.network_lead_ms = 0.0;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.now += Duration::from_millis(39);
        current.animation.as_mut().unwrap().time_position = 0.059;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.now += Duration::from_millis(1);
        current.animation.as_mut().unwrap().time_position = 0.06;
        assert_eq!(engine.update(current), ParryDecision::Fire);
        assert_eq!(engine.update(current), ParryDecision::Fire);
        engine.commit(current.threat, current.animation.unwrap());
        assert_eq!(engine.update(current), ParryDecision::Hold);
    }

    #[test]
    fn a_cancelled_or_expired_reaction_cannot_replay_the_same_swing() {
        for interruption in 0..5 {
            let mut engine = ParryEngine::default();
            let mut current = frame(0.02);
            current.contact_time = None;
            current.reaction_delay_ms = 40.0;
            current.network_lead_ms = 0.0;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            let mut interrupted = current;
            match interruption {
                0 => interrupted.input_allowed = false,
                1 => interrupted.dagger_equipped = false,
                2 => interrupted.facing_dot = -1.0,
                3 => interrupted.now += Duration::from_millis(100),
                _ => engine.cancel(),
            }
            assert_eq!(engine.update(interrupted), ParryDecision::Hold);
            current.now += Duration::from_millis(40);
            current.animation.as_mut().unwrap().time_position = 0.06;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.animation.as_mut().unwrap().started_generation += 1;
            current.animation.as_mut().unwrap().time_position = 0.02;
            assert_eq!(engine.update(current), ParryDecision::Hold);
            current.now += Duration::from_millis(40);
            current.animation.as_mut().unwrap().time_position = 0.06;
            assert_eq!(engine.update(current), ParryDecision::Fire);
        }
    }

    #[test]
    fn late_or_stopped_swing_does_not_start_a_reaction() {
        let mut current = frame(0.4);
        current.contact_time = None;
        assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
        current.animation.as_mut().unwrap().time_position = 0.02;
        current.animation.as_mut().unwrap().playing = false;
        assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
    }

    #[test]
    fn reaction_only_swings_use_timing_lead_once_without_extending_the_deadline() {
        let mut engine = ParryEngine::default();
        let mut current = frame(0.02);
        current.contact_time = None;
        current.reaction_delay_ms = 40.0;
        current.network_lead_ms = 20.0;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.now += Duration::from_millis(19);
        current.animation.as_mut().unwrap().time_position = 0.039;
        current.network_lead_ms = 35.0;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.now += Duration::from_millis(1);
        current.animation.as_mut().unwrap().time_position = 0.04;
        assert_eq!(engine.update(current), ParryDecision::Fire);
        engine.commit(current.threat, current.animation.unwrap());
        assert_eq!(engine.update(current), ParryDecision::Hold);
    }

    fn frame(time_position: f32) -> ParryFrame {
        ParryFrame {
            animation: Some(AttackAnimation {
                id: 91,
                playing: true,
                time_position,
                speed: 1.0,
                started_generation: 7,
            }),
            closing_speed: 4.0,
            contact_time: Some(0.5),
            dagger_equipped: true,
            distance: 7.0,
            facing_dot: 0.95,
            input_allowed: true,
            local_is_survivor: true,
            max_distance: 18.0,
            network_lead_ms: 85.0,
            now: Instant::now(),
            reaction_delay_ms: 0.0,
            threat: 0xBEEF,
        }
    }

    #[test]
    fn fires_once_when_attack_reaches_the_predicted_contact_window() {
        let mut engine = ParryEngine::default();

        assert_eq!(engine.update(frame(0.39)), ParryDecision::Hold);
        assert_eq!(engine.update(frame(0.42)), ParryDecision::Fire);
        engine.commit(frame(0.42).threat, frame(0.42).animation.unwrap());
        assert_eq!(engine.update(frame(0.46)), ParryDecision::Hold);
    }

    #[test]
    fn canceled_or_misaligned_attack_never_fires() {
        let mut engine = ParryEngine::default();
        let mut canceled = frame(0.44);
        canceled.animation.as_mut().unwrap().playing = false;
        assert_eq!(engine.update(canceled), ParryDecision::Hold);

        let mut facing_away = frame(0.44);
        facing_away.facing_dot = -0.2;
        assert_eq!(engine.update(facing_away), ParryDecision::Hold);
    }

    #[test]
    fn a_new_animation_generation_rearms_the_parry() {
        let mut engine = ParryEngine::default();
        assert_eq!(engine.update(frame(0.44)), ParryDecision::Fire);
        engine.commit(frame(0.44).threat, frame(0.44).animation.unwrap());

        let mut next = frame(0.44);
        next.animation.as_mut().unwrap().started_generation = 8;
        assert_eq!(engine.update(next), ParryDecision::Fire);
    }

    #[test]
    fn failed_submission_does_not_consume_the_attack() {
        let mut engine = ParryEngine::default();
        let current = frame(0.44);
        assert_eq!(engine.update(current), ParryDecision::Fire);
        assert_eq!(engine.update(current), ParryDecision::Fire);
        engine.commit(current.threat, current.animation.unwrap());
        assert_eq!(engine.update(current), ParryDecision::Hold);
    }

    #[test]
    fn invalid_attack_and_timing_evidence_never_fires() {
        let mut invalid = Vec::new();
        for field in 0..6 {
            let mut current = frame(0.44);
            match field {
                0 => current.animation.as_mut().unwrap().id = 0,
                1 => current.animation.as_mut().unwrap().started_generation = 0,
                2 => current.network_lead_ms = f32::NAN,
                3 => current.network_lead_ms = f32::INFINITY,
                4 => current.reaction_delay_ms = f32::NAN,
                _ => current.reaction_delay_ms = -1.0,
            }
            invalid.push(current);
        }
        for current in invalid {
            assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
        }
    }
}
