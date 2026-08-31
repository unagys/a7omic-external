use std::collections::HashMap;

use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictAlertSettings;

const __WORLD_MAX_AGE_MS: u64 = 1_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GeneratorState {
    Incomplete,
    Complete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GeneratorCompletedToken {
    pub(super) key: WorldEntityKey,
    pub(super) sequence: u64,
    pub(super) observed_at_ms: u64,
}

#[derive(Default)]
pub(super) struct AlertState {
    baseline_ready: bool,
    generators: HashMap<WorldEntityKey, GeneratorState>,
    last_sequence: u64,
    pending: Option<GeneratorCompletedToken>,
}

impl AlertState {
    pub(super) fn update(
        &mut self,
        settings: ViolenceDistrictAlertSettings,
        world: &WorldSnapshot,
        now_ms: u64,
    ) {
        if !settings.generator_completed {
            self.clear();
            return;
        }
        if world.sequence < self.last_sequence {
            self.clear();
            return;
        }
        if world.sequence == self.last_sequence {
            if !snapshot_is_fresh(world, now_ms) {
                self.invalidate();
            }
            return;
        }

        self.last_sequence = world.sequence;
        if !snapshot_is_fresh(world, now_ms) {
            self.invalidate();
            return;
        }

        let previous = std::mem::take(&mut self.generators);
        let mut next = HashMap::with_capacity(previous.len().max(world.entities.len()));
        let mut completed = None;

        for entity in world.entities.iter() {
            if entity.kind != WorldEntityKind::Generator {
                continue;
            }
            let Some(progress) = entity.generator_progress else {
                continue;
            };
            if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
                continue;
            }

            let old = previous.get(&entity.key).copied();
            let state = if progress == 1.0 {
                if self.baseline_ready && old == Some(GeneratorState::Incomplete) {
                    completed = Some(completed.map_or(entity.key, |key: WorldEntityKey| {
                        if (key.address, key.generation)
                            <= (entity.key.address, entity.key.generation)
                        {
                            key
                        } else {
                            entity.key
                        }
                    }));
                }
                GeneratorState::Complete
            } else if old == Some(GeneratorState::Complete) {
                GeneratorState::Complete
            } else {
                GeneratorState::Incomplete
            };
            next.insert(entity.key, state);
        }

        self.generators = next;
        self.baseline_ready = true;
        if self.pending.is_some_and(|token| {
            token.sequence > world.sequence
                || token.observed_at_ms > world.updated_at_ms
                || self.generators.get(&token.key) != Some(&GeneratorState::Complete)
        }) {
            self.pending = None;
        }
        if self.pending.is_none() {
            if let Some(key) = completed {
                self.pending = Some(GeneratorCompletedToken {
                    key,
                    sequence: world.sequence,
                    observed_at_ms: world.updated_at_ms,
                });
            }
        }
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn take_generator_completed(&mut self) -> Option<GeneratorCompletedToken> {
        self.pending.take()
    }

    fn invalidate(&mut self) {
        self.baseline_ready = false;
        self.generators.clear();
        self.pending = None;
    }
}

pub(super) fn snapshot_is_fresh(world: &WorldSnapshot, now_ms: u64) -> bool {
    world.sequence != 0
        && world.updated_at_ms != 0
        && world.updated_at_ms <= now_ms
        && now_ms - world.updated_at_ms <= __WORLD_MAX_AGE_MS
}
