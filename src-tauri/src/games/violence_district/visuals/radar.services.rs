pub(crate) mod __radar {
    use super::__radar_types::{actor, finite, point};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    pub(crate) use super::__radar_types::{Actor, Frame, Objective, Special};
    use parking_lot::{Condvar, Mutex};

    use crate::games::game_runtime::GameFrameSource;
    use crate::services::world::WorldSnapshot;
    use crate::settings::ViolenceDistrictRadarSettings;
    use crate::shared::frame::WorldGeometry;
    use crate::shared::latest_slot::LatestSlot;

    use super::__action_types::{current_player, fresh};
    pub(crate) use super::__radar_geometry::Geometry;
    use super::__radar_geometry::Scene;
    use super::player_role::ViolenceDistrictRole;

    mod specials {
        use super::super::__ability_hazard;
        use super::super::__action_types::current_player;
        use super::super::__chase_assist;
        use super::super::__npc;
        use super::super::__radar_types::{Special, finite, point};
        use crate::games::game_runtime::GameFrameSource;
        use crate::services::players::PlayerSnapshot;
        use crate::services::world::{PalletState, WorldEntityKind, WorldSnapshot};
        use crate::shared::shared_math::Vec3;

        #[derive(Clone, Default)]
        pub(crate) struct Sources {
            pub(crate) chase: Option<__chase_assist::Recommendation>,
            pub(crate) hazards: Option<__ability_hazard::Snapshot>,
            pub(crate) npcs: Option<__npc::Snapshot>,
        }

        pub(super) fn collect(
            sources: &Sources,
            source: &GameFrameSource,
            world: Option<&WorldSnapshot>,
            local: &PlayerSnapshot,
            now_ms: u64,
        ) -> Vec<Special> {
            let mut specials = Vec::new();
            if let Some(chase) = sources
                .chase
                .as_ref()
                .filter(|chase| current_chase(chase, source, world, local, now_ms))
            {
                let label = match chase.kind {
                    WorldEntityKind::Pallet => "Chase pallet",
                    WorldEntityKind::Window => "Chase window",
                    _ => "Chase resource",
                };
                specials.push(Special {
                    id: format!("chase:{:x}:{}", chase.key.address, chase.key.generation),
                    source: format!("{:x}", chase.key.address),
                    generation: chase.key.generation,
                    sampled_at_ms: chase.captured_at_ms,
                    kind: "chase",
                    label: format!("{label} estimate +{:.1}s", chase.margin_seconds),
                    allegiance: "neutral",
                    position: point(chase.position),
                });
            }
            if let Some(snapshot) = sources.hazards.as_ref().filter(|snapshot| {
                snapshot.source_data_model != 0
                    && snapshot.source_workspace != 0
                    && snapshot.sequence != 0
                    && snapshot.unavailable.is_none()
                    && fresh_100(snapshot.updated_at_ms, now_ms)
            }) {
                for object in snapshot
                    .objects
                    .iter()
                    .filter(|object| current_hazard(object, snapshot, source, now_ms))
                {
                    let label = match object.kind {
                        __ability_hazard::Kind::StalkerFocus => "Stalker focus",
                        __ability_hazard::Kind::CureFlask => "Cure flask",
                        __ability_hazard::Kind::CureArea => "Cure area",
                        __ability_hazard::Kind::HiddenMark => "Hidden mark",
                        __ability_hazard::Kind::HiddenLeapLanding => "Hidden leap",
                        __ability_hazard::Kind::ObservedSpear => "Observed spear",
                    };
                    specials.push(Special {
                        id: format!("hazard:{:x}:{}", object.address, object.generation),
                        source: format!("{:x}", object.address),
                        generation: object.generation,
                        sampled_at_ms: object.updated_at_ms,
                        kind: "hazard",
                        label: label.into(),
                        allegiance: "unknown",
                        position: point(object.position),
                    });
                }
            }
            if let Some(snapshot) = sources
                .npcs
                .as_ref()
                .filter(|snapshot| snapshot.current(local.character_address, now_ms))
            {
                for npc in snapshot.actors.iter() {
                    let Some(position) = npc_position(npc) else {
                        continue;
                    };
                    specials.push(Special {
                        id: format!("scp:{:x}:{}", npc.address, npc.generation),
                        source: format!("{:x}", npc.address),
                        generation: npc.generation,
                        sampled_at_ms: snapshot.observed_at_ms,
                        kind: "scp",
                        label: npc.name.clone(),
                        allegiance: "unknown",
                        position: point(position),
                    });
                }
            }
            specials
        }

        fn current_chase(
            chase: &__chase_assist::Recommendation,
            source: &GameFrameSource,
            world: Option<&WorldSnapshot>,
            local: &PlayerSnapshot,
            now_ms: u64,
        ) -> bool {
            let Some(world) = world.filter(|world| world.fresh(now_ms)) else {
                return false;
            };
            chase.source_data_model != 0
                && chase.local == local.key
                && chase.character == local.character_address
                && chase.key.address != 0
                && chase.key.generation != 0
                && chase.roster_sequence == source.roster.sequence
                && chase.world_sequence == world.sequence
                && fresh_100(chase.captured_at_ms, now_ms)
                && finite(chase.position)
                && [
                    chase.local_seconds,
                    chase.killer_seconds,
                    chase.margin_seconds,
                ]
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0)
                && world.entities.iter().any(|entity| {
                    entity.key == chase.key
                        && entity.kind == chase.kind
                        && entity.pallet_state != Some(PalletState::Destroyed)
                        && same_position(entity.position, chase.position)
                })
        }

        fn current_hazard(
            object: &__ability_hazard::Object,
            snapshot: &__ability_hazard::Snapshot,
            source: &GameFrameSource,
            now_ms: u64,
        ) -> bool {
            let common = object.address != 0
                && object.generation != 0
                && object.schema != 0
                && !object.observed_name.is_empty()
                && !object.observed_class.is_empty()
                && object.lifecycle_source != 0
                && object.active == Some(true)
                && finite(object.position)
                && object.updated_at_ms == snapshot.updated_at_ms
                && fresh_100(object.updated_at_ms, now_ms)
                && !object.geometry.is_empty()
                && object.geometry.iter().all(|part| {
                    part.address != 0
                        && finite(part.position)
                        && finite(part.size)
                        && part.size.x > 0.0
                        && part.size.y > 0.0
                        && part.size.z > 0.0
                        && part.rotation.data.iter().all(|value| value.is_finite())
                });
            if !common {
                return false;
            }
            if object.kind == __ability_hazard::Kind::ObservedSpear {
                return object.evidence == __ability_hazard::Evidence::RawObserved
                    && object.geometry_meaning == __ability_hazard::GeometryMeaning::VisualOnly
                    && object.schema == __ability_hazard::__observed_spear_schema
                    && object.lifecycle_source == snapshot.source_workspace
                    && object.observed_name.eq_ignore_ascii_case("SpearProjectile")
                    && object.observed_class.as_ref() == "Model"
                    && object.attributes_source == 0
                    && object.owner == Default::default()
                    && object.owner_character == 0
                    && object.owner_source == 0;
            }
            object.evidence == __ability_hazard::Evidence::GameplaySchema
                && object.geometry_meaning == __ability_hazard::GeometryMeaning::GameplayBounds
                && object.attributes_source != 0
                && object.owner.player_address != 0
                && object.owner.generation != 0
                && object.owner_character != 0
                && object.owner_source != 0
                && source.roster.players.iter().any(|player| {
                    player.key == object.owner
                        && player.character_address == object.owner_character
                        && current_player(&source.roster, player, now_ms)
                })
                && object.geometry.iter().all(|part| {
                    part.mesh.as_ref().is_some_and(|mesh| {
                        !mesh.render_vertices.is_empty()
                            && !mesh.render_indices.is_empty()
                            && mesh.render_indices.len() % 3 == 0
                            && mesh
                                .render_indices
                                .iter()
                                .all(|index| (*index as usize) < mesh.render_vertices.len())
                            && finite(mesh.center)
                            && finite(mesh.extent)
                            && mesh.extent.x > 0.0
                            && mesh.extent.y > 0.0
                            && mesh.extent.z > 0.0
                    })
                })
        }

        fn npc_position(npc: &__npc::Actor) -> Option<Vec3> {
            if npc.address == 0 || npc.generation == 0 {
                return None;
            }
            let mut count = 0.0_f32;
            let mut position = Vec3::default();
            for part in npc.geometry.iter().filter(|part| {
                part.address != 0
                    && finite(part.position)
                    && finite(part.size)
                    && part.size.x > 0.0
                    && part.size.y > 0.0
                    && part.size.z > 0.0
            }) {
                position.x += part.position.x;
                position.y += part.position.y;
                position.z += part.position.z;
                count += 1.0;
            }
            if count == 0.0 {
                return None;
            }
            position.x /= count;
            position.y /= count;
            position.z /= count;
            finite(position).then_some(position)
        }

        fn fresh_100(timestamp: u64, now_ms: u64) -> bool {
            timestamp != 0 && timestamp <= now_ms && now_ms - timestamp <= 100
        }

        fn same_position(left: Vec3, right: Vec3) -> bool {
            finite(left)
                && finite(right)
                && (left.x - right.x).abs() <= 0.01
                && (left.y - right.y).abs() <= 0.01
                && (left.z - right.z).abs() <= 0.01
        }
    }
    mod worker {
        use super::{
            __geometry_current, Geometry, Objective, Request, Scene, Snapshot,
            ViolenceDistrictRole, actor, cache, collect_specials, current_player, finite, fresh,
            point,
        };
        use crate::services::world::{WorldEntityKey, WorldEntityKind};
        use crate::shared::latest_slot::LatestSlot;
        use parking_lot::{Condvar, Mutex};
        use std::collections::HashSet;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::Instant;

        #[derive(Default)]
        struct FloorSelection {
            current: Option<f32>,
            pending: Option<(f32, Instant, u8)>,
        }

        #[derive(Default)]
        struct MapSelection {
            current: Option<MapIdentity>,
            pending: Option<(MapIdentity, u64, u8)>,
        }

        struct MapIdentity {
            key: String,
            entities: HashSet<WorldEntityKey>,
        }

        impl MapIdentity {
            fn new(key: &str, entities: impl Iterator<Item = WorldEntityKey>) -> Self {
                Self {
                    key: key.to_owned(),
                    entities: entities.collect(),
                }
            }

            fn matches(&self, key: &str, entities: impl Iterator<Item = WorldEntityKey>) -> bool {
                if self.key == key {
                    return true;
                }
                let mut observed = 0_usize;
                let mut overlap = 0_usize;
                for entity in entities {
                    observed += 1;
                    overlap += usize::from(self.entities.contains(&entity));
                }
                let comparable = observed.min(self.entities.len());
                overlap >= 3 && overlap.saturating_mul(2) >= comparable
            }

            fn merge(&mut self, entities: impl Iterator<Item = WorldEntityKey>) {
                self.entities.extend(entities);
            }
        }

        impl MapSelection {
            fn update<I>(&mut self, candidate: Option<(&str, u64)>, entities: I) -> Option<&str>
            where
                I: Clone + Iterator<Item = WorldEntityKey>,
            {
                let Some((candidate, sequence)) = candidate.filter(|(_, sequence)| *sequence != 0)
                else {
                    return self.current.as_ref().map(|current| current.key.as_str());
                };
                let Some(current) = self.current.as_mut() else {
                    self.current = Some(MapIdentity::new(candidate, entities));
                    self.pending = None;
                    return self.current.as_ref().map(|current| current.key.as_str());
                };
                if current.matches(candidate, entities.clone()) {
                    current.merge(entities);
                    self.pending = None;
                    return self.current.as_ref().map(|current| current.key.as_str());
                }
                let promote = match self.pending.as_mut() {
                    Some((pending, last_sequence, count))
                        if pending.matches(candidate, entities.clone())
                            && sequence > *last_sequence =>
                    {
                        pending.merge(entities);
                        *last_sequence = sequence;
                        *count = count.saturating_add(1);
                        *count >= 3
                    }
                    Some((pending, last_sequence, _))
                        if pending.matches(candidate, entities.clone())
                            && sequence == *last_sequence =>
                    {
                        false
                    }
                    _ => {
                        self.pending = Some((MapIdentity::new(candidate, entities), sequence, 1));
                        false
                    }
                };
                if promote {
                    self.current = self.pending.take().map(|(identity, _, _)| identity);
                }
                self.current.as_ref().map(|current| current.key.as_str())
            }
        }

        impl FloorSelection {
            fn update(
                &mut self,
                candidate: Option<f32>,
                local_y: f32,
                observed_at: Instant,
            ) -> Option<f32> {
                let candidate = candidate.map(|floor| (floor * 2.0).round() * 0.5);
                let Some(current) = self.current else {
                    self.current = candidate;
                    self.pending = None;
                    return self.current;
                };
                if !floor_matches_player(current, local_y) {
                    self.current = candidate;
                    self.pending = None;
                    return self.current;
                }
                let Some(candidate) = candidate else {
                    self.pending = None;
                    return self.current;
                };
                if (candidate - current).abs() <= 1.0 {
                    self.pending = None;
                    return self.current;
                }
                match self.pending.as_mut() {
                    Some((pending, last_observed, count))
                        if *pending == candidate && *last_observed != observed_at =>
                    {
                        *last_observed = observed_at;
                        *count = count.saturating_add(1);
                        if *count >= 2 {
                            self.current = Some(candidate);
                            self.pending = None;
                        }
                    }
                    Some((pending, _, _)) if *pending == candidate => {}
                    _ => self.pending = Some((candidate, observed_at, 1)),
                }
                self.current
            }

            fn current(&self) -> Option<f32> {
                self.current
            }
        }

        fn floor_matches_player(floor: f32, local_y: f32) -> bool {
            floor <= local_y - 0.25 && floor >= local_y - 12.0
        }

        fn select_revision(revision: &mut u64, current: Option<&Geometry>, next: &Geometry) -> u64 {
            if let Some(current) = current.filter(|current| {
                current.revision != 0
                    && current.map_key == next.map_key
                    && current.cache_key == next.cache_key
            }) {
                return current.revision;
            }
            *revision = revision.wrapping_add(1).max(1);
            *revision
        }

        pub(super) fn run(
            input: Arc<LatestSlot<Option<Arc<Request>>>>,
            latest_request: Arc<Mutex<Option<Arc<Request>>>>,
            output: Arc<Mutex<Option<Arc<Snapshot>>>>,
            epoch: Arc<AtomicU64>,
            change: Arc<(Mutex<u64>, Condvar)>,
        ) {
            let mut current_epoch = 0;
            let mut meshes = None;
            let mut scene = Scene::default();
            let mut scene_key = None;
            let mut slice_key = None;
            let mut live_geometry: Option<Arc<Geometry>> = None;
            let mut cached_geometry: Option<Arc<Geometry>> = None;
            let mut cache_selection = None;
            let mut current_map_key = None;
            let mut map_selection = MapSelection::default();
            let mut geometry_at = None;
            let mut revision = 0_u64;
            let mut floor_selection = FloorSelection::default();
            let mut levels: Arc<[f32]> = Arc::from([]);
            let mut levels_key = None;
            loop {
                let Some(request) = input.wait_blocking() else {
                    meshes = None;
                    scene = Scene::default();
                    scene_key = None;
                    live_geometry = None;
                    cached_geometry = None;
                    cache_selection = None;
                    current_map_key = None;
                    map_selection = MapSelection::default();
                    geometry_at = None;
                    slice_key = None;
                    floor_selection = FloorSelection::default();
                    levels_key = None;
                    levels = Arc::from([]);
                    continue;
                };
                if request.epoch != epoch.load(Ordering::Acquire) {
                    continue;
                }
                if current_epoch != request.epoch {
                    current_epoch = request.epoch;
                    meshes = None;
                    scene_key = None;
                    live_geometry = None;
                    cached_geometry = None;
                    cache_selection = None;
                    current_map_key = None;
                    map_selection = MapSelection::default();
                    geometry_at = None;
                    slice_key = None;
                    floor_selection = FloorSelection::default();
                    levels_key = None;
                    levels = Arc::from([]);
                }
                let request = latest_request
                    .lock()
                    .clone()
                    .filter(|latest| latest.epoch == request.epoch)
                    .unwrap_or(request);
                let now = Instant::now();
                let now_ms = crate::shared::time::unix_ms();
                let Some(local) = request.source.local_player.as_deref().filter(|local| {
                    fresh(local.updated_at_ms, now_ms)
                        && local.key.generation != 0
                        && local.character_address != 0
                }) else {
                    continue;
                };
                let Some(position) = local.position.filter(|point| finite(*point)) else {
                    continue;
                };
                let step = request.settings.range * 0.5;
                let center = [
                    (position.x / step).round() * step,
                    (position.z / step).round() * step,
                ];
                let nearby = (
                    center[0].to_bits(),
                    center[1].to_bits(),
                    request.settings.range.to_bits(),
                );
                let selected_map_key = map_selection.update(
                    request
                        .map_key
                        .as_deref()
                        .zip(request.world.as_ref().map(|world| world.sequence)),
                    request
                        .world
                        .iter()
                        .flat_map(|world| world.entities.iter().map(|entity| entity.key)),
                );
                if let Some(map_key) = selected_map_key
                    && current_map_key.as_deref() != Some(map_key)
                {
                    current_map_key = Some(map_key.to_owned());
                    meshes = None;
                    scene = Scene::default();
                    scene_key = None;
                    live_geometry = None;
                    cached_geometry = None;
                    cache_selection = None;
                    geometry_at = None;
                    slice_key = None;
                    floor_selection = FloorSelection::default();
                    levels_key = None;
                    levels = Arc::from([]);
                }
                let next_cache_selection = current_map_key.as_ref().map(|map_key| {
                    (
                        map_key.clone(),
                        nearby,
                        request.settings.auto_floor,
                        request.settings.floor_y.to_bits(),
                    )
                });
                if cache_selection != next_cache_selection {
                    cache_selection = next_cache_selection;
                    cached_geometry = current_map_key.as_ref().and_then(|map_key| {
                        revision = revision.wrapping_add(1).max(1);
                        cache::load(
                            map_key,
                            nearby,
                            position.y,
                            request.settings.auto_floor,
                            request.settings.floor_y,
                            request.epoch,
                            revision,
                        )
                    });
                }
                let sample = request.geometry.as_ref().filter(|sample| {
                    __geometry_current(sample.observed_at, now) && !sample.meshes.is_empty()
                });
                if let Some(sample) = sample {
                    if meshes
                        .as_ref()
                        .is_none_or(|old| !Arc::ptr_eq(old, &sample.meshes))
                    {
                        meshes = Some(Arc::clone(&sample.meshes));
                        scene_key = None;
                        slice_key = None;
                        levels_key = None;
                    }
                    geometry_at = Some(sample.observed_at);
                }
                if geometry_at.is_some_and(|observed_at| __geometry_current(observed_at, now))
                    && let Some(meshes) = meshes.as_ref()
                    && scene_key != Some(nearby)
                {
                    scene = Scene::read_near(meshes, center, request.settings.range);
                    scene_key = Some(nearby);
                    slice_key = None;
                    levels_key = None;
                    levels = Arc::from([]);
                }

                // scene reads can outlive the source position or mesh generation.
                let request = latest_request
                    .lock()
                    .clone()
                    .filter(|latest| latest.epoch == request.epoch)
                    .unwrap_or(request);
                let now = Instant::now();
                let now_ms = crate::shared::time::unix_ms();
                let Some(local) = request.source.local_player.as_deref().filter(|local| {
                    fresh(local.updated_at_ms, now_ms)
                        && local.key.generation != 0
                        && local.character_address != 0
                }) else {
                    continue;
                };
                let Some(position) = local.position.filter(|point| finite(*point)) else {
                    continue;
                };
                if request.epoch != epoch.load(Ordering::Acquire) {
                    continue;
                }
                let step = request.settings.range * 0.5;
                let center = [
                    (position.x / step).round() * step,
                    (position.z / step).round() * step,
                ];
                let nearby = (
                    center[0].to_bits(),
                    center[1].to_bits(),
                    request.settings.range.to_bits(),
                );
                if let Some(sample) = request.geometry.as_ref().filter(|sample| {
                    __geometry_current(sample.observed_at, now) && !sample.meshes.is_empty()
                }) {
                    if meshes
                        .as_ref()
                        .is_some_and(|old| Arc::ptr_eq(old, &sample.meshes))
                    {
                        geometry_at = Some(sample.observed_at);
                    }
                }
                if scene_key == Some(nearby) && geometry_at.is_some() && meshes.is_some() {
                    if levels_key != Some(nearby) {
                        levels = scene.levels(center, request.settings.range).into();
                        levels_key = Some(nearby);
                    }
                    let floor = if request.settings.auto_floor {
                        floor_selection.update(
                            scene.floor_near(position, &levels),
                            position.y,
                            geometry_at.unwrap_or(now),
                        )
                    } else {
                        levels
                            .iter()
                            .copied()
                            .min_by(|left, right| {
                                (left - request.settings.floor_y)
                                    .abs()
                                    .total_cmp(&(right - request.settings.floor_y).abs())
                            })
                            .filter(|level| (level - request.settings.floor_y).abs() <= 0.75)
                    };
                    if let Some(floor) = floor {
                        let floor = (floor * 2.0).round() * 0.5;
                        let key = (
                            center[0].to_bits(),
                            center[1].to_bits(),
                            request.settings.range.to_bits(),
                            floor.to_bits(),
                        );
                        if slice_key != Some(key) {
                            let mut next = scene.slice(center, request.settings.range, floor);
                            next.epoch = request.epoch;
                            next.sampled_at_ms = now_ms.saturating_sub(
                                geometry_at
                                    .and_then(|observed_at| now.checked_duration_since(observed_at))
                                    .map_or(0, |age| age.as_millis() as u64),
                            );
                            cache::finish(
                                &mut next,
                                current_map_key.as_deref().unwrap_or_default(),
                            );
                            next.revision =
                                select_revision(&mut revision, live_geometry.as_deref(), &next);
                            let cache_changed = cached_geometry
                                .as_ref()
                                .is_none_or(|cached| cached.cache_key != next.cache_key);
                            if cache_changed && let Some(map_key) = current_map_key.as_deref() {
                                cache::store(map_key, nearby, &next);
                            }
                            let mut fallback = next.clone();
                            fallback.cached = true;
                            cached_geometry = Some(Arc::new(fallback));
                            live_geometry = Some(Arc::new(next));
                            slice_key = Some(key);
                        }
                    } else {
                        live_geometry = None;
                        cached_geometry = None;
                        slice_key = None;
                    }
                } else {
                    live_geometry = None;
                    geometry_at = None;
                    slice_key = None;
                }
                // slicing can outlive the actor sample too.
                let request = latest_request
                    .lock()
                    .clone()
                    .filter(|latest| latest.epoch == request.epoch)
                    .unwrap_or(request);
                let now_ms = crate::shared::time::unix_ms();
                let Some(local) = request.source.local_player.as_deref().filter(|local| {
                    fresh(local.updated_at_ms, now_ms)
                        && local.key.generation != 0
                        && local.character_address != 0
                }) else {
                    continue;
                };
                let Some(position) = local.position.filter(|point| finite(*point)) else {
                    continue;
                };
                if request.epoch != epoch.load(Ordering::Acquire) {
                    continue;
                }
                let step = request.settings.range * 0.5;
                let center = [
                    (position.x / step).round() * step,
                    (position.z / step).round() * step,
                ];
                let nearby = (
                    center[0].to_bits(),
                    center[1].to_bits(),
                    request.settings.range.to_bits(),
                );
                let visible_live = live_geometry.as_ref().filter(|geometry| {
                    geometry_at.is_some_and(|at| __geometry_current(at, Instant::now()))
                        && scene_key == Some(nearby)
                        && levels_key == Some(nearby)
                        && if request.settings.auto_floor {
                            floor_selection
                                .current()
                                .is_some_and(|floor| floor == geometry.floor_y)
                        } else {
                            levels
                                .iter()
                                .copied()
                                .min_by(|left, right| {
                                    (left - request.settings.floor_y)
                                        .abs()
                                        .total_cmp(&(right - request.settings.floor_y).abs())
                                })
                                .is_some_and(|floor| {
                                    (floor - request.settings.floor_y).abs() <= 0.75
                                        && (floor * 2.0).round() * 0.5 == geometry.floor_y
                                })
                        }
                });
                let cached_current = cached_geometry.as_ref().filter(|geometry| {
                    geometry.map_key == current_map_key.as_deref().unwrap_or_default()
                        && if request.settings.auto_floor {
                            geometry.floor_y <= position.y - 0.25
                                && geometry.floor_y >= position.y - 12.0
                        } else {
                            (geometry.floor_y - request.settings.floor_y).abs() <= 0.75
                        }
                });
                let visible_geometry = visible_live.or(cached_current);
                let visible_geometry_at = visible_live.and(geometry_at);
                let mut actors: Vec<_> = request
                    .source
                    .roster
                    .players
                    .iter()
                    .filter(|player| {
                        super::actor_included(player, local.key, request.settings.enemies_only)
                            && current_player(&request.source.roster, player, now_ms)
                    })
                    .filter(|player| player.position.is_some_and(finite))
                    .map(|player| actor(player, request.settings.style, now_ms))
                    .collect();
                actors.sort_by_key(|actor| actor.role != ViolenceDistrictRole::Killer);
                let objectives = request
                    .world
                    .as_ref()
                    .filter(|world| world.fresh(now_ms))
                    .map(|world| {
                        world
                            .entities
                            .iter()
                            .filter(|entity| entity.key.address != 0 && entity.key.generation != 0)
                            .filter(|entity| finite(entity.position))
                            .filter(|entity| {
                                entity.pallet_state
                                    != Some(crate::services::world::PalletState::Destroyed)
                            })
                            .map(|entity| Objective {
                                id: format!("{:x}:{}", entity.key.address, entity.key.generation),
                                source: format!("{:x}", entity.key.address),
                                generation: entity.key.generation,
                                sampled_at_ms: world.updated_at_ms,
                                number: entity.generator_activity.number,
                                kind: match entity.kind {
                                    WorldEntityKind::Generator => "generator",
                                    WorldEntityKind::Pallet => "pallet",
                                    WorldEntityKind::Window => "window",
                                    WorldEntityKind::ExitGate => "gate",
                                    WorldEntityKind::Hook => "hook",
                                    WorldEntityKind::Hatch => "hatch",
                                },
                                position: point(entity.position),
                                progress: entity.generator_progress.filter(|value| {
                                    value.is_finite() && (0.0..=1.0).contains(value)
                                }),
                                repairing: entity.generator_activity.repairing,
                                kicks: entity.generator_activity.kicks,
                                paused: entity.generator_activity.paused,
                                trend: entity.generator_activity.trend,
                                dropped: entity.pallet_state.map(|state| {
                                    state == crate::services::world::PalletState::Dropped
                                }),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut specials = collect_specials(
                    &request.sources,
                    &request.source,
                    request.world.as_ref(),
                    local,
                    now_ms,
                );
                specials.sort_by(|left, right| {
                    left.kind
                        .cmp(right.kind)
                        .then_with(|| left.id.cmp(&right.id))
                });
                let next = Arc::new(Snapshot {
                    epoch: request.epoch,
                    sampled_at_ms: local.updated_at_ms,
                    map_key: current_map_key.clone().unwrap_or_default(),
                    camera_forward: request.source.camera_forward,
                    geometry_at: visible_geometry_at,
                    geometry: visible_geometry.cloned(),
                    levels: if visible_live.is_some() && levels_key == Some(nearby) {
                        Arc::clone(&levels)
                    } else if let Some(geometry) = cached_current {
                        Arc::from(geometry.levels.clone())
                    } else {
                        Arc::from([])
                    },
                    local: actor(local, request.settings.style, now_ms),
                    actors,
                    objectives,
                    specials,
                    note: if visible_live.is_some() {
                        "Partial map: only observed geometry is shown"
                    } else if cached_current.is_some() {
                        "Cached map is shown while current geometry loads"
                    } else {
                        "No observed floor under the current player"
                    },
                });
                let mut latest = output.lock();
                if request.epoch == epoch.load(Ordering::Acquire) {
                    *latest = Some(next);
                    drop(latest);
                    super::changed(&change);
                }
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;
            use std::time::Duration;

            #[test]
            fn floor_selection_holds_the_map_through_noisy_support() {
                let mut selection = FloorSelection::default();
                let observed = Instant::now();

                assert_eq!(selection.update(Some(28.0), 31.0, observed), Some(28.0));
                assert_eq!(
                    selection.update(None, 31.0, observed + Duration::from_millis(100)),
                    Some(28.0)
                );
                assert_eq!(
                    selection.update(Some(29.5), 32.5, observed + Duration::from_millis(200)),
                    Some(28.0)
                );
                assert_eq!(
                    selection.update(Some(29.5), 32.5, observed + Duration::from_millis(300)),
                    Some(29.5)
                );
                assert_eq!(
                    selection.update(Some(12.0), 15.0, observed + Duration::from_millis(400)),
                    Some(12.0)
                );
            }

            #[test]
            fn map_selection_holds_the_current_map_through_unstable_world_observations() {
                let mut selection = MapSelection::default();
                let current = [1, 2, 3, 4].map(|address| WorldEntityKey {
                    address,
                    generation: 1,
                });
                assert_eq!(
                    selection.update(Some(("map-a", 1)), current.iter().copied()),
                    Some("map-a")
                );
                for (candidate, sequence, addresses) in [
                    ("map-b", 2, [1, 2, 3, 5]),
                    ("map-c", 3, [1, 2, 3, 6]),
                    ("map-c", 4, [1, 2, 3, 7]),
                ] {
                    let entities = addresses.map(|address| WorldEntityKey {
                        address,
                        generation: 1,
                    });
                    assert_eq!(
                        selection.update(Some((candidate, sequence)), entities.iter().copied()),
                        Some("map-a")
                    );
                }

                for (candidate, sequence, expected) in [
                    ("map-d", 5, "map-a"),
                    ("map-e", 6, "map-a"),
                    ("map-f", 7, "map-d"),
                ] {
                    let replacement = [10, 11, 12, 13].map(|address| WorldEntityKey {
                        address,
                        generation: 1,
                    });
                    assert_eq!(
                        selection.update(Some((candidate, sequence)), replacement.iter().copied()),
                        Some(expected)
                    );
                }
            }

            #[test]
            fn unchanged_geometry_keeps_its_revision() {
                let current = Geometry {
                    epoch: 1,
                    revision: 41,
                    map_key: "map".into(),
                    cache_key: "same".into(),
                    floor_y: 28.0,
                    ..Default::default()
                };
                let same = Geometry {
                    epoch: 1,
                    map_key: "map".into(),
                    cache_key: "same".into(),
                    floor_y: 28.0,
                    ..Default::default()
                };
                let changed = Geometry {
                    epoch: 1,
                    map_key: "map".into(),
                    cache_key: "changed".into(),
                    floor_y: 28.0,
                    ..Default::default()
                };
                let mut revision = 41;

                assert_eq!(select_revision(&mut revision, Some(&current), &same), 41);
                assert_eq!(select_revision(&mut revision, Some(&current), &changed), 42);
            }
        }
    }
    pub(crate) use specials::Sources;
    use specials::collect as collect_specials;

    mod cache {
        use super::Geometry;
        use crate::shared::latest_slot::LatestSlot;
        use serde::{Deserialize, Serialize};
        use sha2::{Digest, Sha256};
        use std::fs;
        use std::path::{Path, PathBuf};
        use std::sync::{Arc, OnceLock};

        const __schema: u32 = 1;
        const __max_file_bytes: u64 = 64 * 1024 * 1024;
        const __max_files: usize = 24;
        const __max_total_bytes: u64 = 256 * 1024 * 1024;

        type Nearby = (u32, u32, u32);

        #[derive(Deserialize, Serialize)]
        struct File {
            schema: u32,
            map_key: String,
            center_x: u32,
            center_z: u32,
            range: u32,
            geometries: Vec<Geometry>,
        }

        struct Write {
            map_key: String,
            nearby: Nearby,
            geometry: Geometry,
        }

        pub(super) fn load(
            map_key: &str,
            nearby: Nearby,
            local_y: f32,
            auto_floor: bool,
            floor_y: f32,
            epoch: u64,
            revision: u64,
        ) -> Option<Arc<Geometry>> {
            let path = path(map_key, nearby)?;
            let file = read(&path, map_key, nearby)?;
            let selected = if auto_floor {
                file.geometries
                    .into_iter()
                    .filter(|geometry| {
                        geometry.floor_y <= local_y - 0.25 && geometry.floor_y >= local_y - 12.0
                    })
                    .max_by(|left, right| left.floor_y.total_cmp(&right.floor_y))
            } else {
                file.geometries
                    .into_iter()
                    .filter(|geometry| (geometry.floor_y - floor_y).abs() <= 0.75)
                    .min_by(|left, right| {
                        (left.floor_y - floor_y)
                            .abs()
                            .total_cmp(&(right.floor_y - floor_y).abs())
                    })
            }?;
            let mut selected = selected;
            selected.epoch = epoch;
            selected.revision = revision;
            selected.cached = true;
            Some(Arc::new(selected))
        }

        pub(super) fn store(map_key: &str, nearby: Nearby, geometry: &Geometry) {
            static __writer: OnceLock<Arc<LatestSlot<Arc<Write>>>> = OnceLock::new();
            let input = __writer.get_or_init(|| {
                let input = Arc::new(LatestSlot::<Arc<Write>>::default());
                let worker = Arc::clone(&input);
                let _ = std::thread::Builder::new()
                    .name("a7omic-radar-cache".into())
                    .spawn(move || {
                        loop {
                            write(&worker.wait_blocking());
                        }
                    });
                input
            });
            input.publish(Arc::new(Write {
                map_key: map_key.to_owned(),
                nearby,
                geometry: geometry.clone(),
            }));
        }

        pub(super) fn finish(geometry: &mut Geometry, map_key: &str) {
            geometry.map_key = map_key.to_owned();
            geometry.cached = false;
            geometry.cache_key = content_key(geometry);
        }

        fn write(request: &Write) {
            let Some(path) = path(&request.map_key, request.nearby) else {
                return;
            };
            let mut file = read(&path, &request.map_key, request.nearby).unwrap_or(File {
                schema: __schema,
                map_key: request.map_key.clone(),
                center_x: request.nearby.0,
                center_z: request.nearby.1,
                range: request.nearby.2,
                geometries: Vec::new(),
            });
            file.geometries.retain(|geometry| {
                (geometry.floor_y - request.geometry.floor_y).abs() > 0.01
                    && geometry.cache_key != request.geometry.cache_key
            });
            let mut geometry = request.geometry.clone();
            geometry.epoch = 0;
            geometry.revision = 0;
            geometry.cached = true;
            file.geometries.push(geometry);
            file.geometries
                .sort_by(|left, right| right.sampled_at_ms.cmp(&left.sampled_at_ms));
            file.geometries.truncate(8);
            let Ok(bytes) = serde_json::to_vec(&file) else {
                return;
            };
            if bytes.len() as u64 > __max_file_bytes {
                return;
            }
            let Some(parent) = path.parent() else {
                return;
            };
            if fs::create_dir_all(parent).is_err() {
                return;
            }
            let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
            if fs::write(&temporary, bytes).is_err() {
                let _ = fs::remove_file(temporary);
                return;
            }
            let _ = fs::remove_file(&path);
            if fs::rename(&temporary, &path).is_err() {
                let _ = fs::remove_file(temporary);
                return;
            }
            trim(parent);
        }

        fn read(path: &Path, map_key: &str, nearby: Nearby) -> Option<File> {
            let metadata = fs::metadata(path).ok()?;
            if metadata.len() == 0 || metadata.len() > __max_file_bytes {
                return None;
            }
            let file: File = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
            if file.schema != __schema
                || file.map_key != map_key
                || (file.center_x, file.center_z, file.range) != nearby
                || file.geometries.is_empty()
                || file.geometries.len() > 8
                || file
                    .geometries
                    .iter()
                    .any(|geometry| !valid(geometry, map_key))
            {
                return None;
            }
            Some(file)
        }

        fn valid(geometry: &Geometry, map_key: &str) -> bool {
            geometry.map_key == map_key
                && !geometry.cache_key.is_empty()
                && geometry.cache_key == content_key(geometry)
                && geometry.floor_y.is_finite()
                && geometry.levels.len() <= 512
                && geometry.levels.iter().all(|value| value.is_finite())
                && geometry.bounds.iter().all(|value| value.is_finite())
                && geometry.bounds[2] > geometry.bounds[0]
                && geometry.bounds[3] > geometry.bounds[1]
                && geometry.walls.len() <= 40_000
                && geometry.surfaces.len() + geometry.raised_surfaces.len() <= 30_000
                && geometry.mesh_vertices.len() + geometry.roof_vertices.len() <= 150_000
                && geometry.mesh_indices.len() + geometry.roof_indices.len() <= 300_000
                && geometry.ghost_levels.len() <= 2
                && geometry.ghost_levels.iter().all(|level| {
                    level.floor_y.is_finite()
                        && (level.floor_y - geometry.floor_y).abs() > 0.5
                        && level.walls.len() <= 8_000
                        && level.walls.iter().flatten().all(|value| value.is_finite())
                })
                && geometry
                    .walls
                    .iter()
                    .flatten()
                    .chain(geometry.surfaces.iter().flatten())
                    .chain(geometry.raised_surfaces.iter().flatten())
                    .chain(geometry.mesh_vertices.iter().flatten())
                    .chain(geometry.roof_vertices.iter().flatten())
                    .all(|value| value.is_finite())
                && valid_indices(&geometry.mesh_indices, geometry.mesh_vertices.len())
                && valid_indices(&geometry.roof_indices, geometry.roof_vertices.len())
                && geometry.mesh_top_y.is_none_or(f32::is_finite)
        }

        fn valid_indices(indices: &[u32], vertices: usize) -> bool {
            indices.len() % 3 == 0 && indices.iter().all(|index| (*index as usize) < vertices)
        }

        fn content_key(geometry: &Geometry) -> String {
            let mut hash = Sha256::new();
            hash.update(geometry.map_key.as_bytes());
            hash.update(geometry.floor_y.to_bits().to_le_bytes());
            for value in geometry
                .levels
                .iter()
                .chain(geometry.bounds.iter())
                .chain(geometry.walls.iter().flatten())
                .chain(geometry.surfaces.iter().flatten())
                .chain(geometry.raised_surfaces.iter().flatten())
                .chain(geometry.mesh_vertices.iter().flatten())
                .chain(geometry.roof_vertices.iter().flatten())
            {
                hash.update(value.to_bits().to_le_bytes());
            }
            for value in geometry
                .mesh_indices
                .iter()
                .chain(geometry.roof_indices.iter())
            {
                hash.update(value.to_le_bytes());
            }
            for level in &geometry.ghost_levels {
                hash.update(level.floor_y.to_bits().to_le_bytes());
                for value in level.walls.iter().flatten() {
                    hash.update(value.to_bits().to_le_bytes());
                }
                hash.update([u8::from(level.truncated)]);
            }
            hash.update(
                geometry
                    .mesh_top_y
                    .map(f32::to_bits)
                    .unwrap_or_default()
                    .to_le_bytes(),
            );
            hash.update([u8::from(geometry.partial), u8::from(geometry.truncated)]);
            let digest = hash.finalize();
            digest[..12]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect()
        }

        fn path(map_key: &str, nearby: Nearby) -> Option<PathBuf> {
            if map_key.len() != 33
                || map_key.as_bytes().get(16) != Some(&b'-')
                || !map_key
                    .bytes()
                    .enumerate()
                    .all(|(index, byte)| index == 16 || byte.is_ascii_hexdigit())
            {
                return None;
            }
            root().map(|root| {
                root.join(format!(
                    "v1-{map_key}-{:08x}-{:08x}-{:08x}.json",
                    nearby.0, nearby.1, nearby.2
                ))
            })
        }

        fn root() -> Option<PathBuf> {
            std::env::var_os("LOCALAPPDATA")
                .map(|root| PathBuf::from(root).join("A7OMIC").join("radar_cache"))
        }

        fn trim(root: &Path) {
            let Ok(entries) = fs::read_dir(root) else {
                return;
            };
            let mut files = entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name();
                    let name = name.to_str()?;
                    if !name.starts_with("v1-") || !name.ends_with(".json") {
                        return None;
                    }
                    let metadata = entry.metadata().ok()?;
                    Some((
                        entry.path(),
                        metadata
                            .modified()
                            .ok()
                            .unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                        metadata.len(),
                    ))
                })
                .collect::<Vec<_>>();
            files.sort_by_key(|(_, modified, _)| *modified);
            let mut total = files.iter().map(|(_, _, bytes)| *bytes).sum::<u64>();
            while files.len() > __max_files || total > __max_total_bytes {
                let (path, _, bytes) = files.remove(0);
                if fs::remove_file(path).is_ok() {
                    total = total.saturating_sub(bytes);
                }
            }
        }

        #[test]
        fn cache_key_tracks_map_content_without_runtime_generations() {
            let mut geometry = Geometry {
                epoch: 3,
                revision: 8,
                sampled_at_ms: 1_000,
                floor_y: 12.0,
                levels: vec![0.0, 12.0],
                bounds: [-20.0, -40.0, 20.0, 40.0],
                walls: vec![[-20.0, -40.0, 20.0, 40.0]],
                partial: true,
                ..Default::default()
            };
            finish(&mut geometry, "0000000000000001-0000000000000002");
            let key = geometry.cache_key.clone();
            let mut another_generation = geometry.clone();
            another_generation.epoch = 99;
            another_generation.revision = 101;
            another_generation.sampled_at_ms = 50_000;
            another_generation.cached = true;
            assert_eq!(content_key(&another_generation), key);
            another_generation.walls[0][0] += 1.0;
            assert_ne!(content_key(&another_generation), key);
        }
    }

    static __hub: OnceLock<Hub> = OnceLock::new();
    // geometry scans can take longer than one refresh; actor freshness stays separate.
    const __geometry_max_age: Duration = Duration::from_secs(2);
    const __snapshot_max_age_ms: u64 = 750;

    fn __snapshot_current(sampled_at_ms: u64, now_ms: u64) -> bool {
        sampled_at_ms != 0
            && sampled_at_ms <= now_ms
            && now_ms - sampled_at_ms <= __snapshot_max_age_ms
    }

    fn __same_local(
        current: Option<(usize, usize)>,
        player_address: usize,
        character_address: usize,
    ) -> bool {
        current == Some((player_address, character_address))
    }

    fn map_key(
        source: &GameFrameSource,
        world: Option<&WorldSnapshot>,
        now_ms: u64,
    ) -> Option<String> {
        let place_id = source.place_id.filter(|value| *value != 0)?;
        let world = world.filter(|world| world.fresh(now_ms))?;
        let mut parts = world
            .entities
            .iter()
            .filter(|entity| finite(entity.position))
            .map(|entity| {
                let kind = match entity.kind {
                    crate::services::world::WorldEntityKind::Generator => 1_u8,
                    crate::services::world::WorldEntityKind::Pallet => 2,
                    crate::services::world::WorldEntityKind::Window => 3,
                    crate::services::world::WorldEntityKind::ExitGate => 4,
                    crate::services::world::WorldEntityKind::Hook => 5,
                    crate::services::world::WorldEntityKind::Hatch => 6,
                };
                [
                    i64::from(kind),
                    (entity.position.x * 4.0).round() as i64,
                    (entity.position.y * 4.0).round() as i64,
                    (entity.position.z * 4.0).round() as i64,
                ]
            })
            .collect::<Vec<_>>();
        if parts.len() < 3 {
            return None;
        }
        parts.sort_unstable();
        let mut hash = 0xcbf29ce484222325_u64;
        for value in place_id
            .to_le_bytes()
            .into_iter()
            .chain(parts.iter().flatten().flat_map(|value| value.to_le_bytes()))
        {
            hash ^= u64::from(value);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        Some(format!("{place_id:016x}-{hash:016x}"))
    }

    fn __geometry_current(observed_at: Instant, now: Instant) -> bool {
        now.checked_duration_since(observed_at)
            .is_some_and(|age| age <= __geometry_max_age)
    }

    fn __geometry_requested(current: u64, requested: u64) -> bool {
        current >= requested
    }

    struct Request {
        epoch: u64,
        source: GameFrameSource,
        world: Option<WorldSnapshot>,
        map_key: Option<String>,
        geometry: Option<WorldGeometry>,
        settings: WorkerSettings,
        sources: Sources,
    }

    #[derive(Clone, Copy)]
    struct WorkerSettings {
        range: f32,
        auto_floor: bool,
        floor_y: f32,
        style: crate::settings::ViolenceDistrictRadarStyle,
        enemies_only: bool,
    }

    struct Hub {
        input: Arc<LatestSlot<Option<Arc<Request>>>>,
        latest_request: Arc<Mutex<Option<Arc<Request>>>>,
        output: Arc<Mutex<Option<Arc<Snapshot>>>>,
        identity: Mutex<Option<(usize, usize)>>,
        epoch: Arc<AtomicU64>,
        change: Arc<(Mutex<u64>, Condvar)>,
        thread: Result<JoinHandle<()>, String>,
    }

    struct Snapshot {
        epoch: u64,
        sampled_at_ms: u64,
        map_key: String,
        camera_forward: Option<[f32; 2]>,
        geometry_at: Option<Instant>,
        geometry: Option<Arc<Geometry>>,
        levels: Arc<[f32]>,
        local: Actor,
        actors: Vec<Actor>,
        objectives: Vec<Objective>,
        specials: Vec<Special>,
        note: &'static str,
    }

    impl Hub {
        fn new() -> Self {
            let input = Arc::new(LatestSlot::default());
            let latest_request = Arc::new(Mutex::new(None));
            let output = Arc::new(Mutex::new(None));
            let epoch = Arc::new(AtomicU64::new(0));
            let change = Arc::new((Mutex::new(0), Condvar::new()));
            let worker_input = Arc::clone(&input);
            let worker_latest_request = Arc::clone(&latest_request);
            let worker_output = Arc::clone(&output);
            let worker_epoch = Arc::clone(&epoch);
            let worker_change = Arc::clone(&change);
            let thread = thread::Builder::new()
                .name("a7omic-vd-radar".into())
                .spawn(move || {
                    run(
                        worker_input,
                        worker_latest_request,
                        worker_output,
                        worker_epoch,
                        worker_change,
                    )
                })
                .map_err(|error| format!("Radar geometry worker failed: {error}"));
            Self {
                input,
                latest_request,
                output,
                epoch,
                change,
                thread,
                identity: Mutex::new(None),
            }
        }
    }

    pub(crate) fn publish(
        source: &GameFrameSource,
        world: Option<&WorldSnapshot>,
        geometry: Option<&WorldGeometry>,
        settings: &ViolenceDistrictRadarSettings,
        sources: Sources,
        enemies_only: bool,
    ) {
        if !settings.enabled {
            clear();
            return;
        }
        let Some(local) = source.local_player.as_ref() else {
            return;
        };
        let hub = __hub.get_or_init(Hub::new);
        let mut identity = hub.identity.lock();
        let next = (local.key.player_address, local.character_address);
        if !__same_local(*identity, next.0, next.1) {
            *identity = Some(next);
            hub.epoch.fetch_add(1, Ordering::AcqRel);
            *hub.output.lock() = None;
            *hub.latest_request.lock() = None;
            changed(&hub.change);
        }
        let epoch = hub.epoch.load(Ordering::Acquire);
        drop(identity);
        let map_key = map_key(source, world, crate::shared::time::unix_ms());
        let request = Arc::new(Request {
            epoch,
            source: source.clone(),
            world: world.cloned(),
            map_key,
            geometry: geometry.cloned(),
            settings: WorkerSettings {
                range: settings.range,
                auto_floor: settings.auto_floor,
                floor_y: settings.floor_y,
                style: settings.style,
                enemies_only,
            },
            sources,
        });
        *hub.latest_request.lock() = Some(Arc::clone(&request));
        hub.input.publish(Some(request));
    }

    fn actor_included(
        player: &crate::services::players::PlayerSnapshot,
        local: crate::services::players::PlayerKey,
        enemies_only: bool,
    ) -> bool {
        player.key != local && (!enemies_only || !player.teammate)
    }

    pub(crate) fn clear() {
        let Some(hub) = __hub.get() else {
            return;
        };
        let mut identity = hub.identity.lock();
        if identity.take().is_some() {
            hub.epoch.fetch_add(1, Ordering::AcqRel);
            *hub.output.lock() = None;
            *hub.latest_request.lock() = None;
            hub.input.publish(None);
            changed(&hub.change);
        }
    }

    pub(crate) fn wait_for_frame(after_sequence: u64) {
        let Some(hub) = __hub.get() else {
            return;
        };
        let (version, signal) = &*hub.change;
        let mut version = version.lock();
        while *version <= after_sequence {
            signal.wait(&mut version);
        }
    }

    pub(crate) fn frame() -> Frame {
        let Some(hub) = __hub.get() else {
            return Frame {
                note: "Waiting for current player and map geometry".into(),
                ..Default::default()
            };
        };
        let sequence = *hub.change.0.lock();
        if let Err(error) = &hub.thread {
            return Frame {
                sequence,
                epoch: hub.epoch.load(Ordering::Acquire),
                note: error.clone(),
                dropped_requests: hub.input.dropped(),
                ..Default::default()
            };
        }
        if hub.thread.as_ref().is_ok_and(JoinHandle::is_finished) {
            return Frame {
                sequence,
                epoch: hub.epoch.load(Ordering::Acquire),
                note: "Radar geometry worker stopped".into(),
                dropped_requests: hub.input.dropped(),
                ..Default::default()
            };
        }
        let snapshot = hub.output.lock().clone();
        let Some(snapshot) = snapshot.filter(|snapshot| {
            snapshot.epoch == hub.epoch.load(Ordering::Acquire)
                && __snapshot_current(snapshot.sampled_at_ms, crate::shared::time::unix_ms())
        }) else {
            return Frame {
                sequence,
                epoch: hub.epoch.load(Ordering::Acquire),
                note: "Waiting for a fresh shared player snapshot".into(),
                dropped_requests: hub.input.dropped(),
                ..Default::default()
            };
        };
        let age = snapshot.geometry_at.map(|at| at.elapsed());
        let geometry = snapshot
            .geometry
            .as_ref()
            .filter(|geometry| geometry.cached || age.is_some_and(|age| age <= __geometry_max_age));
        Frame {
            sequence,
            epoch: snapshot.epoch,
            sampled_at_ms: snapshot.sampled_at_ms,
            map_key: snapshot.map_key.clone(),
            camera_forward: snapshot.camera_forward,
            geometry_revision: geometry.map_or(0, |geometry| geometry.revision),
            geometry_cache_key: geometry
                .map_or_else(String::new, |geometry| geometry.cache_key.clone()),
            geometry_age_ms: age.map(|age| age.as_millis() as u64),
            geometry_cached: geometry.is_some_and(|geometry| geometry.cached),
            floor_y: geometry.map(|geometry| geometry.floor_y),
            levels: if geometry.is_some() {
                snapshot.levels.to_vec()
            } else {
                Vec::new()
            },
            local: Some(snapshot.local.clone()),
            actors: snapshot.actors.clone(),
            objectives: snapshot.objectives.clone(),
            specials: snapshot.specials.clone(),
            note: if geometry.is_some_and(|geometry| geometry.cached) {
                "Cached map is shown while current geometry loads"
            } else if geometry.is_some() {
                snapshot.note
            } else {
                "Current geometry is unavailable"
            }
            .into(),
            dropped_requests: hub.input.dropped(),
        }
    }

    pub(crate) fn geometry(revision: u64) -> Option<Geometry> {
        let hub = __hub.get()?;
        let snapshot = hub.output.lock().clone()?;
        if snapshot.epoch != hub.epoch.load(Ordering::Acquire)
            || !__snapshot_current(snapshot.sampled_at_ms, crate::shared::time::unix_ms())
        {
            return None;
        }
        snapshot
            .geometry
            .as_ref()
            .filter(|geometry| {
                geometry.cached
                    || snapshot
                        .geometry_at
                        .is_some_and(|at| at.elapsed() <= __geometry_max_age)
            })
            .filter(|geometry| __geometry_requested(geometry.revision, revision))
            .map(|geometry| {
                let mut geometry = geometry.as_ref().clone();
                geometry.epoch = snapshot.epoch;
                geometry.sampled_at_ms = crate::shared::time::unix_ms().saturating_sub(
                    snapshot
                        .geometry_at
                        .map_or(0, |at| at.elapsed().as_millis() as u64),
                );
                geometry
            })
    }

    fn run(
        input: Arc<LatestSlot<Option<Arc<Request>>>>,
        latest_request: Arc<Mutex<Option<Arc<Request>>>>,
        output: Arc<Mutex<Option<Arc<Snapshot>>>>,
        epoch: Arc<AtomicU64>,
        change: Arc<(Mutex<u64>, Condvar)>,
    ) {
        worker::run(input, latest_request, output, epoch, change);
    }

    fn changed(change: &Arc<(Mutex<u64>, Condvar)>) {
        let (version, signal) = &**change;
        let mut version = version.lock();
        *version = version.wrapping_add(1).max(1);
        signal.notify_all();
    }

    pub(crate) fn has_actor(user_id: u64) -> bool {
        let Some(hub) = __hub.get() else {
            return false;
        };
        let Some(snapshot) = hub.output.lock().clone().filter(|snapshot| {
            snapshot.epoch == hub.epoch.load(Ordering::Acquire)
                && __snapshot_current(snapshot.sampled_at_ms, crate::shared::time::unix_ms())
        }) else {
            return false;
        };
        let user_id = user_id.to_string();
        snapshot.local.user_id == user_id
            || snapshot.actors.iter().any(|actor| actor.user_id == user_id)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::services::players::{PlayerKey, PlayerSnapshot};

        #[test]
        fn universal_enemy_filter_excludes_the_local_player_and_teammates_only() {
            let local = PlayerKey {
                player_address: 1,
                generation: 7,
            };
            let players = [
                PlayerSnapshot {
                    key: local,
                    ..Default::default()
                },
                PlayerSnapshot {
                    key: PlayerKey {
                        player_address: 2,
                        generation: 7,
                    },
                    teammate: true,
                    ..Default::default()
                },
                PlayerSnapshot {
                    key: PlayerKey {
                        player_address: 3,
                        generation: 7,
                    },
                    ..Default::default()
                },
            ];
            let enemies = players
                .iter()
                .filter(|player| actor_included(player, local, true))
                .map(|player| player.key)
                .collect::<Vec<_>>();
            let all = players
                .iter()
                .filter(|player| actor_included(player, local, false))
                .map(|player| player.key)
                .collect::<Vec<_>>();

            assert_eq!(enemies, vec![players[2].key]);
            assert_eq!(all, vec![players[1].key, players[2].key]);
        }

        #[test]
        fn geometry_freshness_never_accepts_future_or_expired_samples() {
            let now = Instant::now();
            assert!(__geometry_current(now, now));
            assert!(__geometry_current(now - __geometry_max_age, now));
            assert!(!__geometry_current(
                now - __geometry_max_age - Duration::from_millis(1),
                now,
            ));
            assert!(!__geometry_current(now + Duration::from_millis(1), now));
        }

        #[test]
        fn geometry_request_can_receive_the_current_advanced_revision() {
            assert!(__geometry_requested(9, 8));
            assert!(__geometry_requested(9, 9));
            assert!(!__geometry_requested(8, 9));
        }

        #[test]
        fn snapshot_freshness_survives_one_geometry_stall_but_rejects_long_gaps() {
            assert!(__snapshot_current(1_000, 1_750));
            assert!(!__snapshot_current(1_000, 1_751));
            assert!(!__snapshot_current(0, 1_000));
            assert!(!__snapshot_current(1_001, 1_000));
        }

        #[test]
        fn local_identity_ignores_generation_churn_but_rejects_a_real_character_change() {
            let current = Some((0x1000, 0x2000));
            assert!(__same_local(current, 0x1000, 0x2000));
            assert!(!__same_local(current, 0x1000, 0x3000));
            assert!(!__same_local(current, 0x4000, 0x2000));
            assert!(!__same_local(None, 0x1000, 0x2000));
        }
    }
}

mod __radar_types {
    use super::player_role::{ViolenceDistrictRole, detect_player_role};
    use crate::services::players::{PlayerLifeState, PlayerSnapshot};
    use crate::settings::ViolenceDistrictRadarStyle;
    use crate::shared::shared_math::Vec3;
    use serde::Serialize;

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct Actor {
        pub id: String,
        pub user_id: String,
        pub source: String,
        pub generation: u64,
        pub sampled_at_ms: u64,
        pub name: String,
        pub role: ViolenceDistrictRole,
        pub position: [f32; 3],
        pub forward: Option<[f32; 2]>,
        pub life: &'static str,
        pub status: Option<String>,
        pub item: Option<String>,
        pub bones: Vec<[f32; 6]>,
        pub head: Option<[f32; 3]>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct Objective {
        pub id: String,
        pub source: String,
        pub generation: u64,
        pub sampled_at_ms: u64,
        pub number: Option<u32>,
        pub kind: &'static str,
        pub position: [f32; 3],
        pub progress: Option<f32>,
        pub repairing: Option<u32>,
        pub kicks: Option<u32>,
        pub paused: Option<bool>,
        pub trend: Option<crate::services::world::GeneratorTrend>,
        pub dropped: Option<bool>,
    }

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct Special {
        pub id: String,
        pub source: String,
        pub generation: u64,
        pub sampled_at_ms: u64,
        pub kind: &'static str,
        pub label: String,
        pub allegiance: &'static str,
        pub position: [f32; 3],
    }

    #[derive(Debug, Default, Serialize)]
    pub(crate) struct Frame {
        pub sequence: u64,
        pub epoch: u64,
        pub sampled_at_ms: u64,
        pub map_key: String,
        pub camera_forward: Option<[f32; 2]>,
        pub geometry_revision: u64,
        pub geometry_cache_key: String,
        pub geometry_age_ms: Option<u64>,
        pub geometry_cached: bool,
        pub floor_y: Option<f32>,
        pub levels: Vec<f32>,
        pub local: Option<Actor>,
        pub actors: Vec<Actor>,
        pub objectives: Vec<Objective>,
        pub specials: Vec<Special>,
        pub note: String,
        pub dropped_requests: u64,
    }
    pub(super) fn point(value: Vec3) -> [f32; 3] {
        [value.x, value.y, value.z]
    }

    pub(super) fn finite(value: Vec3) -> bool {
        [value.x, value.y, value.z]
            .iter()
            .all(|value| value.is_finite())
    }

    pub(super) fn actor(
        player: &PlayerSnapshot,
        style: ViolenceDistrictRadarStyle,
        now_ms: u64,
    ) -> Actor {
        let forward = player
            .part_rotations
            .get("HumanoidRootPart")
            .and_then(|rotation| {
                let [x, z] = [-rotation.data[2], -rotation.data[8]];
                let length = x.hypot(z);
                (length.is_finite() && length > 0.001).then_some([x / length, z / length])
            });
        let bones = if style == ViolenceDistrictRadarStyle::Characters {
            crate::shared::render::__skeleton_bones
                .iter()
                .filter_map(|(from, to)| {
                    let a = player
                        .parts
                        .get(*from)
                        .copied()
                        .filter(|point| finite(*point))?;
                    let b = player
                        .parts
                        .get(*to)
                        .copied()
                        .filter(|point| finite(*point))?;
                    Some([a.x, a.y, a.z, b.x, b.y, b.z])
                })
                .collect()
        } else {
            Vec::new()
        };
        Actor {
            id: format!(
                "{:x}:{}:{:x}",
                player.key.player_address, player.key.generation, player.character_address
            ),
            user_id: player
                .user_id
                .map(|value| value.to_string())
                .unwrap_or_default(),
            source: format!("{:x}", player.character_address),
            generation: player.key.generation,
            sampled_at_ms: player.updated_at_ms,
            name: if player.display_name.is_empty() {
                player.name.clone()
            } else {
                player.display_name.clone()
            },
            role: detect_player_role(player),
            position: point(player.position.expect("radar actor position checked")),
            forward,
            life: match player.life_state {
                PlayerLifeState::Alive => "alive",
                PlayerLifeState::Injured => "injured",
                PlayerLifeState::Downed => "downed",
                PlayerLifeState::Carried => "carried",
                PlayerLifeState::Hooked => "hooked",
                PlayerLifeState::Unknown => "unknown",
            },
            item: player.equipped_tool.clone(),
            status: super::player_esp::status_label(player, now_ms),
            bones,
            head: player
                .parts
                .get("Head")
                .copied()
                .filter(|point| finite(*point))
                .map(point),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn actor_uses_the_snapshot_user_id_as_its_stable_identity() {
            let available = PlayerSnapshot {
                user_id: Some(42),
                position: Some(Vec3::default()),
                ..Default::default()
            };
            let unavailable = PlayerSnapshot {
                position: Some(Vec3::default()),
                ..Default::default()
            };
            assert_eq!(
                actor(&available, ViolenceDistrictRadarStyle::Markers, 1).user_id,
                "42"
            );
            assert!(
                actor(&unavailable, ViolenceDistrictRadarStyle::Markers, 1)
                    .user_id
                    .is_empty()
            );
        }
    }
}

mod __radar_geometry {
    use std::collections::{BTreeMap, HashMap, HashSet};

    use serde::{Deserialize, Serialize};

    use crate::shared::frame::DepthMesh;
    use crate::shared::shared_math::{Mat4, Vec3};

    const __max_triangles: usize = 500_000;
    const __max_surfaces: usize = 30_000;
    const __max_walls: usize = 40_000;
    const __max_mesh_vertices: usize = 150_000;
    const __max_mesh_indices: usize = 300_000;
    const __max_ghost_walls: usize = 8_000;
    const __floor_surface_tolerance: f32 = 0.6;
    const __mesh_surface_height: f32 = 5.0;

    #[derive(Clone, Copy, Debug)]
    struct Triangle {
        points: [Vec3; 3],
        surface: bool,
        level: Option<f32>,
    }

    #[derive(Clone, Copy)]
    struct LevelCandidate {
        height: f32,
        support: f32,
        peak: f32,
    }

    #[derive(Clone, Copy)]
    struct MeshTopCandidate {
        height: f32,
        support: f32,
        peak: f32,
        covers_center: bool,
    }

    #[derive(Default)]
    struct RoofCellCandidate {
        support: f32,
        polygons: Vec<Vec<Vec3>>,
    }

    #[derive(Default)]
    pub(super) struct Scene {
        triangles: Vec<Triangle>,
        floors: HashMap<(i32, i32), Vec<usize>>,
        broad_floors: Vec<usize>,
        pub(super) incomplete: bool,
    }

    #[derive(Clone, Debug, Default, Deserialize, Serialize)]
    #[serde(default)]
    pub(crate) struct GhostLevel {
        pub floor_y: f32,
        pub walls: Vec<[f32; 4]>,
        pub truncated: bool,
    }

    #[derive(Clone, Debug, Default, Deserialize, Serialize)]
    #[serde(default)]
    pub(crate) struct Geometry {
        pub epoch: u64,
        pub revision: u64,
        pub sampled_at_ms: u64,
        pub map_key: String,
        pub cache_key: String,
        pub cached: bool,
        pub floor_y: f32,
        pub levels: Vec<f32>,
        pub bounds: [f32; 4],
        pub walls: Vec<[f32; 4]>,
        pub surfaces: Vec<[f32; 6]>,
        pub raised_surfaces: Vec<[f32; 7]>,
        pub mesh_vertices: Vec<[f32; 3]>,
        pub mesh_indices: Vec<u32>,
        pub roof_vertices: Vec<[f32; 3]>,
        pub roof_indices: Vec<u32>,
        pub ghost_levels: Vec<GhostLevel>,
        pub mesh_top_y: Option<f32>,
        pub partial: bool,
        pub truncated: bool,
    }

    fn transform(matrix: Mat4, point: Vec3) -> Option<Vec3> {
        let m = matrix.data;
        let result = Vec3 {
            x: m[0] * point.x + m[1] * point.y + m[2] * point.z + m[3],
            y: m[4] * point.x + m[5] * point.y + m[6] * point.z + m[7],
            z: m[8] * point.x + m[9] * point.y + m[10] * point.z + m[11],
        };
        [result.x, result.y, result.z]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1_000_000.0)
            .then_some(result)
    }

    impl Scene {
        #[cfg(test)]
        pub(super) fn read(meshes: &[DepthMesh]) -> Self {
            Self::read_near(meshes, [0.0, 0.0], 1_000_000.0)
        }

        pub(super) fn read_near(meshes: &[DepthMesh], center: [f32; 2], range: f32) -> Self {
            let mut scene = Self::default();
            let bounds = slice_bounds(center, range);
            'meshes: for mesh in meshes {
                if !mesh.model.data.iter().all(|value| value.is_finite()) {
                    scene.incomplete = true;
                    continue;
                }
                let vertices: Vec<_> = mesh
                    .vertices
                    .iter()
                    .map(|point| transform(mesh.model, *point))
                    .collect();
                let has_vertex = vertices.iter().any(Option::is_some);
                if has_vertex
                    && (vertices.iter().flatten().all(|point| point.x < bounds[0])
                        || vertices.iter().flatten().all(|point| point.x > bounds[2])
                        || vertices.iter().flatten().all(|point| point.z < bounds[1])
                        || vertices.iter().flatten().all(|point| point.z > bounds[3]))
                {
                    continue;
                }
                if mesh.indices.len() % 3 != 0 {
                    scene.incomplete = true;
                }
                for indices in mesh.indices.chunks_exact(3) {
                    let points = [indices[0], indices[1], indices[2]]
                        .map(|index| vertices.get(index as usize).copied().flatten());
                    let [Some(a), Some(b), Some(c)] = points else {
                        scene.incomplete = true;
                        continue;
                    };
                    let points = [a, b, c];
                    if outside(&points, bounds) {
                        continue;
                    }
                    let a = sub(points[1], points[0]);
                    let b = sub(points[2], points[0]);
                    let normal = Vec3 {
                        x: a.y * b.z - a.z * b.y,
                        y: a.z * b.x - a.x * b.z,
                        z: a.x * b.y - a.y * b.x,
                    };
                    let length =
                        (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
                    if length < 0.001 {
                        continue;
                    }
                    if scene.triangles.len() >= __max_triangles {
                        scene.incomplete = true;
                        break 'meshes;
                    }
                    let surface = normal.y.abs() / length >= 0.7;
                    let level = if surface && normal.y.abs() / length >= 0.98 {
                        let height = (points[0].y + points[1].y + points[2].y) / 3.0;
                        Some(height)
                    } else {
                        None
                    };
                    if surface {
                        let min_x = cell(points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min));
                        let max_x =
                            cell(points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max));
                        let min_z = cell(points.iter().map(|p| p.z).fold(f32::INFINITY, f32::min));
                        let max_z =
                            cell(points.iter().map(|p| p.z).fold(f32::NEG_INFINITY, f32::max));
                        let index = scene.triangles.len();
                        if i64::from(max_x - min_x + 1) * i64::from(max_z - min_z + 1) > 256 {
                            scene.broad_floors.push(index);
                        } else {
                            for x in min_x..=max_x {
                                for z in min_z..=max_z {
                                    scene.floors.entry((x, z)).or_default().push(index);
                                }
                            }
                        }
                    }
                    scene.triangles.push(Triangle {
                        points,
                        surface,
                        level,
                    });
                }
            }
            scene
        }

        pub(super) fn levels(&self, center: [f32; 2], range: f32) -> Vec<f32> {
            let mut levels: BTreeMap<i32, LevelCandidate> = BTreeMap::new();
            for triangle in &self.triangles {
                let Some(height) = triangle.level else {
                    continue;
                };
                let support = clipped_area(triangle.points, center, range);
                if support <= 0.0 {
                    continue;
                }
                let entry = levels
                    .entry((height * 2.0).round() as i32)
                    .or_insert(LevelCandidate {
                        height,
                        support: 0.0,
                        peak: support,
                    });
                entry.support += support;
                if support > entry.peak || (support == entry.peak && height < entry.height) {
                    entry.height = height;
                    entry.peak = support;
                }
            }
            let mut result: Vec<f32> = Vec::new();
            let mut cluster: Option<(f32, LevelCandidate)> = None;
            for (_, candidate) in levels {
                if candidate.support < 20.0 {
                    continue;
                }
                if let Some((anchor, best)) = cluster
                    .as_mut()
                    .filter(|(anchor, _)| candidate.height - *anchor < 1.5)
                {
                    let _ = anchor;
                    if candidate.support > best.support
                        || (candidate.support == best.support && candidate.height < best.height)
                    {
                        *best = candidate;
                    }
                } else {
                    if let Some((_, best)) = cluster.take() {
                        result.push(best.height);
                    }
                    cluster = Some((candidate.height, candidate));
                }
            }
            if let Some((_, best)) = cluster {
                result.push(best.height);
            }
            result
        }

        pub(super) fn floor(&self, local: Vec3) -> Option<f32> {
            self.floors
                .get(&(cell(local.x), cell(local.z)))
                .into_iter()
                .flatten()
                .chain(self.broad_floors.iter())
                .map(|index| &self.triangles[*index])
                .filter_map(|triangle| height_at(triangle.points, local.x, local.z))
                .filter(|height| *height <= local.y - 0.25 && *height >= local.y - 12.0)
                .max_by(f32::total_cmp)
        }

        pub(super) fn floor_near(&self, local: Vec3, levels: &[f32]) -> Option<f32> {
            self.floor(local).or_else(|| {
                levels
                    .iter()
                    .copied()
                    .filter(|height| *height <= local.y - 0.25 && *height >= local.y - 12.0)
                    .max_by(f32::total_cmp)
            })
        }

        fn mesh_top_y(&self, center: [f32; 2], range: f32, floor_y: f32) -> Option<f32> {
            let mut floor_support = 0.0;
            let mut candidates = BTreeMap::new();
            for triangle in &self.triangles {
                let Some(height) = triangle.level else {
                    continue;
                };
                let support = clipped_area(triangle.points, center, range);
                if support <= 0.0 {
                    continue;
                }
                if (height - floor_y).abs() <= 0.75 {
                    floor_support += support;
                }
                if height <= floor_y + __mesh_surface_height + __floor_surface_tolerance {
                    continue;
                }
                let covers_center = height_at(triangle.points, center[0], center[1]).is_some();
                let candidate =
                    candidates
                        .entry((height * 2.0).round() as i32)
                        .or_insert(MeshTopCandidate {
                            height,
                            support: 0.0,
                            peak: support,
                            covers_center,
                        });
                candidate.support += support;
                candidate.covers_center |= covers_center;
                if support > candidate.peak {
                    candidate.height = height;
                    candidate.peak = support;
                }
            }
            if floor_support < 20.0 {
                return None;
            }
            candidates
                .into_values()
                .find(|candidate| {
                    candidate.covers_center
                        && candidate.support >= 20.0
                        && candidate.support >= floor_support * 0.75
                })
                .map(|candidate| candidate.height)
        }

        fn push_roof_mesh(&self, bounds: [f32; 4], floor_y: f32, geometry: &mut Geometry) -> bool {
            let min_x = cell(bounds[0]);
            let max_x = cell(bounds[2]);
            let min_z = cell(bounds[1]);
            let max_z = cell(bounds[3]);
            let broad = self
                .broad_floors
                .iter()
                .copied()
                .filter(|index| {
                    let triangle = &self.triangles[*index];
                    triangle.level.is_some_and(|height| {
                        height > floor_y + __mesh_surface_height + __floor_surface_tolerance
                            && !outside(&triangle.points, bounds)
                    })
                })
                .collect::<Vec<_>>();
            let main_vertices = geometry.mesh_vertices.len();
            let main_indices = geometry.mesh_indices.len();
            let mut roof_vertices = HashMap::new();
            for x in min_x..=max_x {
                for z in min_z..=max_z {
                    let cell_bounds = [
                        (x as f32 * 32.0).max(bounds[0]),
                        (z as f32 * 32.0).max(bounds[1]),
                        ((x + 1) as f32 * 32.0).min(bounds[2]),
                        ((z + 1) as f32 * 32.0).min(bounds[3]),
                    ];
                    if cell_bounds[0] >= cell_bounds[2] || cell_bounds[1] >= cell_bounds[3] {
                        continue;
                    }
                    let mut candidates: BTreeMap<i32, RoofCellCandidate> = BTreeMap::new();
                    for index in self
                        .floors
                        .get(&(x, z))
                        .into_iter()
                        .flatten()
                        .copied()
                        .chain(broad.iter().copied())
                    {
                        let triangle = &self.triangles[index];
                        let Some(height) = triangle.level.filter(|height| {
                            *height > floor_y + __mesh_surface_height + __floor_surface_tolerance
                        }) else {
                            continue;
                        };
                        let polygon = clip_roof_bounds(&triangle.points, cell_bounds);
                        let support = polygon_area(&polygon);
                        if support <= 0.0 {
                            continue;
                        }
                        let candidate =
                            candidates.entry((height * 2.0).round() as i32).or_default();
                        candidate.support += support;
                        candidate.polygons.push(polygon);
                    }
                    let Some(candidate) = candidates
                        .into_values()
                        .find(|candidate| candidate.support >= 20.0)
                    else {
                        continue;
                    };
                    for polygon in candidate.polygons {
                        if !push_mesh_polygon(
                            &mut geometry.roof_vertices,
                            &mut geometry.roof_indices,
                            &mut roof_vertices,
                            &polygon,
                            main_vertices,
                            main_indices,
                        ) {
                            return false;
                        }
                    }
                }
            }
            true
        }

        pub(super) fn slice(&self, center: [f32; 2], range: f32, floor_y: f32) -> Geometry {
            let bounds = slice_bounds(center, range);
            let mesh_top_y = self.mesh_top_y(center, range, floor_y);
            let mut geometry = Geometry {
                floor_y,
                levels: self.levels(center, range),
                bounds,
                mesh_top_y,
                partial: true,
                truncated: self.incomplete,
                ..Default::default()
            };
            let mut walls = HashSet::new();
            let mut mesh_vertices = HashMap::new();
            let mut mesh_open = true;
            for triangle in &self.triangles {
                let p = triangle.points;
                if p.iter().all(|v| v.x < bounds[0])
                    || p.iter().all(|v| v.x > bounds[2])
                    || p.iter().all(|v| v.z < bounds[1])
                    || p.iter().all(|v| v.z > bounds[3])
                {
                    continue;
                }
                if mesh_open {
                    let mut polygon = clip_bounds(&p, bounds);
                    polygon = clip_height(&polygon, floor_y - __floor_surface_tolerance, true);
                    if triangle.surface {
                        let top = mesh_top_y
                            .unwrap_or(floor_y + __mesh_surface_height)
                            .min(floor_y + __mesh_surface_height);
                        polygon = clip_height(&polygon, top, false);
                    } else if let Some(top) = mesh_top_y {
                        polygon = clip_height(&polygon, top, false);
                    }
                    mesh_open = push_mesh_polygon(
                        &mut geometry.mesh_vertices,
                        &mut geometry.mesh_indices,
                        &mut mesh_vertices,
                        &polygon,
                        0,
                        0,
                    );
                    if !mesh_open {
                        geometry.truncated = true;
                    }
                }
                if triangle.surface {
                    // clip actual slopes; projecting the whole mesh would draw roofs as floors.
                    let clipped = clip_height(
                        &clip_height(&p, floor_y - __floor_surface_tolerance, true),
                        floor_y + __mesh_surface_height,
                        false,
                    );
                    for i in 1..clipped.len().saturating_sub(1) {
                        if geometry.surfaces.len() + geometry.raised_surfaces.len()
                            >= __max_surfaces
                        {
                            geometry.truncated = true;
                            break;
                        }
                        let surface = [
                            clipped[0].x,
                            clipped[0].z,
                            clipped[i].x,
                            clipped[i].z,
                            clipped[i + 1].x,
                            clipped[i + 1].z,
                        ];
                        let height =
                            (clipped[0].y + clipped[i].y + clipped[i + 1].y) / 3.0 - floor_y;
                        if triangle.level.is_some() && height > __floor_surface_tolerance {
                            geometry.raised_surfaces.push([
                                surface[0], surface[1], surface[2], surface[3], surface[4],
                                surface[5], height,
                            ]);
                        } else {
                            geometry.surfaces.push(surface);
                        }
                    }
                } else if let Some(mut line) = intersect(p, floor_y + 3.0) {
                    if geometry.walls.len() >= __max_walls {
                        geometry.truncated = true;
                        continue;
                    }
                    if (line[0], line[1]) > (line[2], line[3]) {
                        line = [line[2], line[3], line[0], line[1]];
                    }
                    let key = line.map(|value| (value * 64.0).round() as i64);
                    if walls.insert(key) {
                        geometry.walls.push(line);
                    }
                }
            }
            if mesh_open && !self.push_roof_mesh(bounds, floor_y, &mut geometry) {
                geometry.truncated = true;
            }
            let below = geometry
                .levels
                .iter()
                .copied()
                .filter(|level| *level < floor_y - 7.0)
                .max_by(f32::total_cmp);
            let above = geometry
                .levels
                .iter()
                .copied()
                .filter(|level| *level > floor_y + 7.0)
                .min_by(f32::total_cmp);
            geometry.ghost_levels = [below, above]
                .into_iter()
                .flatten()
                .map(|level| self.ghost_level(bounds, level))
                .collect();
            geometry
        }

        fn ghost_level(&self, bounds: [f32; 4], floor_y: f32) -> GhostLevel {
            let mut walls = Vec::new();
            let mut unique = HashSet::new();
            let mut truncated = false;
            for triangle in &self.triangles {
                if triangle.surface || outside(&triangle.points, bounds) {
                    continue;
                }
                let Some(mut line) = intersect(triangle.points, floor_y + 3.0) else {
                    continue;
                };
                if (line[0], line[1]) > (line[2], line[3]) {
                    line = [line[2], line[3], line[0], line[1]];
                }
                let key = line.map(|value| (value * 64.0).round() as i64);
                if !unique.insert(key) {
                    continue;
                }
                if walls.len() >= __max_ghost_walls {
                    truncated = true;
                    break;
                }
                walls.push(line);
            }
            GhostLevel {
                floor_y,
                walls,
                truncated,
            }
        }
    }

    fn slice_bounds(center: [f32; 2], range: f32) -> [f32; 4] {
        let half = range * 1.5;
        [
            center[0] - half,
            center[1] - half,
            center[0] + half,
            center[1] + half,
        ]
    }

    fn outside(points: &[Vec3], bounds: [f32; 4]) -> bool {
        points.iter().all(|point| point.x < bounds[0])
            || points.iter().all(|point| point.x > bounds[2])
            || points.iter().all(|point| point.z < bounds[1])
            || points.iter().all(|point| point.z > bounds[3])
    }

    fn clip_bounds(points: &[Vec3], bounds: [f32; 4]) -> Vec<Vec3> {
        let mut polygon = points.to_vec();
        for (axis, limit, above) in [
            (0, bounds[0], true),
            (0, bounds[2], false),
            (2, bounds[1], true),
            (2, bounds[3], false),
        ] {
            polygon = clip_axis(&polygon, axis, limit, above);
            if polygon.len() < 3 {
                break;
            }
        }
        polygon
    }

    fn clip_roof_bounds(points: &[Vec3], bounds: [f32; 4]) -> Vec<Vec3> {
        let mut polygon = points
            .iter()
            .map(|point| [f64::from(point.x), f64::from(point.y), f64::from(point.z)])
            .collect::<Vec<_>>();
        for (axis, limit, above) in [
            (0, bounds[0], true),
            (0, bounds[2], false),
            (2, bounds[1], true),
            (2, bounds[3], false),
        ] {
            let limit = f64::from(limit);
            let mut clipped = Vec::new();
            if polygon.is_empty() {
                break;
            }
            for index in 0..polygon.len() {
                let a = polygon[index];
                let b = polygon[(index + 1) % polygon.len()];
                let a_inside = if above {
                    a[axis] >= limit
                } else {
                    a[axis] <= limit
                };
                let b_inside = if above {
                    b[axis] >= limit
                } else {
                    b[axis] <= limit
                };
                if a_inside {
                    clipped.push(a);
                }
                if a_inside != b_inside {
                    let denominator = b[axis] - a[axis];
                    if denominator.abs() <= f64::EPSILON {
                        continue;
                    }
                    let ratio = (limit - a[axis]) / denominator;
                    let mut point = [
                        a[0] + (b[0] - a[0]) * ratio,
                        a[1] + (b[1] - a[1]) * ratio,
                        a[2] + (b[2] - a[2]) * ratio,
                    ];
                    point[axis] = limit;
                    clipped.push(point);
                }
            }
            polygon = clipped;
        }
        polygon
            .into_iter()
            .map(|point| Vec3 {
                x: (point[0] as f32).clamp(bounds[0], bounds[2]),
                y: point[1] as f32,
                z: (point[2] as f32).clamp(bounds[1], bounds[3]),
            })
            .collect()
    }

    fn clip_axis(points: &[Vec3], axis: usize, limit: f32, above: bool) -> Vec<Vec3> {
        let mut result = Vec::new();
        if points.is_empty() {
            return result;
        }
        let component = |point: Vec3| match axis {
            0 => point.x,
            1 => point.y,
            _ => point.z,
        };
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            let a_value = component(a);
            let b_value = component(b);
            let a_inside = if above {
                a_value >= limit
            } else {
                a_value <= limit
            };
            let b_inside = if above {
                b_value >= limit
            } else {
                b_value <= limit
            };
            if a_inside {
                result.push(a);
            }
            if a_inside != b_inside {
                let denominator = b_value - a_value;
                if denominator.abs() <= f32::EPSILON {
                    continue;
                }
                let ratio = (limit - a_value) / denominator;
                result.push(Vec3 {
                    x: a.x + (b.x - a.x) * ratio,
                    y: a.y + (b.y - a.y) * ratio,
                    z: a.z + (b.z - a.z) * ratio,
                });
            }
        }
        result
    }

    fn push_mesh_polygon(
        mesh_vertices: &mut Vec<[f32; 3]>,
        mesh_indices: &mut Vec<u32>,
        vertices: &mut HashMap<[u32; 3], u32>,
        polygon: &[Vec3],
        other_vertices: usize,
        other_indices: usize,
    ) -> bool {
        let triangles = (1..polygon.len().saturating_sub(1))
            .filter_map(|index| {
                let points = [polygon[0], polygon[index], polygon[index + 1]];
                let a = sub(points[1], points[0]);
                let b = sub(points[2], points[0]);
                let cross = Vec3 {
                    x: a.y * b.z - a.z * b.y,
                    y: a.z * b.x - a.x * b.z,
                    z: a.x * b.y - a.y * b.x,
                };
                let finite = points.iter().all(|point| {
                    [point.x, point.y, point.z]
                        .iter()
                        .all(|value| value.is_finite())
                });
                (finite && cross.x * cross.x + cross.y * cross.y + cross.z * cross.z >= 0.000001)
                    .then_some(points)
            })
            .collect::<Vec<_>>();
        if triangles.is_empty() {
            return true;
        }
        let keys = triangles
            .iter()
            .flatten()
            .map(|point| [point.x.to_bits(), point.y.to_bits(), point.z.to_bits()])
            .collect::<Vec<_>>();
        let missing = keys
            .iter()
            .copied()
            .filter(|key| !vertices.contains_key(key))
            .collect::<HashSet<_>>()
            .len();
        let index_count = triangles.len() * 3;
        if other_vertices
            .saturating_add(mesh_vertices.len())
            .saturating_add(missing)
            > __max_mesh_vertices
            || other_indices
                .saturating_add(mesh_indices.len())
                .saturating_add(index_count)
                > __max_mesh_indices
        {
            return false;
        }
        for (point, key) in triangles.iter().flatten().zip(keys) {
            let index = if let Some(index) = vertices.get(&key).copied() {
                index
            } else {
                let index = mesh_vertices.len() as u32;
                mesh_vertices.push([point.x, point.y, point.z]);
                vertices.insert(key, index);
                index
            };
            mesh_indices.push(index);
        }
        true
    }

    fn cell(value: f32) -> i32 {
        (value / 32.0).floor() as i32
    }

    fn sub(a: Vec3, b: Vec3) -> Vec3 {
        Vec3 {
            x: a.x - b.x,
            y: a.y - b.y,
            z: a.z - b.z,
        }
    }

    fn clipped_area(points: [Vec3; 3], center: [f32; 2], range: f32) -> f32 {
        let mut polygon = points
            .map(|point| [point.x, point.z])
            .into_iter()
            .collect::<Vec<_>>();
        for (axis, limit, above) in [
            (0, center[0] - range, true),
            (0, center[0] + range, false),
            (1, center[1] - range, true),
            (1, center[1] + range, false),
        ] {
            polygon = clip_edge(&polygon, axis, limit, above);
            if polygon.len() < 3 {
                return 0.0;
            }
        }
        let origin = polygon[0];
        let area = polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|(left, right)| {
                let left = [
                    f64::from(left[0]) - f64::from(origin[0]),
                    f64::from(left[1]) - f64::from(origin[1]),
                ];
                let right = [
                    f64::from(right[0]) - f64::from(origin[0]),
                    f64::from(right[1]) - f64::from(origin[1]),
                ];
                left[0] * right[1] - right[0] * left[1]
            })
            .sum::<f64>()
            .abs()
            * 0.5;
        if area.is_finite() && area <= f64::from(f32::MAX) {
            area as f32
        } else {
            0.0
        }
    }

    fn polygon_area(points: &[Vec3]) -> f32 {
        let Some(origin) = points.first() else {
            return 0.0;
        };
        let area = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(left, right)| {
                let left = [
                    f64::from(left.x) - f64::from(origin.x),
                    f64::from(left.z) - f64::from(origin.z),
                ];
                let right = [
                    f64::from(right.x) - f64::from(origin.x),
                    f64::from(right.z) - f64::from(origin.z),
                ];
                left[0] * right[1] - right[0] * left[1]
            })
            .sum::<f64>()
            .abs()
            * 0.5;
        if area.is_finite() && area <= f64::from(f32::MAX) {
            area as f32
        } else {
            0.0
        }
    }

    fn clip_edge(points: &[[f32; 2]], axis: usize, limit: f32, above: bool) -> Vec<[f32; 2]> {
        let mut result = Vec::new();
        if points.is_empty() {
            return result;
        }
        for index in 0..points.len() {
            let left = points[index];
            let right = points[(index + 1) % points.len()];
            let left_inside = if above {
                left[axis] >= limit
            } else {
                left[axis] <= limit
            };
            let right_inside = if above {
                right[axis] >= limit
            } else {
                right[axis] <= limit
            };
            if left_inside {
                result.push(left);
            }
            if left_inside != right_inside {
                let denominator = right[axis] - left[axis];
                if denominator.abs() <= f32::EPSILON {
                    continue;
                }
                let ratio = (limit - left[axis]) / denominator;
                result.push([
                    left[0] + (right[0] - left[0]) * ratio,
                    left[1] + (right[1] - left[1]) * ratio,
                ]);
            }
        }
        result
    }

    fn height_at(p: [Vec3; 3], x: f32, z: f32) -> Option<f32> {
        let denominator =
            (p[1].z - p[2].z) * (p[0].x - p[2].x) + (p[2].x - p[1].x) * (p[0].z - p[2].z);
        if denominator.abs() < 0.0001 {
            return None;
        }
        let a = ((p[1].z - p[2].z) * (x - p[2].x) + (p[2].x - p[1].x) * (z - p[2].z)) / denominator;
        let b = ((p[2].z - p[0].z) * (x - p[2].x) + (p[0].x - p[2].x) * (z - p[2].z)) / denominator;
        let c = 1.0 - a - b;
        (a >= -0.0001 && b >= -0.0001 && c >= -0.0001)
            .then_some(a * p[0].y + b * p[1].y + c * p[2].y)
    }

    fn clip_height(points: &[Vec3], y: f32, above: bool) -> Vec<Vec3> {
        let mut result = Vec::new();
        if points.is_empty() {
            return result;
        }
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            let a_inside = if above { a.y >= y } else { a.y <= y };
            let b_inside = if above { b.y >= y } else { b.y <= y };
            if a_inside {
                result.push(a);
            }
            if a_inside != b_inside {
                let t = (y - a.y) / (b.y - a.y);
                result.push(Vec3 {
                    x: a.x + (b.x - a.x) * t,
                    y,
                    z: a.z + (b.z - a.z) * t,
                });
            }
        }
        result
    }

    fn intersect(points: [Vec3; 3], y: f32) -> Option<[f32; 4]> {
        let mut hits = Vec::with_capacity(3);
        for index in 0..3 {
            let a = points[index];
            let b = points[(index + 1) % 3];
            if (a.y - y).abs() < 0.0001 {
                hits.push([a.x, a.z]);
            }
            if (a.y < y && b.y > y) || (a.y > y && b.y < y) {
                let t = (y - a.y) / (b.y - a.y);
                hits.push([a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t]);
            }
        }
        let a = *hits.first()?;
        let b = hits
            .into_iter()
            .skip(1)
            .max_by(|b, c| distance2(a, *b).total_cmp(&distance2(a, *c)))?;
        (distance2(a, b) > 0.0001).then_some([a[0], a[1], b[0], b[1]])
    }

    fn distance2(a: [f32; 2], b: [f32; 2]) -> f32 {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
    }

    #[cfg(test)]
    mod tests {
        use std::sync::Arc;

        use super::*;

        fn mesh(points: &[[f32; 3]]) -> DepthMesh {
            let mut model = Mat4::default();
            for index in [0, 5, 10, 15] {
                model.data[index] = 1.0;
            }
            DepthMesh {
                vertices: points
                    .iter()
                    .map(|p| Vec3 {
                        x: p[0],
                        y: p[1],
                        z: p[2],
                    })
                    .collect::<Vec<_>>()
                    .into(),
                indices: (0..points.len() as u32).collect::<Vec<_>>().into(),
                model,
            }
        }

        #[test]
        fn wall_slice_preserves_the_doorway_and_rejects_the_lintel() {
            let wall = mesh(&[
                [-10.0, 0.0, 0.0],
                [-2.0, 0.0, 0.0],
                [-2.0, 10.0, 0.0],
                [-10.0, 0.0, 0.0],
                [-2.0, 10.0, 0.0],
                [-10.0, 10.0, 0.0],
                [2.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [2.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [2.0, 10.0, 0.0],
                [-2.0, 8.0, 0.0],
                [2.0, 8.0, 0.0],
                [2.0, 10.0, 0.0],
            ]);
            let scene = Scene::read(&[wall]);
            let floor = scene.slice([0.0, 0.0], 20.0, 0.0);
            assert_eq!(floor.walls.len(), 4);
            assert!(
                floor
                    .walls
                    .iter()
                    .all(|line| line[2] <= -2.0 || line[0] >= 2.0)
            );
            assert!(floor.surfaces.is_empty());
            assert!(floor.raised_surfaces.is_empty());
            assert!(floor.partial);
            assert!(!floor.truncated);
        }

        #[test]
        fn raised_top_keeps_observed_height_separate_from_selected_floor() {
            let scene = Scene::read(&[mesh(&[
                [-4.0, 0.0, -4.0],
                [4.0, 0.0, -4.0],
                [-4.0, 0.0, 4.0],
                [6.0, 1.5, -4.0],
                [14.0, 1.5, -4.0],
                [6.0, 1.5, 4.0],
            ])]);
            let floor = scene.slice([0.0, 0.0], 20.0, 0.0);

            assert_eq!(floor.surfaces.len(), 1);
            assert_eq!(floor.raised_surfaces.len(), 1);
            assert_eq!(floor.raised_surfaces[0][6], 1.5);
        }

        #[test]
        fn near_floor_surface_stays_in_the_floor_layer() {
            let scene = Scene::read(&[mesh(&[
                [-4.0, 0.2, -4.0],
                [4.0, 0.2, -4.0],
                [-4.0, 0.2, 4.0],
            ])]);
            let floor = scene.slice([0.0, 0.0], 20.0, 0.0);

            assert_eq!(floor.surfaces.len(), 1);
            assert!(floor.raised_surfaces.is_empty());
        }

        #[test]
        fn clipped_raised_surface_reports_the_emitted_height() {
            let scene = Scene::read(&[mesh(&[
                [0.0, 4.0, 0.0],
                [100.0, 6.0, 0.0],
                [0.0, 6.0, 100.0],
            ])]);
            let floor = scene.slice([0.0, 0.0], 100.0, 0.0);

            assert!(floor.surfaces.is_empty());
            assert_eq!(floor.raised_surfaces.len(), 1);
            assert_eq!(
                &floor.raised_surfaces[0][..6],
                &[0.0, 0.0, 50.0, 0.0, 0.0, 50.0]
            );
            assert!((floor.raised_surfaces[0][6] - 14.0 / 3.0).abs() < 0.0001);
            assert!(floor.raised_surfaces[0][6] <= 5.0);
        }

        #[test]
        fn floor_follows_actual_support_on_stairs_and_hides_the_roof() {
            let surfaces = mesh(&[
                [-10.0, 0.0, -10.0],
                [10.0, 0.0, -10.0],
                [0.0, 0.0, 10.0],
                [-10.0, 16.0, -10.0],
                [10.0, 16.0, -10.0],
                [0.0, 16.0, 10.0],
                [10.0, 0.0, 0.0],
                [20.0, 10.0, 0.0],
                [10.0, 0.0, 10.0],
            ]);
            let scene = Scene::read(&[surfaces]);
            assert_eq!(
                scene.floor(Vec3 {
                    x: 0.0,
                    y: 3.0,
                    z: 0.0
                }),
                Some(0.0)
            );
            assert_eq!(
                scene.floor_near(
                    Vec3 {
                        x: 0.0,
                        y: 3.0,
                        z: 0.0,
                    },
                    &[2.0],
                ),
                Some(0.0)
            );
            assert_eq!(
                scene.floor(Vec3 {
                    x: 0.0,
                    y: 19.0,
                    z: 0.0
                }),
                Some(16.0)
            );
            assert_eq!(
                scene.floor(Vec3 {
                    x: 15.0,
                    y: 8.0,
                    z: 2.0
                }),
                Some(5.0)
            );
            assert_eq!(
                scene.floor(Vec3 {
                    x: 100.0,
                    y: 3.0,
                    z: 100.0
                }),
                None
            );
            let floor = scene.slice([0.0, 0.0], 20.0, 0.0);
            assert_eq!(floor.surfaces.len(), 3);
            assert!(floor.raised_surfaces.is_empty());
            assert!(floor.walls.is_empty());
        }

        #[test]
        fn model_transform_and_bad_indices_never_invent_geometry() {
            let mut source = mesh(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]]);
            source.model.data[3] = 100.0;
            source.model.data[7] = 50.0;
            source.model.data[11] = -20.0;
            source.indices = Arc::from([0, 1, 2, 0, 1, 999]);
            let scene = Scene::read(&[source]);
            let geometry = scene.slice([100.0, -20.0], 20.0, 50.0);
            assert_eq!(geometry.walls, vec![[100.0, -20.0, 107.0, -20.0]]);
            assert!(geometry.truncated);
            assert!(scene.slice([0.0, 0.0], 20.0, 50.0).walls.is_empty());
            assert!(
                Scene::read(&[])
                    .slice([0.0, 0.0], 20.0, 0.0)
                    .walls
                    .is_empty()
            );
        }

        #[test]
        fn nearby_levels_remain_selectable_when_local_support_is_missing() {
            let scene = Scene::read(&[mesh(&[
                [0.0, 12.0, 0.0],
                [10.0, 12.0, 0.0],
                [0.0, 12.0, 10.0],
                [1_000.0, 250.0, 0.0],
                [1_010.0, 250.0, 0.0],
                [1_000.0, 250.0, 10.0],
            ])]);
            let local = Vec3 {
                x: 20.0,
                y: 15.0,
                z: 20.0,
            };
            let nearby = scene.levels([20.0, 20.0], 50.0);
            let distant = scene.levels([1_000.0, 0.0], 50.0);

            assert_eq!(scene.floor(local), None);
            assert_eq!(nearby, vec![12.0]);
            assert_eq!(scene.floor_near(local, &nearby), Some(12.0));
            assert_eq!(distant, vec![250.0]);
            assert_eq!(scene.floor_near(local, &distant), None);
            assert!(scene.levels([500.0, 0.0], 50.0).is_empty());
        }

        #[test]
        fn slices_keep_only_real_adjacent_floor_walls_for_3d_ghosts() {
            let scene = Scene::read(&[mesh(&[
                [-10.0, 0.0, -10.0],
                [10.0, 0.0, -10.0],
                [-10.0, 0.0, 10.0],
                [-10.0, 12.0, -10.0],
                [10.0, 12.0, -10.0],
                [-10.0, 12.0, 10.0],
                [-10.0, 0.0, -10.0],
                [10.0, 0.0, -10.0],
                [-10.0, 6.0, -10.0],
                [-10.0, 12.0, -10.0],
                [10.0, 12.0, -10.0],
                [-10.0, 18.0, -10.0],
            ])]);

            let lower = scene.slice([0.0, 0.0], 20.0, 0.0);
            assert_eq!(lower.ghost_levels.len(), 1);
            assert_eq!(lower.ghost_levels[0].floor_y, 12.0);
            assert!(!lower.ghost_levels[0].walls.is_empty());
            let upper = scene.slice([0.0, 0.0], 20.0, 12.0);
            assert_eq!(upper.ghost_levels.len(), 1);
            assert_eq!(upper.ghost_levels[0].floor_y, 0.0);
            assert!(!upper.ghost_levels[0].walls.is_empty());
        }

        #[test]
        fn stepped_levels_keep_both_landings_and_ignore_triangle_order() {
            let mut triangles = Vec::new();
            for height in 0..=16 {
                let y = height as f32;
                triangles.extend([[-4.0, y, -4.0], [4.0, y, -4.0], [-4.0, y, 4.0]]);
            }
            triangles.extend([[-4.0, 0.2, -4.0], [4.0, 0.2, -4.0], [-4.0, 0.2, 4.0]]);
            let forward = Scene::read(&[mesh(&triangles)]).levels([0.0, 0.0], 20.0);
            triangles.reverse();
            for triangle in triangles.chunks_exact_mut(3) {
                triangle.swap(0, 2);
            }
            let reversed = Scene::read(&[mesh(&triangles)]).levels([0.0, 0.0], 20.0);
            assert_eq!(forward.first(), Some(&0.0));
            assert_eq!(forward.last(), Some(&16.0));
            assert_eq!(reversed, forward);
        }

        #[test]
        fn level_support_is_translation_and_winding_invariant_near_the_threshold() {
            let level = |offset: f32, reverse: bool| {
                let mut points = [
                    [offset, 7.0, offset],
                    [offset + 10.0, 7.0, offset],
                    [offset, 7.0, offset + 4.0],
                ];
                if reverse {
                    points.swap(0, 2);
                }
                Scene::read(&[mesh(&points)]).levels([offset + 5.0, offset + 2.0], 20.0)
            };
            assert_eq!(level(0.0, false), vec![7.0]);
            assert_eq!(level(50_000.0, false), vec![7.0]);
            assert_eq!(level(50_000.0, true), vec![7.0]);

            let clipped = Scene::read(&[mesh(&[
                [49_990.0, 9.0, 49_990.0],
                [50_010.0, 9.0, 49_990.0],
                [49_990.0, 9.0, 50_010.0],
            ])]);
            assert!(clipped.levels([50_010.0, 50_010.0], 1.0).is_empty());
        }

        fn assert_mesh_valid(geometry: &Geometry) {
            assert!(!geometry.mesh_vertices.is_empty());
            assert_eq!(geometry.mesh_indices.len() % 3, 0);
            assert_eq!(geometry.roof_indices.len() % 3, 0);
            assert!(
                geometry.mesh_vertices.len() + geometry.roof_vertices.len() <= __max_mesh_vertices
            );
            assert!(
                geometry.mesh_indices.len() + geometry.roof_indices.len() <= __max_mesh_indices
            );
            assert!(
                geometry
                    .mesh_vertices
                    .iter()
                    .flatten()
                    .all(|value| value.is_finite())
            );
            assert!(
                geometry
                    .roof_vertices
                    .iter()
                    .flatten()
                    .all(|value| value.is_finite())
            );
            assert!(
                geometry
                    .mesh_indices
                    .iter()
                    .all(|index| (*index as usize) < geometry.mesh_vertices.len())
            );
            assert!(
                geometry
                    .roof_indices
                    .iter()
                    .all(|index| (*index as usize) < geometry.roof_vertices.len())
            );
        }

        #[test]
        fn mesh_keeps_stacked_walls_corners_slopes_and_a_table_top() {
            let scene = Scene::read(&[mesh(&[
                [-10.0, 0.0, -10.0],
                [10.0, 0.0, -10.0],
                [-10.0, 0.0, 10.0],
                [10.0, 0.0, -10.0],
                [10.0, 0.0, 10.0],
                [-10.0, 0.0, 10.0],
                [-3.0, 4.0, -3.0],
                [3.0, 4.0, -3.0],
                [-3.0, 4.0, 3.0],
                [3.0, 4.0, -3.0],
                [3.0, 4.0, 3.0],
                [-3.0, 4.0, 3.0],
                [-8.0, 0.0, 8.0],
                [8.0, 0.0, 8.0],
                [-8.0, 6.0, 8.0],
                [8.0, 0.0, 8.0],
                [8.0, 6.0, 8.0],
                [-8.0, 6.0, 8.0],
                [-8.0, 6.0, 8.0],
                [8.0, 6.0, 8.0],
                [-8.0, 12.0, 8.0],
                [8.0, 6.0, 8.0],
                [8.0, 12.0, 8.0],
                [-8.0, 12.0, 8.0],
                [8.0, 0.0, -8.0],
                [8.0, 9.0, -8.0],
                [8.0, 0.0, 8.0],
                [8.0, 9.0, -8.0],
                [8.0, 9.0, 8.0],
                [8.0, 0.0, 8.0],
                [-4.0, 0.0, -8.0],
                [4.0, 0.0, -8.0],
                [-4.0, 4.0, -4.0],
            ])]);
            let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, None);
            assert!(geometry.mesh_vertices.contains(&[-8.0, 12.0, 8.0]));
            assert!(geometry.mesh_vertices.contains(&[8.0, 9.0, -8.0]));
            assert!(geometry.mesh_vertices.contains(&[-4.0, 4.0, -4.0]));
            assert!(geometry.mesh_vertices.contains(&[-3.0, 4.0, -3.0]));
            assert!(geometry.roof_vertices.is_empty());
            assert!(geometry.roof_indices.is_empty());
        }

        #[test]
        fn mesh_uses_only_a_broad_upper_sheet_as_its_open_roof_cut() {
            let scene = Scene::read(&[mesh(&[
                [-10.0, 0.0, -10.0],
                [10.0, 0.0, -10.0],
                [-10.0, 0.0, 10.0],
                [10.0, 0.0, -10.0],
                [10.0, 0.0, 10.0],
                [-10.0, 0.0, 10.0],
                [-10.0, 12.0, -10.0],
                [10.0, 12.0, -10.0],
                [-10.0, 12.0, 10.0],
                [10.0, 12.0, -10.0],
                [10.0, 12.0, 10.0],
                [-10.0, 12.0, 10.0],
                [-8.0, 0.0, 8.0],
                [8.0, 0.0, 8.0],
                [-8.0, 16.0, 8.0],
                [8.0, 0.0, 8.0],
                [8.0, 16.0, 8.0],
                [-8.0, 16.0, 8.0],
                [-8.0, -10.0, -8.0],
                [8.0, -10.0, -8.0],
                [-8.0, -10.0, 8.0],
            ])]);
            let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, Some(12.0));
            assert!(
                geometry
                    .mesh_vertices
                    .iter()
                    .all(|point| point[1] >= -__floor_surface_tolerance && point[1] <= 12.0)
            );
            assert!(geometry.mesh_vertices.iter().any(|point| point[1] == 12.0));
            assert!(geometry.mesh_indices.chunks_exact(3).all(|indices| {
                indices
                    .iter()
                    .map(|index| geometry.mesh_vertices[*index as usize][1])
                    .any(|height| height < 12.0)
            }));
            assert!(!geometry.roof_vertices.is_empty());
            assert!(!geometry.roof_indices.is_empty());
            assert!(geometry.roof_vertices.iter().all(|point| point[1] == 12.0));
        }

        #[test]
        fn mesh_roof_payload_keeps_actual_height_and_clips_to_the_slice() {
            let scene = Scene::read(&[mesh(&[
                [-100.0, 0.0, -100.0],
                [100.0, 0.0, -100.0],
                [-100.0, 0.0, 100.0],
                [100.0, 0.0, -100.0],
                [100.0, 0.0, 100.0],
                [-100.0, 0.0, 100.0],
                [-100.0, 12.0, -100.0],
                [100.0, 12.0, -100.0],
                [-100.0, 12.0, 100.0],
                [100.0, 12.0, -100.0],
                [100.0, 12.0, 100.0],
                [-100.0, 12.0, 100.0],
            ])]);
            let geometry = scene.slice([0.0, 0.0], 20.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, Some(12.0));
            assert!(!geometry.roof_indices.is_empty());
            assert!(geometry.roof_vertices.iter().all(|point| {
                point[0] >= geometry.bounds[0]
                    && point[0] <= geometry.bounds[2]
                    && point[1] == 12.0
                    && point[2] >= geometry.bounds[1]
                    && point[2] <= geometry.bounds[3]
            }));
        }

        #[test]
        fn mesh_roof_clip_welds_adjacent_cells_at_large_coordinates() {
            let roof = [
                Vec3 {
                    x: 643.2226,
                    y: 12.0,
                    z: -417.47427,
                },
                Vec3 {
                    x: 1_138.1279,
                    y: 12.0,
                    z: 983.97925,
                },
                Vec3 {
                    x: 643.2226,
                    y: 12.0,
                    z: 983.97925,
                },
            ];
            let left = clip_roof_bounds(&roof, [992.0, -2_000.0, 1_024.0, 2_000.0]);
            let right = clip_roof_bounds(&roof, [1_024.0, -2_000.0, 1_056.0, 2_000.0]);
            let edge = |polygon: &[Vec3]| {
                polygon
                    .iter()
                    .filter(|point| point.x.to_bits() == 1_024.0_f32.to_bits())
                    .map(|point| [point.y.to_bits(), point.z.to_bits()])
                    .collect::<HashSet<_>>()
            };
            let left_edge = edge(&left);
            let right_edge = edge(&right);

            assert_eq!(left_edge.len(), 2);
            assert_eq!(right_edge, left_edge);
        }

        #[test]
        fn mesh_local_roofs_do_not_require_a_global_roof_cut() {
            let scene = Scene::read(&[mesh(&[
                [-128.0, 0.0, -128.0],
                [128.0, 0.0, -128.0],
                [-128.0, 0.0, 128.0],
                [128.0, 0.0, -128.0],
                [128.0, 0.0, 128.0],
                [-128.0, 0.0, 128.0],
                [40.0, 12.0, 0.0],
                [48.0, 12.0, 0.0],
                [40.0, 12.0, 8.0],
                [48.0, 12.0, 0.0],
                [48.0, 12.0, 8.0],
                [40.0, 12.0, 8.0],
                [72.0, 20.0, 0.0],
                [80.0, 20.0, 0.0],
                [72.0, 20.0, 8.0],
                [80.0, 20.0, 0.0],
                [80.0, 20.0, 8.0],
                [72.0, 20.0, 8.0],
            ])]);
            let geometry = scene.slice([0.0, 0.0], 64.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, None);
            assert!(geometry.roof_vertices.iter().any(|point| point[1] == 12.0));
            assert!(geometry.roof_vertices.iter().any(|point| point[1] == 20.0));
        }

        #[test]
        fn mesh_roof_cells_do_not_leak_a_higher_overlapping_sheet() {
            let scene = Scene::read(&[mesh(&[
                [-128.0, 0.0, -128.0],
                [128.0, 0.0, -128.0],
                [-128.0, 0.0, 128.0],
                [128.0, 0.0, -128.0],
                [128.0, 0.0, 128.0],
                [-128.0, 0.0, 128.0],
                [0.0, 12.0, 0.0],
                [32.0, 12.0, 0.0],
                [0.0, 12.0, 32.0],
                [32.0, 12.0, 0.0],
                [32.0, 12.0, 32.0],
                [0.0, 12.0, 32.0],
                [0.0, 24.0, 0.0],
                [64.0, 24.0, 0.0],
                [0.0, 24.0, 32.0],
                [64.0, 24.0, 0.0],
                [64.0, 24.0, 32.0],
                [0.0, 24.0, 32.0],
            ])]);
            let geometry = scene.slice([32.0, 16.0], 64.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, None);
            assert!(geometry.roof_vertices.iter().any(|point| point[1] == 12.0));
            assert!(geometry.roof_vertices.iter().any(|point| point[1] == 24.0));
            assert!(
                geometry
                    .roof_vertices
                    .iter()
                    .filter(|point| point[1] == 24.0)
                    .all(|point| point[0] >= 32.0)
            );
        }

        #[test]
        fn mesh_tiny_upper_surface_is_not_a_roof() {
            let scene = Scene::read(&[mesh(&[
                [-64.0, 0.0, -64.0],
                [64.0, 0.0, -64.0],
                [-64.0, 0.0, 64.0],
                [64.0, 0.0, -64.0],
                [64.0, 0.0, 64.0],
                [-64.0, 0.0, 64.0],
                [40.0, 12.0, 0.0],
                [44.0, 12.0, 0.0],
                [40.0, 12.0, 4.0],
                [44.0, 12.0, 0.0],
                [44.0, 12.0, 4.0],
                [40.0, 12.0, 4.0],
            ])]);
            let geometry = scene.slice([0.0, 0.0], 64.0, 0.0);

            assert_mesh_valid(&geometry);
            assert_eq!(geometry.mesh_top_y, None);
            assert!(geometry.roof_vertices.is_empty());
            assert!(geometry.roof_indices.is_empty());
        }

        #[test]
        fn mesh_shared_budget_rejects_a_partial_roof_polygon() {
            let polygon = [
                Vec3 {
                    x: 0.0,
                    y: 12.0,
                    z: 0.0,
                },
                Vec3 {
                    x: 1.0,
                    y: 12.0,
                    z: 0.0,
                },
                Vec3 {
                    x: 0.0,
                    y: 12.0,
                    z: 1.0,
                },
            ];
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            let mut vertex_map = HashMap::new();

            assert!(!push_mesh_polygon(
                &mut vertices,
                &mut indices,
                &mut vertex_map,
                &polygon,
                __max_mesh_vertices - 2,
                __max_mesh_indices - 2,
            ));
            assert!(vertices.is_empty());
            assert!(indices.is_empty());
            assert!(vertex_map.is_empty());
        }

        #[test]
        fn nearby_geometry_is_not_starved_by_the_global_triangle_order() {
            let mut far = mesh(&[
                [5_000.0, 0.0, 5_000.0],
                [5_010.0, 0.0, 5_000.0],
                [5_000.0, 0.0, 5_010.0],
            ]);
            far.indices = (0..=__max_triangles)
                .flat_map(|_| [0, 1, 2])
                .collect::<Vec<_>>()
                .into();
            let local = mesh(&[
                [-100.0, 0.0, -100.0],
                [100.0, 0.0, -100.0],
                [0.0, 0.0, 100.0],
                [-5.0, 0.0, 5.0],
                [5.0, 0.0, 5.0],
                [-5.0, 8.0, 5.0],
            ]);
            let moved = mesh(&[
                [995.0, 0.0, 995.0],
                [1_005.0, 0.0, 995.0],
                [995.0, 0.0, 1_005.0],
                [995.0, 0.0, 1_005.0],
                [1_005.0, 0.0, 1_005.0],
                [995.0, 8.0, 1_005.0],
            ]);
            let meshes = [far, local, moved];

            let local_scene = Scene::read_near(&meshes, [0.0, 0.0], 20.0);
            let local_geometry = local_scene.slice([0.0, 0.0], 20.0, 0.0);
            assert!(!local_geometry.surfaces.is_empty());
            assert!(!local_geometry.walls.is_empty());
            assert!(!local_geometry.truncated);

            let moved_scene = Scene::read_near(&meshes, [1_000.0, 1_000.0], 20.0);
            let moved_geometry = moved_scene.slice([1_000.0, 1_000.0], 20.0, 0.0);
            assert!(!moved_geometry.surfaces.is_empty());
            assert!(!moved_geometry.walls.is_empty());
            assert!(!moved_geometry.truncated);
        }
    }
}
