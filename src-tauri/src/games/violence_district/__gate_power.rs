use std::collections::HashMap;
use std::sync::Arc;

use crate::games::game_runtime::{GameNotificationKind, GameNotificationRequest};
use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;
use crate::services::world::WorldEntityKey;

#[derive(Clone, Copy, Debug)]
pub(super) struct Gate {
    pub key: WorldEntityKey,
    pub value: usize,
    pub powered: Option<bool>,
}

pub(super) struct Mapping {
    key: WorldEntityKey,
    value: Option<usize>,
}

#[derive(Default)]
pub(super) struct Power {
    states: HashMap<WorldEntityKey, (usize, bool)>,
    sequence: u64,
    pending: Option<(WorldEntityKey, usize, GameNotificationRequest)>,
}

impl Power {
    pub(super) fn update(
        &mut self,
        sample: Option<&[Gate]>,
        keys: &[WorldEntityKey],
        sequence: u64,
        observed_at_ms: u64,
    ) {
        let Some(sample) = sample.filter(|_| sequence != 0 && observed_at_ms != 0) else {
            self.clear();
            return;
        };
        if sequence < self.sequence {
            self.clear();
        }
        self.sequence = sequence;
        self.states
            .retain(|key, _| keys.contains(key) && sample.iter().any(|gate| gate.key == *key));
        let mut entered: Option<Gate> = None;
        for gate in sample {
            if !keys.contains(&gate.key) {
                continue;
            }
            let Some(powered) = gate
                .powered
                .filter(|_| gate.key.address != 0 && gate.key.generation != 0 && gate.value != 0)
            else {
                self.states.remove(&gate.key);
                continue;
            };
            let previous = self.states.insert(gate.key, (gate.value, powered));
            if powered
                && previous == Some((gate.value, false))
                && entered.is_none_or(|current| {
                    (gate.key.address, gate.key.generation)
                        < (current.key.address, current.key.generation)
                })
            {
                entered = Some(*gate);
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(key, value, _)| self.states.get(key) != Some(&(*value, true)))
        {
            self.pending = None;
        }
        if self.pending.is_none()
            && let Some(gate) = entered
        {
            self.pending = Some((
                gate.key,
                gate.value,
                GameNotificationRequest {
                    title: "Exit gates powered",
                    description: "An exit gate changed to its powered state",
                    kind: GameNotificationKind::Info,
                    source_key: gate.key.into(),
                    source_sequence: sequence,
                    observed_at_ms,
                },
            ));
        }
    }

    pub(super) fn clear(&mut self) {
        self.states.clear();
        self.sequence = 0;
        self.pending = None;
    }

    pub(super) fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        self.pending.take().map(|(_, _, notice)| notice)
    }
}

pub(super) fn find(process: &dyn ProcessIo, keys: &[WorldEntityKey]) -> Vec<Mapping> {
    keys.iter()
        .take(32)
        .map(|key| {
            let value = (|| {
                let instance = Instance::new(process, key.address);
                let mut candidates = instance.children().ok()?.into_iter().filter(|child| {
                    child.class().ok().as_deref() == Some("BoolValue")
                        && matches!(child.name().ok().as_deref(), Some("Powered" | "IsPowered"))
                });
                let value = candidates.next()?;
                candidates.next().is_none().then_some(value.address)
            })();
            Mapping { key: *key, value }
        })
        .collect()
}

pub(super) fn read(process: &dyn ProcessIo, mappings: &[Mapping]) -> Arc<[Gate]> {
    mappings
        .iter()
        .map(|mapping| Gate {
            key: mapping.key,
            value: mapping.value.unwrap_or(0),
            powered: read_power(process, mapping),
        })
        .collect::<Vec<_>>()
        .into()
}

fn read_power(process: &dyn ProcessIo, mapping: &Mapping) -> Option<bool> {
    let address = mapping.value?;
    let parent = address.checked_add(offsets::instance::PARENT)?;
    if read_value::<usize>(process, parent).ok()? != mapping.key.address {
        return None;
    }
    let powered =
        match read_value::<u8>(process, address.checked_add(offsets::misc::VALUE)?).ok()? {
            0 => false,
            1 => true,
            _ => return None,
        };
    (read_value::<usize>(process, parent).ok()? == mapping.key.address).then_some(powered)
}

#[cfg(test)]
#[path = "__gate_power_tests.rs"]
mod tests;
