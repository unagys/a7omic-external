mod gate_power {
    use std::collections::HashMap;
    use std::sync::Arc;

    use crate::games::game_runtime::{GameNotificationKind, GameNotificationRequest};
    use crate::offsets;
    use crate::process::{ProcessIo, read_value};
    use crate::sdk::Instance;
    use crate::services::world::WorldEntityKey;

    const __max_edge_gap_ms: u64 = 250;

    #[derive(Clone, Copy, Debug)]
    pub(super) struct Gate {
        pub key: WorldEntityKey,
        pub value: usize,
        pub source: u8,
        pub powered: Option<bool>,
    }

    pub(super) struct Mapping {
        key: WorldEntityKey,
        value: Option<usize>,
        parent: Option<usize>,
        ambiguous: bool,
    }

    #[derive(Default)]
    pub(super) struct Power {
        states: HashMap<WorldEntityKey, (usize, u8, bool)>,
        sequence: u64,
        observed_at_ms: u64,
        pending: Option<(WorldEntityKey, usize, u8, GameNotificationRequest)>,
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
            let same_time_changed = observed_at_ms == self.observed_at_ms
                && self.states.iter().any(|(key, state)| {
                    sample
                        .iter()
                        .find(|gate| gate.key == *key)
                        .and_then(|gate| {
                            gate.powered
                                .map(|powered| (gate.value, gate.source, powered))
                        })
                        != Some(*state)
                });
            if sequence < self.sequence
                || observed_at_ms < self.observed_at_ms
                || (self.observed_at_ms != 0 && observed_at_ms.saturating_sub(self.observed_at_ms) > __max_edge_gap_ms)
                || same_time_changed
            {
                self.clear();
            }
            self.sequence = sequence;
            self.observed_at_ms = observed_at_ms;
            self.states.retain(|key, _| keys.contains(key) && sample.iter().any(|gate| gate.key == *key));
            let mut entered: Option<Gate> = None;
            for gate in sample {

                if !keys.contains(&gate.key) {
                    continue;
                }
                let Some(powered) =
                    gate.powered.filter(|_| gate.key.address != 0 && gate.key.generation != 0 && gate.value != 0)
                else {

                    self.states.remove(&gate.key);
                    continue;

                };
                let previous = self.states.insert(gate.key, (gate.value, gate.source, powered));
                if powered
                    && previous == Some((gate.value, gate.source, false))
                    && entered.is_none_or(|current| {
                        (gate.key.address, gate.key.generation) < (current.key.address, current.key.generation)
                    })
                {
                    entered = Some(*gate);
                }

            }
            if self
                .pending
                .as_ref()
                .is_some_and(|(key, value, source, _)| {
                    self.states.get(key) != Some(&(*value, *source, true))
                })
            {
                self.pending = None;
            }
            if self.pending.is_none()
                && let Some(gate) = entered
            {
                self.pending = Some((
                    gate.key,
                    gate.value,
                    gate.source,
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
            self.observed_at_ms = 0;
            self.pending = None;

        }

        pub(super) fn take_notice(&mut self) -> Option<GameNotificationRequest> {

            self.pending.take().map(|(_, _, _, notice)| notice)

        }

        pub(super) fn has_notice(&self) -> bool {

            self.pending.is_some()

        }
    }

    pub(super) fn find(process: &dyn ProcessIo, keys: &[WorldEntityKey]) -> Vec<Mapping> {

        keys.iter()
            .take(32)
            .map(|key| {

                let parent = read_value::<usize>(process, key.address + offsets::instance::__parent)
                    .ok()
                    .filter(|parent| *parent != 0);
                let mut ambiguous = true;
                let value = (|| {

                    let instance = Instance::new(process, key.address);
                    let mut value = None;
                    for child in instance.children().ok()? {

                        let name = child.name().ok()?;
                        if matches!(name.as_str(), "Powered" | "IsPowered") {

                            if value.is_some() || child.class().ok().as_deref() != Some("BoolValue") {
                                return None;
                            }
                            value = Some(child.address);

                        }

                    }
                    ambiguous = false;
                    value

                })();
                Mapping { key: *key, value, parent, ambiguous }

            })
            .collect()

    }

    pub(super) fn read(process: &dyn ProcessIo, mappings: &[Mapping]) -> Arc<[Gate]> {

        mappings
            .iter()
            .map(|mapping| {

                let reading = read_power(process, mapping);
                Gate {
                    key: mapping.key,
                    value: mapping.value.unwrap_or(mapping.key.address),
                    source: reading.map_or(0, |(source, _)| source),
                    powered: reading.map(|(_, powered)| powered),
                }

            })
            .collect::<Vec<_>>()
            .into()

    }

    fn read_power(process: &dyn ProcessIo, mapping: &Mapping) -> Option<(u8, bool)> {

        let root_parent = mapping.key.address.checked_add(offsets::instance::__parent)?;
        if mapping.ambiguous || read_value::<usize>(process, root_parent).ok()? != mapping.parent? {
            return None;
        }
        let sample = || {

            let attributes = Instance::new(process, mapping.key.address).typed_attributes().ok()?;
            let first = attributes.as_ref().and_then(|attributes| attributes.boolean("Powered"));
            let second = attributes.as_ref().and_then(|attributes| attributes.boolean("IsPowered"));
            if attributes.as_ref().is_some_and(|attributes| {
                (attributes.get("Powered").is_some() && first.is_none())
                    || (attributes.get("IsPowered").is_some() && second.is_none())
            }) {
                return None;
            }
            let value = match mapping.value {

                Some(address) => {

                    let instance = Instance::new(process, address);
                    if instance.class().ok().as_deref() != Some("BoolValue")
                        || !matches!(
                        instance.name().ok().as_deref(),
                        Some("Powered" | "IsPowered")
                    )
                        || read_value::<usize>(process, address + offsets::instance::__parent).ok()?
                            != mapping.key.address
                    {
                        return None;
                    }
                    Some(match read_value::<u8>(process, address.checked_add(offsets::misc::__value)?).ok()? {

                        0 => false,
                        1 => true,
                        _ => return None,

                    })

                }
                None => None,

            };
            agree([first, second, value])

        };
        let powered = sample()?;
        (sample() == Some(powered) && read_value::<usize>(process, root_parent).ok()? == mapping.parent?)
            .then_some(powered)

    }

    fn agree(values: [Option<bool>; 3]) -> Option<(u8, bool)> {

        let source = values
            .iter()
            .enumerate()
            .fold(0_u8, |mask, (index, value)| {
                mask | if value.is_some() { 1 << index } else { 0 }
            });
        let mut present = values.into_iter().flatten();
        let value = present.next()?;
        present.all(|other| other == value).then_some((source, value))

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/observation/gate.services/gate_power/inline_tests.rs"]
    mod tests;
}
