use std::collections::HashMap;
use std::sync::Arc;

use crate::services::signal::Signal;

use super::{PlayerKey, PlayerMotionSample, PlayerService, PlayerValueChanged, SampleTime};

impl PlayerService {
    pub(crate) fn commit_motion(&mut self, samples: &[PlayerMotionSample], sample_time: SampleTime) {

        if samples.is_empty() {
            return;
        }

        let mut sequence = self.sequence;
        let mut changed = false;
        let mut sampled = false;
        let updated_at_ms = sample_time.unix_ms;

        for sample in samples {

            let Some(&slot) = self.indices.get(&sample.key.player_address) else {
                continue;
            };

            if self.snapshot.players[slot].key != sample.key
                || self.snapshot.players[slot].character_address != sample.character_address
                || self.snapshot.players[slot].parts_generation != sample.parts_generation
                || self.snapshot.players[slot].sample_time.is_some_and(|previous| sample_time.id <= previous.id)
            {
                continue;
            }

            if !sampled {

                self.sequence = self.sequence.wrapping_add(1);
                sequence = self.sequence;
                sampled = true;

            }
            // readers retain immutable generations; uniquely owned payloads need no clone.
            let player = &mut Arc::make_mut(&mut self.snapshot.players)[slot];

            let key = player.key;
            changed |= emit_change(
                &self.on_player_position_moved,
                key,
                &mut player.position,
                sample.position,
                updated_at_ms,
                sequence,
            );
            changed |= emit_change(
                &self.on_player_velocity_changed,
                key,
                &mut player.root_velocity,
                sample.root_velocity,
                updated_at_ms,
                sequence,
            );

            if player.distance != sample.distance {

                player.distance = sample.distance;
                changed = true;

            }

            for (name, part) in &sample.parts {

                changed |= update_part(&mut player.parts, name, part.position);
                if sample.rotations_requested {
                    changed |= update_part(&mut player.part_rotations, name, part.rotation);
                }

            }

            player.updated_at_ms = updated_at_ms;
            player.sample_time = Some(sample_time);
            player.sequence = sequence;

        }

        if changed || sampled {
            self.publish(updated_at_ms);
        }

    }
}

fn update_part<T: Copy + PartialEq>(parts: &mut HashMap<String, T>, name: &str, value: Option<T>) -> bool {

    match value {

        Some(value) => {

            if let Some(current) = parts.get_mut(name) {

                if *current == value {
                    return false;
                }
                *current = value;

            } else {
                parts.insert(name.to_owned(), value);
            }

            true

        }
        None => parts.remove(name).is_some(),

    }

}

fn emit_change<T: Clone + PartialEq + 'static>(
    signal: &Signal<PlayerValueChanged<T>>,
    player: PlayerKey,
    previous: &mut T,
    current: T,
    updated_at_ms: u64,
    sequence: u64,
) -> bool {

    if *previous == current {
        return false;
    }

    let event = PlayerValueChanged {
        player,
        previous: previous.clone(),
        current: current.clone(),
        updated_at_ms,
        sequence,
    };

    *previous = current;
    signal.emit(&event);
    true

}
