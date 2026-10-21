#![allow(non_upper_case_globals)]

use super::*;
use super::super::reader::{FractureSample, FractureScope};

const charge_sample_window: Duration = Duration::from_millis(50);

struct Trip {
    address: usize,
    generation: u64,
    position: Vec3,
    observed: Instant,
    local: bool,
    local_seen: bool,
}

#[derive(Default)]
#[cfg(not(test))]
pub(super) struct FractureGuard {
    model: usize,
    previous: Option<FractureSample>,
    active: Option<Instant>,
    trips: Vec<Trip>,
}

#[derive(Default)]
#[cfg(test)]
pub(crate) struct FractureGuard {
    model: usize,
    previous: Option<FractureSample>,
    active: Option<Instant>,
    trips: Vec<Trip>,
}

impl FractureGuard {
    fn observe(&mut self, model: usize, sample: Option<FractureSample>, now: Instant) {

        if self.model != model {

            *self = Self::default();
            self.model = model;

        }
        if self.active.is_some_and(|started| {
            now.checked_duration_since(started)
                .is_none_or(|age| age > DribbleConfig::default().self_deflect_hold_limit)
        }) {
            self.active = None;
        }
        let Some(sample) = sample.filter(|sample| {
            sample.model == model
                && sample.player != 0
                && sample.label != 0
                && now.checked_duration_since(sample.observed).is_some_and(|age| age <= charge_sample_window)
        }) else {

            self.previous = None;
            return;

        };
        if let Some(previous) = self.previous {
            if previous.player != sample.player || previous.label != sample.label {
                self.active = None;
            } else if sample.observed <= previous.observed {
                return;
            } else if sample.count < previous.count
                && sample.observed.duration_since(previous.observed) <= charge_sample_window
            {

                self.active = Some(sample.observed);
                for trip in &mut self.trips {
                    trip.local_seen = trip.local;
                }

            }
        }
        self.previous = Some(sample);

    }

    pub(super) fn motion(&mut self, player: &PlayerState, ball: &BallState, generation: u64, now: Instant) {

        let Some(position) = player.position.filter(|_| player.alive && player.model == self.model) else {
            return;
        };
        if !ball.snapshot_consistent {

            self.trips.retain(|trip| trip.address != ball.address);
            return;

        }
        let local = ball.target == player.name;
        if let Some(trip) = self.trips.iter_mut().find(|trip| trip.address == ball.address) {

            let continuous = trip.generation == generation
                && now
                    .checked_duration_since(trip.observed)
                    .is_some_and(|gap| !gap.is_zero() && gap <= DribbleConfig::default().maximum_gap);
            let relative = sub(ball.position, position);
            // a target change alone can lead the physical deflection.
            if self.active.is_some()
                && continuous
                && trip.local_seen
                && !local
                && !ball.target.is_empty()
                && ball.reported_velocity_valid
                && dot(ball.reported_velocity, relative) > 0.0
                && dot(sub(ball.position, trip.position), relative) > 0.05 * length(relative)
            {
                self.active = None;
            }
            trip.local_seen = if self.active.is_some() && continuous {
                trip.local_seen || local
            } else {
                local
            };
            trip.generation = generation;
            trip.position = ball.position;
            trip.observed = now;
            trip.local = local;

        } else {
            self.trips.push(Trip {
                address: ball.address,
                generation,
                position: ball.position,
                observed: now,
                local,
                local_seen: local,
            });
        }

    }

    pub(super) fn apply(&self, assessment: &mut DribbleAssessment) {

        if self.active.is_some() && !assessment.hold_parry {

            assessment.hold_parry = true;
            assessment.return_ready = false;
            assessment.recommendation = DribbleRecommendation::DeferCurrentCandidate;
            assessment.reason_code = "fracture_secondary_charging";
            assessment.ability_evidence = DribbleAbilityEvidence::Confirmed;

        }

    }

    pub(super) fn count(&self) -> Option<u8> {

        self.previous.map(|sample| sample.count)

    }
}

impl AutoParryEngine {
    fn fracture_enabled(&self, activity: FeatureActivity) -> bool {

        activity.input_allowed
            && !activity.assist
            && self.cooldown.ability_name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("Fracture"))

    }

    pub(super) fn set_fracture_reader(&self, local_player: usize, activity: FeatureActivity) {

        if let Some(reader) = &self.cache.parry_reader {

            let scope = self
                .fracture_enabled(activity)
                .then(|| self.cooldown.player_gui.address.zip(self.cooldown.hotbar.address))
                .flatten()
                .map(|(gui, hotbar)| FractureScope { player: local_player, gui, hotbar });
            reader.set_fracture(scope);

        }

    }

    pub(super) fn update_fracture(
        &mut self,
        local_player: usize,
        player: &PlayerState,
        balls: &[BallState],
        activity: FeatureActivity,
        now: Instant,
    ) {

        if !self.fracture_enabled(activity) {

            self.fracture = FractureGuard::default();
            return;

        }
        // the worker can publish after the frame timestamp.
        let sampled_at = Instant::now().max(now);
        let sample = self
            .cache
            .parry_reader
            .as_ref()
            .and_then(|reader| reader.poll_fracture(player.model, local_player, sampled_at));
        self.fracture.observe(player.model, sample, sampled_at);
        self.fracture.trips.retain(|trip| balls.iter().any(|ball| ball.address == trip.address));

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/engine/fracture.rs"]
mod tests;
