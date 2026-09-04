use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::services::signal::Signal;
use crate::shared::shared_math::Vec3;

use super::*;

#[derive(Default)]
pub(crate) struct WorldService {
    generations: HashMap<usize, u64>,
    sequence: u64,
    snapshot: WorldSnapshot,
    pub on_snapshot_updated: Signal<WorldSnapshot>,
}

impl WorldService {
    #[allow(dead_code)]
    pub(crate) fn snapshot(&self) -> WorldSnapshot {
        self.snapshot.clone()
    }

    pub(crate) fn commit_observation(
        &mut self, observation: WorldObservation, local_position: Vec3, now_ms: u64,
    ) -> Result<(), String> {

        if !observation.fresh(now_ms) {
            return Err("world observation is stale, undated, or future-dated".into());
        }
        if observation.updated_at_ms < self.snapshot.updated_at_ms {
            return Err("world observation predates the current snapshot".into());
        }
        self.commit_observations(observation.entities, local_position, observation.updated_at_ms)

    }

    #[allow(dead_code)]
    pub(crate) fn commit_observations(
        &mut self,
        mut observations: Vec<WorldEntityObservation>,
        local_position: Vec3,
        updated_at_ms: u64,
    ) -> Result<(), String> {
        validate_position(local_position, "local position")?;
        validate_observations(&observations)?;
        observations.sort_by_key(|observation| (observation.kind, observation.address));

        let previous = self
            .snapshot
            .entities
            .iter()
            .map(|entity| (entity.key.address, entity.kind))
            .collect::<HashMap<_, _>>();
        let entities = observations
            .into_iter()
            .map(|observation| {
                let generation = self.generations.entry(observation.address).or_insert(0);
                if previous
                    .get(&observation.address)
                    .is_none_or(|kind| *kind != observation.kind)
                {
                    *generation = generation.wrapping_add(1).max(1);
                }
                WorldEntitySnapshot {
                    key: WorldEntityKey {
                        address: observation.address,
                        generation: *generation,
                    },
                    kind: observation.kind,
                    name: observation.name,
                    position: observation.position,
                    distance: observation.position.distance(local_position),
                    geometry: Arc::from(observation.geometry),
                    occlusion_parts: Arc::from(observation.occlusion_parts),
                    generator_progress: observation
                        .generator_progress
                        .map(|progress| progress.current / progress.maximum),
                    pallet_state: observation.pallet_state,
                }
            })
            .collect::<Vec<_>>();

        self.publish(entities, updated_at_ms);
        Ok(())
    }

    pub(crate) fn clear(&mut self, updated_at_ms: u64) {
        if self.snapshot.entities.is_empty() {
            return;
        }
        self.publish(Vec::new(), updated_at_ms);
    }

    fn publish(&mut self, entities: Vec<WorldEntitySnapshot>, updated_at_ms: u64) {
        self.sequence = self.sequence.wrapping_add(1);
        self.snapshot = WorldSnapshot {
            sequence: self.sequence,
            updated_at_ms,
            entities: Arc::from(entities),
        };
        self.on_snapshot_updated.emit(&self.snapshot);
    }
}

fn validate_observations(observations: &[WorldEntityObservation]) -> Result<(), String> {
    let mut addresses = HashSet::with_capacity(observations.len());
    for observation in observations {
        if observation.address == 0 {
            return Err("world entity address is invalid".to_string());
        }
        if !addresses.insert(observation.address) {
            return Err(format!(
                "world entity address 0x{:x} is duplicated",
                observation.address
            ));
        }
        if observation.name.trim().is_empty() {
            return Err(format!(
                "world entity 0x{:x} has no name",
                observation.address
            ));
        }
        validate_position(observation.position, "world entity position")?;
        for part in &observation.geometry {
            validate_position(part.position, "world part position")?;
            validate_position(part.size, "world part size")?;
            if !part.rotation.data.into_iter().all(f32::is_finite)
                || part.size.x <= 0.0
                || part.size.y <= 0.0
                || part.size.z <= 0.0
            {
                return Err("world part geometry is invalid".to_string());
            }
        }
        match (observation.kind, observation.generator_progress) {
            (WorldEntityKind::Generator, Some(progress)) => validate_progress(progress)?,
            (WorldEntityKind::Generator, None) | (_, None) => {}
            (_, Some(_)) => {
                return Err("generator progress belongs only to generators".to_string());
            }
        }
        match (observation.kind, observation.pallet_state) {
            (WorldEntityKind::Pallet, Some(_)) => {}
            (WorldEntityKind::Pallet, None) => {
                return Err("pallet state is unavailable".to_string());
            }
            (_, None) => {}
            (_, Some(_)) => {
                return Err("pallet state belongs only to pallets".to_string());
            }
        }
    }
    Ok(())
}

fn validate_position(position: Vec3, label: &str) -> Result<(), String> {
    if [position.x, position.y, position.z]
        .into_iter()
        .all(f32::is_finite)
    {
        return Ok(());
    }
    Err(format!("{label} is invalid"))
}

fn validate_progress(progress: GeneratorProgress) -> Result<(), String> {
    if !progress.current.is_finite()
        || !progress.maximum.is_finite()
        || progress.maximum <= 0.0
        || progress.current < 0.0
        || progress.current > progress.maximum
    {
        return Err("generator progress is invalid".to_string());
    }
    Ok(())
}
