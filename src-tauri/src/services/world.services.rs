#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GeneratorProgress {
    pub current: f32,
    pub maximum: f32,
}

mod world_entity {
    use std::sync::Arc;

    use crate::shared::frame::MeshVertex;
    use crate::shared::shared_math::{Mat3, Vec3};

    use super::GeneratorProgress;

    const __world_max_age_ms: u64 = 1_000;

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) struct GeneratorActivity {
        pub number: Option<u32>,
        pub repairing: Option<u32>,
        pub kicks: Option<u32>,
        pub paused: Option<bool>,
        pub trend: Option<GeneratorTrend>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum GeneratorTrend {
        Rising,
        Falling,
        Steady,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
    #[allow(dead_code)]
    pub(crate) enum WorldEntityKind {
        Generator,
        Pallet,
        Window,
        ExitGate,
        Hook,
        Hatch,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
    pub(crate) enum PalletState {
        Available,
        Dropped,
        Destroyed,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
    pub(crate) struct WorldEntityKey {
        pub address: usize,
        pub generation: u64,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct WorldMeshTriangle {
        pub vertices: [u32; 3],
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) struct WorldMeshEdge {
        pub vertices: [u32; 2],
        pub faces: [u32; 2],
        pub face_count: u8,
        pub crease: bool,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct WorldMeshGeometry {
        pub vertices: Arc<[Vec3]>,
        pub triangles: Arc<[WorldMeshTriangle]>,
        pub edges: Arc<[WorldMeshEdge]>,
        pub render_vertices: Arc<[MeshVertex]>,
        pub render_indices: Arc<[u32]>,
        pub center: Vec3,
        pub extent: Vec3,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct WorldPartGeometry {
        pub address: usize,
        pub position: Vec3,
        pub rotation: Mat3,
        pub size: Vec3,
        pub authored_scale: Option<Vec3>,
        pub mesh_id: Option<u64>,
        pub mesh: Option<Arc<WorldMeshGeometry>>,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct WorldEntityObservation {
        pub address: usize,
        pub kind: WorldEntityKind,
        pub name: String,
        pub position: Vec3,
        pub geometry: Vec<WorldPartGeometry>,
        pub occlusion_parts: Vec<usize>,
        pub generator_progress: Option<GeneratorProgress>,
        pub generator_activity: GeneratorActivity,
        pub pallet_state: Option<PalletState>,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct WorldObservation {
        pub updated_at_ms: u64,
        pub entities: Vec<WorldEntityObservation>,
        pub issues: Vec<String>,
    }

    impl WorldObservation {
        pub(crate) fn fresh(&self, now_ms: u64) -> bool {
            world_time_is_fresh(self.updated_at_ms, now_ms)
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct WorldEntitySnapshot {
        pub key: WorldEntityKey,
        pub kind: WorldEntityKind,
        pub name: String,
        pub position: Vec3,
        pub distance: f32,
        pub geometry: Arc<[WorldPartGeometry]>,
        pub occlusion_parts: Arc<[usize]>,
        pub generator_progress: Option<f32>,
        pub generator_activity: GeneratorActivity,
        pub pallet_state: Option<PalletState>,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct WorldSnapshot {
        pub sequence: u64,
        pub updated_at_ms: u64,
        pub entities: Arc<[WorldEntitySnapshot]>,
    }

    impl WorldSnapshot {
        pub(crate) fn fresh(&self, now_ms: u64) -> bool {
            self.sequence != 0 && world_time_is_fresh(self.updated_at_ms, now_ms)
        }
    }

    fn world_time_is_fresh(updated_at_ms: u64, now_ms: u64) -> bool {
        updated_at_ms != 0
            && updated_at_ms <= now_ms
            && now_ms - updated_at_ms <= __world_max_age_ms
    }
}

mod world_service {
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    use crate::services::signal::Signal;
    use crate::shared::shared_math::Vec3;

    use super::*;

    mod __generator_trend {
        use super::super::{GeneratorProgress, GeneratorTrend};

        const __window_ms: u64 = 500;
        const __max_gap_ms: u64 = 1_000;

        #[derive(Default)]
        pub(super) struct Sample {
            baseline: Option<(GeneratorProgress, u64)>,
            last: Option<u64>,
            trend: Option<GeneratorTrend>,
        }

        impl Sample {
            pub(super) fn update(
                &mut self,
                progress: Option<GeneratorProgress>,
                now_ms: u64,
            ) -> Option<GeneratorTrend> {
                let Some(progress) = progress.filter(|progress| {
                    now_ms != 0
                        && progress.current.is_finite()
                        && progress.maximum.is_finite()
                        && progress.maximum > 0.0
                        && (0.0..=progress.maximum).contains(&progress.current)
                }) else {
                    *self = Self::default();
                    return None;
                };
                if self
                    .last
                    .is_some_and(|last| now_ms < last || now_ms - last > __max_gap_ms)
                {
                    *self = Self::default();
                }
                if self.last == Some(now_ms) {
                    return self.trend;
                }
                self.last = Some(now_ms);
                let Some((baseline, started)) = self.baseline else {
                    self.baseline = Some((progress, now_ms));
                    return None;
                };
                if progress.maximum != baseline.maximum {
                    self.baseline = Some((progress, now_ms));
                    self.trend = None;
                    return None;
                }
                if now_ms - started >= __window_ms {
                    self.trend = Some(if progress.current > baseline.current {
                        GeneratorTrend::Rising
                    } else if progress.current < baseline.current {
                        GeneratorTrend::Falling
                    } else {
                        GeneratorTrend::Steady
                    });
                    self.baseline = Some((progress, now_ms));
                }
                self.trend
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            fn progress(value: f32) -> Option<GeneratorProgress> {
                Some(GeneratorProgress {
                    current: value,
                    maximum: 100.0,
                })
            }

            #[test]
            fn observed_progress_window_distinguishes_rising_falling_and_steady() {
                let mut sample = Sample::default();
                assert_eq!(sample.update(progress(10.0), 1_000), None);
                assert_eq!(sample.update(progress(12.0), 1_100), None);
                assert_eq!(
                    sample.update(progress(12.0), 1_500),
                    Some(GeneratorTrend::Rising)
                );
                assert_eq!(
                    sample.update(progress(12.0), 1_600),
                    Some(GeneratorTrend::Rising)
                );
                assert_eq!(
                    sample.update(progress(8.0), 2_000),
                    Some(GeneratorTrend::Falling)
                );
                assert_eq!(
                    sample.update(progress(8.0), 2_500),
                    Some(GeneratorTrend::Steady)
                );
            }

            #[test]
            fn missing_samples_gaps_and_changed_scale_reset_the_comparison() {
                for reset in [
                    None,
                    progress(f32::NAN),
                    Some(GeneratorProgress {
                        current: 10.0,
                        maximum: 200.0,
                    }),
                ] {
                    let mut sample = Sample::default();
                    sample.update(progress(10.0), 1_000);
                    assert_eq!(
                        sample.update(progress(12.0), 1_500),
                        Some(GeneratorTrend::Rising)
                    );
                    assert_eq!(sample.update(reset, 1_600), None);
                }
                let mut sample = Sample::default();
                sample.update(progress(10.0), 1_000);
                assert_eq!(sample.update(progress(20.0), 2_001), None);
                assert_eq!(
                    sample.update(progress(22.0), 2_501),
                    Some(GeneratorTrend::Rising)
                );
                assert_eq!(sample.update(progress(2.0), 100), None);
            }
        }
    }

    #[derive(Default)]
    pub(crate) struct WorldService {
        generations: HashMap<usize, u64>,
        progress_samples: HashMap<WorldEntityKey, __generator_trend::Sample>,
        generator_numbers: HashMap<WorldEntityKey, u32>,
        next_generator: u32,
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
            &mut self,
            observation: WorldObservation,
            local_position: Vec3,
            now_ms: u64,
        ) -> Result<(), String> {
            if !observation.fresh(now_ms) {
                return Err("world observation is stale, undated, or future-dated".into());
            }
            if observation.updated_at_ms < self.snapshot.updated_at_ms {
                return Err("world observation predates the current snapshot".into());
            }
            self.commit_observations(
                observation.entities,
                local_position,
                observation.updated_at_ms,
            )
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
            if self.snapshot.entities.is_empty() {
                self.generator_numbers.clear();
                self.next_generator = 0;
            }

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
                    let key = WorldEntityKey {
                        address: observation.address,
                        generation: *generation,
                    };
                    let mut activity = observation.generator_activity;
                    activity.number = if observation.kind == WorldEntityKind::Generator {
                        if let Some(number) = self.generator_numbers.get(&key) {
                            Some(*number)
                        } else {
                            self.next_generator = self
                                .next_generator
                                .checked_add(1)
                                .ok_or("generator number overflow")?;
                            self.generator_numbers.insert(key, self.next_generator);
                            Some(self.next_generator)
                        }
                    } else {
                        None
                    };
                    activity.trend = if observation.kind == WorldEntityKind::Generator {
                        self.progress_samples
                            .entry(key)
                            .or_default()
                            .update(observation.generator_progress, updated_at_ms)
                    } else {
                        None
                    };
                    Ok(WorldEntitySnapshot {
                        key,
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
                        generator_activity: activity,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;

            let current = entities
                .iter()
                .filter(|entity| entity.kind == WorldEntityKind::Generator)
                .map(|entity| entity.key)
                .collect::<HashSet<_>>();
            self.progress_samples.retain(|key, _| current.contains(key));
            self.generator_numbers
                .retain(|key, _| current.contains(key));

            self.publish(entities, updated_at_ms);
            Ok(())
        }

        pub(crate) fn clear(&mut self, updated_at_ms: u64) {
            self.progress_samples.clear();
            self.generator_numbers.clear();
            self.next_generator = 0;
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
            if observation.kind != WorldEntityKind::Generator
                && (observation.generator_activity.repairing.is_some()
                    || observation.generator_activity.kicks.is_some())
            {
                return Err("generator activity belongs only to generators".to_string());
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
}

pub(crate) use world_entity::*;
pub(crate) use world_service::WorldService;

#[cfg(test)]
#[path = "world.tests.rs"]
mod world_service_tests;
