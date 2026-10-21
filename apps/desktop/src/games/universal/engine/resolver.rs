use super::*;
use std::borrow::Cow;

#[derive(Default)]
pub(crate) struct VelocityResolver {
    samples: HashMap<PlayerKey, VecDeque<Vec3>>,
}

impl VelocityResolver {
    pub(super) fn sample(&mut self, players: &[PlayerData]) {

        let active = players.iter().map(|player| player.key).collect::<HashSet<_>>();
        self.samples.retain(|key, _| active.contains(key));

        for player in players {

            let Some(velocity) = player.root_velocity else {
                continue;
            };

            let samples = self.samples.entry(player.key).or_default();
            let rejected = samples.len() >= 3 && velocity_is_spike(velocity, median_velocity(samples));
            if !rejected {
                samples.push_back(velocity);
            }

            while samples.len() > 5 {
                samples.pop_front();
            }

        }

    }

    pub(super) fn resolved_players<'a>(&self, players: &'a [PlayerData]) -> Cow<'a, [PlayerData]> {

        let bits =
            |velocity: Option<Vec3>| velocity.map(|value| [value.x.to_bits(), value.y.to_bits(), value.z.to_bits()]);
        let mut velocities = players
            .iter()
            .enumerate()
            .map(|(index, player)| (index, self.resolve(player.key, player.root_velocity)));
        let Some((index, velocity)) =
            velocities.find(|(index, velocity)| bits(players[*index].root_velocity) != bits(*velocity))
        else {
            return Cow::Borrowed(players);
        };

        let mut resolved = players.to_vec();
        resolved[index].root_velocity = velocity;
        for (index, velocity) in velocities {
            resolved[index].root_velocity = velocity;
        }
        Cow::Owned(resolved)

    }

    fn resolve(&self, key: PlayerKey, raw: Option<Vec3>) -> Option<Vec3> {

        let raw = raw?;
        let Some(samples) = self.samples.get(&key) else {
            return Some(raw);
        };

        if samples.len() < 3 {
            return Some(raw);
        }

        Some(median_velocity(samples))

    }
}

pub(super) fn median_velocity(samples: &VecDeque<Vec3>) -> Vec3 {

    Vec3 {
        x: median(samples.iter().map(|sample| sample.x).collect()),
        y: median(samples.iter().map(|sample| sample.y).collect()),
        z: median(samples.iter().map(|sample| sample.z).collect()),
    }

}

fn median(mut values: Vec<f32>) -> f32 {

    values.sort_by(f32::total_cmp);
    values[values.len() / 2]

}

pub(super) fn velocity_is_spike(raw: Vec3, median: Vec3) -> bool {

    let raw_length = length(raw);
    let median_length = length(median);
    median_length > f32::EPSILON && raw_length > median_length * 3.0

}

fn length(value: Vec3) -> f32 {

    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/resolver_tests.rs"]
mod tests;
