mod visibility {
    use crate::settings::ViolenceDistrictVisualSettings;
    use crate::shared::frame::DrawCommand;

    pub(super) fn player_limit(settings: &ViolenceDistrictVisualSettings) -> f32 {

        if !settings.player_max_distance.is_finite() || !settings.distance_culling.is_finite() {
            return 0.0;
        }
        settings.player_max_distance.min(settings.distance_culling)

    }

    pub(super) fn distance_opacity(distance: f32, limit: f32, fade: bool) -> f32 {

        if !distance.is_finite() || !limit.is_finite() || limit <= 0.0 || distance < 0.0 || distance > limit {
            return 0.0;
        }
        if fade {
            (1.0 - distance / limit).clamp(0.0, 1.0)
        } else {
            1.0
        }

    }

    pub(super) fn fade_commands(commands: &mut [DrawCommand], opacity: f32) {

        if opacity.is_finite() && opacity >= 1.0 {
            return;
        }
        let opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fade = |alpha: &mut u8| *alpha = (f32::from(*alpha) * opacity).round() as u8;
        for command in commands {
            match command {

                DrawCommand::TextLine { segments, .. } => {
                    for segment in segments {
                        fade(&mut segment.color[3]);
                    }
                }
                DrawCommand::AvatarCircle { alpha, fallback_color, .. } => {

                    fade(alpha);
                    fade(&mut fallback_color[3]);

                }
                DrawCommand::TextureRect { alpha, .. } => fade(alpha),
                DrawCommand::Line { color, .. }
                | DrawCommand::Rect { color, .. }
                | DrawCommand::FilledRoundedRect { color, .. }
                | DrawCommand::FilledMesh { color, .. }
                | DrawCommand::Circle { color, .. }
                | DrawCommand::FilledCircle { color, .. }
                | DrawCommand::Polygon { color, .. } => fade(&mut color[3]),

            }
        }

    }
}

#[allow(dead_code)]
mod world_observer {
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use crate::games::game_runtime::GameModifierHost;
    use crate::games::universal::engine::scene::assets::mesh::MeshAsset;
    use crate::games::universal::engine::scene::assets::{
        NativeShape, ResidentMeshState, load_mesh, read_asset_id, read_native_shape,
    };
    use crate::games::universal::engine::scene::native_asset;
    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess, read_value};
    use crate::sdk::Instance;
    use crate::services::world::{
        GeneratorProgress, PalletState, WorldEntityKind, WorldEntityObservation, WorldMeshEdge, WorldMeshGeometry,
        WorldMeshTriangle, WorldObservation, WorldPartGeometry,
    };
    use crate::shared::latest_slot::LatestSlot;
    use crate::shared::shared_math::Vec3;

    mod values {
        use super::*;
        use std::collections::{HashSet, VecDeque};

        pub(super) fn entity_position(instance: Instance<'_>) -> Option<crate::shared::shared_math::Vec3> {

            let mut queue = VecDeque::from([(instance, 0_u16)]);
            let mut seen = HashSet::new();
            while let Some((node, depth)) = queue.pop_front() {

                if !seen.insert(node.address) {
                    continue;
                }
                if seen.len() > __max_entity_position_nodes {
                    break;
                }
                if let Some(position) = base_part_position(node) {
                    return Some(position);
                }
                if depth < __max_entity_position_depth {
                    for child in node.children().ok()? {
                        queue.push_back((child, depth + 1));
                    }
                }

            }
            None

        }

        pub(super) fn base_part_position(instance: Instance<'_>) -> Option<crate::shared::shared_math::Vec3> {

            let class = instance.class().ok()?;
            if !is_base_part_class(&class) {
                return None;
            }
            instance.position().ok().flatten().filter(position_is_finite)

        }

        pub(super) fn position_is_finite(position: &crate::shared::shared_math::Vec3) -> bool {

            position.x.is_finite() && position.y.is_finite() && position.z.is_finite()

        }

        pub(super) fn is_world_entity_class(kind: WorldEntityKind, class: &str) -> bool {

            class == "Model" || (kind == WorldEntityKind::Pallet && class == "MeshPart")

        }

        pub(super) fn classify_world_entity(name: &str) -> Option<WorldEntityKind> {

            let normalized = normalize_world_name(name)?;
            let numbered_generator = normalized
                .strip_prefix("generator")
                .is_some_and(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                });
            let lettered_exit_gate = normalized
                .strip_prefix("exitgate")
                .is_some_and(|suffix| {
                    suffix.len() == 1 && suffix.bytes().all(|byte| byte.is_ascii_alphabetic())
                });
            if normalized == "generator" || numbered_generator {
                Some(WorldEntityKind::Generator)
            } else if normalized == "gate" || normalized == "exitgate" || lettered_exit_gate {
                Some(WorldEntityKind::ExitGate)
            } else if normalized == "hook" {
                Some(WorldEntityKind::Hook)
            } else if normalized == "palletwrong" || normalized == "palletmodel" {
                Some(WorldEntityKind::Pallet)
            } else if normalized == "window" || normalized == "windowframe" {
                Some(WorldEntityKind::Window)
            } else if normalized == "hatch" {
                Some(WorldEntityKind::Hatch)
            } else {
                None
            }

        }

        fn normalize_world_name(name: &str) -> Option<String> {

            let mut normalized = String::with_capacity(name.len());
            let mut separated = false;

            for character in name.chars() {
                if character.is_ascii_alphanumeric() {

                    normalized.push(character.to_ascii_lowercase());
                    separated = false;

                } else if matches!(character, '_' | '-' | ' ') && !normalized.is_empty() && !separated {
                    separated = true;
                } else {
                    return None;
                }
            }

            (!normalized.is_empty() && !separated).then_some(normalized)

        }

        pub(super) fn read_pallet(instance: Instance<'_>, map: usize) -> Option<(PalletState, Vec3)> {

            let parent = instance.parent().ok().flatten()?;
            let name = instance.name().ok()?;
            let class = instance.class().ok()?;
            let collection = parent.name().ok()?.eq_ignore_ascii_case("Pallets");
            pallet_scope(parent, map)?;
            let destroyed = pallet_destroyed(instance);
            let (state, interaction_position) = if destroyed {

                if (!collection && parent.address != map)
                    || !((class == "Model" && name.eq_ignore_ascii_case("Palletwrong"))
                        || (class == "MeshPart" && name.eq_ignore_ascii_case("PalletModel")))
                {
                    return None;
                }
                (PalletState::Destroyed, entity_position(instance)?)

            } else if class == "MeshPart" && name.eq_ignore_ascii_case("PalletModel") {

                // a mesh inside Palletwrong is geometry, not another gameplay entity.
                if !collection && parent.address != map {
                    return None;
                }
                (pallet_part_state(instance, parent.address)?, base_part_position(instance)?)

            } else if class == "Model" && name.eq_ignore_ascii_case("Palletwrong") {

                if !collection && parent.address != map {
                    return None;
                }
                let primary = if collection {
                    None
                } else {
                    Some(instance.primary_part().ok().flatten()?.address)
                };
                let mut primary_seen = primary.is_none();
                let mut seen = [false; 2];
                let mut state = None;
                let mut interaction_position = None;
                for child in instance.children_complete(__max_entity_position_nodes).ok()? {

                    let name = child.name().ok()?;
                    let index = if name.eq_ignore_ascii_case("HumanoidRootPart") {
                        0
                    } else if name.eq_ignore_ascii_case("PrimaryPartPallet") {
                        1
                    } else {
                        continue;
                    };
                    if seen[index] {
                        return None;
                    }
                    seen[index] = true;
                    primary_seen |= primary == Some(child.address);
                    let next = pallet_part_state(child, instance.address)?;
                    if state.is_some_and(|state| state != next) {
                        return None;
                    }
                    if child.name().ok()? != name {
                        return None;
                    }
                    state = Some(next);
                    let position = base_part_position(child)?;
                    if index == 1 || interaction_position.is_none() {
                        interaction_position = Some(position);
                    }

                }
                if !primary_seen
                    || primary.is_some_and(|primary| {
                        instance.primary_part().ok().flatten().map(|part| part.address) != Some(primary)
                    })
                {
                    return None;
                }
                (state?, interaction_position?)

            } else {
                return None;
            };
            if instance.parent().ok()?.map(|parent| parent.address) != Some(parent.address)
                || instance.name().ok()? != name
                || instance.class().ok()? != class
                || pallet_destroyed(instance) != destroyed
                || (collection && !parent.name().ok()?.eq_ignore_ascii_case("Pallets"))
            {
                return None;
            }
            pallet_scope(parent, map)?;
            Some((state, interaction_position))

        }

        fn pallet_destroyed(instance: Instance<'_>) -> bool {

            instance.typed_attributes().ok().flatten().and_then(|attributes| attributes.boolean("Destroyed"))
                == Some(true)

        }

        #[cfg(test)]
        pub(super) fn read_pallet_state(instance: Instance<'_>, map: usize) -> Option<PalletState> {

            read_pallet(instance, map).map(|(state, _)| state)

        }

        pub(super) fn pallet_scope(mut parent: Instance<'_>, map: usize) -> Option<()> {

            if map == 0 {
                return None;
            }
            for _ in 0..=__max_world_depth {

                if parent.address == map {
                    return Some(());
                }
                let name = parent.name().ok()?;
                if name.eq_ignore_ascii_case("Palletwrong") || name.eq_ignore_ascii_case("PalletModel") {
                    return None;
                }
                parent = parent.parent().ok().flatten()?;

            }
            None

        }

        pub(super) fn pallet_part_state(part: Instance<'_>, parent: usize) -> Option<PalletState> {

            let class = part.class().ok()?;
            if !is_base_part_class(&class) || part.parent().ok()?.map(|parent| parent.address) != Some(parent) {
                return None;
            }
            let primitive = part.primitive().ok().flatten()?;
            let rotation = part.rotation().ok().flatten()?;
            let up_length = rotation.data[1].powi(2) + rotation.data[4].powi(2) + rotation.data[7].powi(2);

            if !rotation.data.into_iter().all(f32::is_finite)
                || !(0.99..=1.01).contains(&up_length)
                || part.primitive().ok()? != Some(primitive)
                || part.parent().ok()?.map(|parent| parent.address) != Some(parent)
                || part.class().ok()? != class
            {
                return None;
            }
            Some(if rotation.data[4].abs() >= 0.65 {
                PalletState::Available
            } else {
                PalletState::Dropped
            })

        }

        pub(super) fn read_generator_progress(
            process: &dyn ProcessIo,
            generator: Instance<'_>,
        ) -> Option<GeneratorProgress> {

            let typed = generator.typed_attributes().ok().flatten();
            let current = typed
                .as_ref()
                .and_then(|attributes| attributes.number("RepairProgress"))
                .or_else(|| {
                    typed.is_none().then(|| generator.attribute_number("RepairProgress").ok().flatten()).flatten()
                })
                .filter(|value| value.is_finite() && (0.0..=100.0).contains(value));
            if let Some(current) = current {
                return Some(GeneratorProgress { current: current as f32, maximum: 100.0 });
            }

            let current = read_progress_value(process, generator, &["RepairProgress", "Progress"])?;
            let maximum =
                read_progress_value(process, generator, &["RepairProgressMax", "MaxRepairProgress", "MaxProgress"])?;
            (maximum > 0.0 && current >= 0.0 && current <= maximum).then_some(GeneratorProgress { current, maximum })

        }

        pub(super) fn read_generator_activity(generator: Instance<'_>) -> crate::services::world::GeneratorActivity {

            let mut activity = crate::services::world::GeneratorActivity::default();
            let parent = generator.parent().ok().flatten().map(|parent| parent.address);
            let Some(attributes) = generator.typed_attributes().ok().flatten() else {
                return activity;
            };
            if parent.is_none() || generator.parent().ok().flatten().map(|parent| parent.address) != parent {
                return activity;
            }
            let count = |name| attributes.number(name).filter(|value| {
                value.is_finite() && *value >= 0.0 && *value <= f64::from(u32::MAX) && value.fract() == 0.0
            }).map(|value| value as u32);
            activity.repairing = count("PlayersRepairingCount");
            activity.kicks = count("kickcount");
            activity.paused = attributes.boolean("ProgressPaused");
            activity

        }

        pub(super) fn read_progress_value(
            process: &dyn ProcessIo,
            instance: Instance<'_>,
            names: &[&str],
        ) -> Option<f32> {

            let children = instance
                .children_complete(4_096)
                .ok()?
                .into_iter()
                .map(|child| child.name().map(|name| (child, name)))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            for name in names {

                let mut candidates = children.iter().filter(|(_, actual)| actual.as_str() == *name);
                let Some((child, _)) = candidates.next() else {
                    continue;
                };
                if candidates.next().is_some()
                    || child.parent().ok()?.map(|parent| parent.address) != Some(instance.address)
                {
                    return None;
                }
                let class = child.class().ok()?;
                let (offset, integer) = match class.as_str() {

                    "NumberValue" | "DoubleConstrainedValue" => (offsets::misc::__value, false),
                    "IntValue" | "IntConstrainedValue" => (offsets::misc::__value, true),
                    "StatsItem" | "IntValueInstance" | "DoubleValueInstance" => {
                        (offsets::stats_item::__value, false)
                    }
                    _ => return None,

                };
                let address = child.address.checked_add(offset)?;
                let value = if integer {
                    read_value::<i64>(process, address).ok()? as f64
                } else {
                    read_value::<f64>(process, address).ok()?
                };
                if !value.is_finite()
                    || !(0.0..=100_000.0).contains(&value)
                    || child.parent().ok()?.map(|parent| parent.address) != Some(instance.address)
                    || child.class().ok()? != class
                    || child.name().ok()? != *name
                {
                    return None;
                }
                return Some(value as f32);

            }
            None

        }
    }
    use values::*;

    const __world_scan_interval: Duration = Duration::from_millis(500);
    const __max_world_nodes: usize = 4_096;
    const __max_world_depth: u16 = 12;
    const __max_entity_position_nodes: usize = 512;
    const __max_entity_position_depth: u16 = 8;
    const __max_entity_geometry_parts: usize = 96;
    const __max_world_issues: usize = 16;
    const __mesh_retry_delay: Duration = Duration::from_secs(30);
    const __crease_dot: f32 = 0.25;

    #[derive(Debug)]
    struct WorldScanRequest {
        workspace: usize,
    }

    #[derive(Debug, Default)]
    struct WorldMailbox {
        request: LatestSlot<WorldScanRequest>,
        result: LatestSlot<(usize, Result<WorldObservation, String>)>,
    }

    pub(crate) struct WorldObserver {
        mailbox: Arc<WorldMailbox>,
        running: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
        last_request: Option<Instant>,
        workspace: usize,
    }

    impl WorldObserver {
        pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {

            let mailbox = Arc::new(WorldMailbox::default());
            let worker_mailbox = Arc::clone(&mailbox);
            let running = Arc::new(AtomicBool::new(true));
            let worker_running = Arc::clone(&running);
            let thread = thread::Builder::new()
                .name("a7omic-violence-world".to_string())
                .spawn(move || {

                    let mut meshes =
                        process.try_clone_reader().map_err(|error| error.to_string()).and_then(Meshes::spawn);
                    let mut mesh_retry_at = Instant::now() + __mesh_retry_delay;
                    while worker_running.load(Ordering::Acquire) {

                        let Some(request) = worker_mailbox.request.wait(Duration::from_millis(50)) else {
                            continue;
                        };
                        if !worker_running.load(Ordering::Acquire) {
                            break;
                        }
                        let result = scan_world(&process, request.workspace).map(|mut observation| {

                            if !worker_running.load(Ordering::Acquire) {
                                return observation;
                            }
                            if meshes.is_err() && Instant::now() >= mesh_retry_at {

                                meshes = process
                                    .try_clone_reader()
                                    .map_err(|error| error.to_string())
                                    .and_then(Meshes::spawn);
                                mesh_retry_at = Instant::now() + __mesh_retry_delay;

                            }
                            let result = match meshes.as_mut() {

                                Ok(meshes) => {

                                    let result = meshes.refresh(&mut observation.entities);
                                    meshes.record_issues(&mut observation);
                                    result

                                }
                                Err(error) => Err(error.clone()),

                            };
                            if let Err(error) = result {

                                record_issue(&mut observation, request.workspace, "mesh worker", &error);
                                if meshes.is_ok() {

                                    meshes = Err(error);
                                    mesh_retry_at = Instant::now() + __mesh_retry_delay;

                                }

                            }
                            let missing = observation
                                .entities
                                .iter()
                                .flat_map(|entity| &entity.geometry)
                                .filter(|part| part.mesh.is_none())
                                .count();
                            if missing != 0 {
                                record_issue(
                                    &mut observation,
                                    request.workspace,
                                    "exact geometry",
                                    format_args!("{missing} visible parts are unresolved"),
                                );
                            }
                            observation

                        });

                        if !worker_running.load(Ordering::Acquire) {
                            break;
                        }
                        worker_mailbox.result.publish((request.workspace, result));

                    }

                })
                .map_err(|error| {
                    format!("violence district world observer could not start: {error}")
                })?;
            Ok(Self {
                mailbox,
                running,
                thread: Some(thread),
                last_request: None,
                workspace: 0,
            })

        }

        pub(crate) fn refresh(
            &mut self,
            host: &dyn GameModifierHost,
            now: Instant,
        ) -> Option<Result<WorldObservation, String>> {

            let workspace = host.workspace();
            if workspace == 0 {

                self.workspace = 0;
                self.last_request = None;

            } else if self.workspace != workspace
                || self.last_request.is_none_or(|last| now.saturating_duration_since(last) >= __world_scan_interval)
            {

                self.workspace = workspace;
                self.last_request = Some(now);
                self.mailbox.request.publish(WorldScanRequest { workspace });

            }
            self.mailbox
                .result
                .take()
                .filter(|(source, _)| workspace != 0 && *source == workspace)
                .map(|(_, result)| result)

        }

        pub(crate) fn stopped(&self) -> bool {

            self.thread.as_ref().is_some_and(JoinHandle::is_finished)

        }
    }

    impl Drop for WorldObserver {
        fn drop(&mut self) {

            self.running.store(false, Ordering::Release);
            self.mailbox.request.wake();
            // the worker owns its reader until the in-flight scan ends.
            drop(self.thread.take());

        }
    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/world/world.services/world_observer/inline___world_observer_tests.rs"]
    mod world_observer_tests;

    fn scan_world(process: &dyn ProcessIo, workspace_address: usize) -> Result<WorldObservation, String> {

        let mut observation = WorldObservation {
            updated_at_ms: crate::shared::time::unix_ms(),
            ..Default::default()
        };
        let workspace = Instance::new(process, workspace_address);
        let Some(map) = find_map(workspace)? else {
            return Ok(observation);
        };
        if map.parent().map_err(|error| error.to_string())?.map(|parent| parent.address) != Some(workspace_address) {
            return Err("world map ancestry changed before the scan".into());
        }
        let mut seen = HashSet::new();
        for (instance, class) in world_nodes(map, &mut observation)? {

            let name = match instance.name() {

                Ok(name) => name,
                Err(error) => {

                    record_issue(&mut observation, instance.address, "name", error);
                    continue;

                }

            };
            let Some(kind) = classify_world_entity(&name) else {
                continue;
            };
            if !is_world_entity_class(kind, &class) {
                continue;
            }
            let pallet = if kind == WorldEntityKind::Pallet {

                let Some(pallet) = read_pallet(instance, map.address) else {
                    continue;
                };
                Some(pallet)

            } else {
                None
            };
            let pallet_state = pallet.map(|(state, _)| state);
            let result = match kind {

                WorldEntityKind::Window => {

                    let geometry = window_geometry(process, instance);
                    let occlusion_parts = geometry.iter().map(|part| part.address).collect();

                    Ok((geometry, occlusion_parts))

                }
                WorldEntityKind::ExitGate => gate_geometry(process, instance),
                WorldEntityKind::Generator => generator_geometry(process, instance),
                _ => entity_geometry(process, instance),

            };
            let geometry_failed = result.is_err();
            let (geometry, occlusion_parts) = match result {

                Ok(geometry) => geometry,
                Err(error) => {

                    record_issue(&mut observation, instance.address, "geometry", error);
                    (Vec::new(), Vec::new())

                }

            };
            if matches!(
            kind,
            WorldEntityKind::Generator
                | WorldEntityKind::Pallet
                | WorldEntityKind::Window
                | WorldEntityKind::ExitGate
                | WorldEntityKind::Hook
        ) && geometry.is_empty()
                && !geometry_failed
            {
                continue;
            }
            let position = if let Some((_, position)) = pallet {
                Some(position)
            } else if kind == WorldEntityKind::ExitGate {
                gate_position(instance)
            } else if kind == WorldEntityKind::Hatch {
                entity_position(instance)
            } else {
                geometry_center(&geometry).or_else(|| entity_position(instance))
            };
            let Some(position) = position else {

                record_issue(&mut observation, instance.address, "position", "no current finite part position");
                continue;

            };
            if !seen.insert(instance.address) {
                continue;
            }
            observation.entities.push(WorldEntityObservation {
                address: instance.address,
                kind,
                name,
                position,
                geometry,
                occlusion_parts,
                generator_progress: (kind == WorldEntityKind::Generator)
                    .then(|| read_generator_progress(process, instance))
                    .flatten(),
                pallet_state,
                generator_activity: if kind == WorldEntityKind::Generator {
                    read_generator_activity(instance)
                } else {
                    Default::default()
                },
            });

        }
        if find_map(workspace)?.map(|current| current.address) != Some(map.address)
            || map.parent().map_err(|error| error.to_string())?.map(|parent| parent.address) != Some(workspace_address)
        {
            return Err("world map changed during the scan".into());
        }
        Ok(observation)

    }

    fn record_issue(observation: &mut WorldObservation, address: usize, stage: &str, error: impl std::fmt::Display) {

        if observation.issues.len() < __max_world_issues {
            observation.issues.push(format!("{stage} at {address:#x}: {error}"));
        } else if observation.issues.len() == __max_world_issues {
            observation.issues.push("Additional world read issues omitted".into());
        }

    }

    fn find_map(workspace: Instance<'_>) -> Result<Option<Instance<'_>>, String> {

        if let Some(map) = workspace.find_child("Map").map_err(|error| error.to_string())? {
            return Ok(Some(map));
        }
        workspace.find_child("CurrentMap").map_err(|error| error.to_string())

    }

    mod world_geometry {
        use super::*;

        #[derive(Clone, Copy)]
        enum GeometrySelection {
            Entity,
            Generator,
        }

        pub(super) fn entity_geometry(
            process: &dyn ProcessIo,
            instance: Instance<'_>,
        ) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {

            let parts = entity_parts(instance)?;

            read_geometry_parts(process, instance.address, parts, GeometrySelection::Entity)

        }

        pub(super) fn generator_geometry(
            process: &dyn ProcessIo,
            instance: Instance<'_>,
        ) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {

            let parts = entity_parts(instance)?;

            read_geometry_parts(process, instance.address, parts, GeometrySelection::Generator)

        }

        fn entity_parts<'a>(instance: Instance<'a>) -> Result<Vec<(Instance<'a>, String)>, String> {

            let descendants = instance
                .descendants_complete(__max_entity_position_nodes, __max_entity_position_depth)
                .map_err(|error| error.to_string())?;
            let mut parts = Vec::with_capacity(descendants.len() + 1);
            let mut seen_parts = HashSet::new();
            let root_class = instance.class().map_err(|error| error.to_string())?;

            if is_base_part_class(&root_class) && seen_parts.insert(instance.address) {
                parts.push((instance, root_class));
            }
            for (child, _) in descendants {

                let class = child.class().map_err(|error| error.to_string())?;

                if class.is_empty() {
                    return Err("world entity child class is unavailable".to_string());
                }
                if is_base_part_class(&class) && seen_parts.insert(child.address) {
                    parts.push((child, class));
                }

            }

            Ok(parts)

        }

        pub(super) fn gate_geometry(
            process: &dyn ProcessIo,
            instance: Instance<'_>,
        ) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {

            let parts = gate_parts(instance)?;

            read_geometry_parts(process, instance.address, parts, GeometrySelection::Entity)

        }

        fn gate_parts<'a>(instance: Instance<'a>) -> Result<Vec<(Instance<'a>, String)>, String> {

            let mut box_part = None;
            let mut lever_main = None;
            for child in instance.children_complete(32).map_err(|error| error.to_string())? {

                if child
                    .parent()
                    .map_err(|error| error.to_string())?
                    .is_none_or(|parent| parent.address != instance.address)
                {
                    continue;
                }
                let name = child.name().map_err(|error| error.to_string())?;
                let class = child.class().map_err(|error| error.to_string())?;
                if name.eq_ignore_ascii_case("Box") && is_base_part_class(&class) {

                    if box_part.replace((child, class)).is_some() {
                        return Err("exit gate has duplicate canonical Box parts".into());
                    }
                    continue;

                }
                if !name.eq_ignore_ascii_case("ExitLever") || class != "Model" {
                    continue;
                }
                for part in child.children_complete(32).map_err(|error| error.to_string())? {

                    if part
                        .parent()
                        .map_err(|error| error.to_string())?
                        .is_none_or(|parent| parent.address != child.address)
                    {
                        continue;
                    }
                    let part_name = part.name().map_err(|error| error.to_string())?;
                    let part_class = part.class().map_err(|error| error.to_string())?;
                    if part_name.eq_ignore_ascii_case("Main") && is_base_part_class(&part_class) {
                        if lever_main.replace((part, part_class)).is_some() {
                            return Err("exit gate has duplicate canonical lever Main parts".into());
                        }
                    }

                }

            }

            Ok(box_part.into_iter().chain(lever_main).collect())

        }

        pub(super) fn gate_position(instance: Instance<'_>) -> Option<Vec3> {

            let parts = gate_parts(instance).ok()?;

            parts
                .iter()
                .find(|(part, _)| {
                    part.name()
                        .ok()
                        .is_some_and(|name| name.eq_ignore_ascii_case("Main"))
                })
                .or_else(|| parts.first())
                .and_then(|(part, _)| base_part_position(*part))

        }

        fn read_geometry_parts<'a>(
            process: &dyn ProcessIo,
            root: usize,
            parts: Vec<(Instance<'a>, String)>,
            selection: GeometrySelection,
        ) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {

            let mut visual = Vec::new();
            let mut occlusion_parts = Vec::new();

            for (child, class) in parts {

                if !part_belongs_to(child, root) {
                    continue;
                }
                occlusion_parts.push(child.address);
                let name = child.name().map_err(|error| error.to_string())?;
                let skip = match selection {

                    GeometrySelection::Entity => is_helper_part(&name),
                    GeometrySelection::Generator => is_generator_non_silhouette_part(child, root, &name),

                };
                if skip {
                    continue;
                }
                let address = child
                    .address
                    .checked_add(offsets::base_part::__transparency)
                    .ok_or_else(|| "world entity part address overflow".to_string())?;
                let transparency = read_value::<f32>(process, address).map_err(|error| error.to_string())?;
                if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
                    return Err("world entity part transparency is invalid".to_string());
                }
                if transparency >= 0.999 {
                    continue;
                }
                let part = read_part_geometry(process, child, &class)
                    .ok_or_else(|| "world entity part geometry is unavailable".to_string())?;
                if !part_belongs_to(child, root) {

                    occlusion_parts.pop();
                    continue;

                }
                if visual.len() == __max_entity_geometry_parts {
                    return Err("world entity geometry part limit exceeded".to_string());
                }
                visual.push(part);

            }

            occlusion_parts.sort_unstable();
            occlusion_parts.dedup();
            Ok((visual, occlusion_parts))

        }

        fn part_belongs_to(mut part: Instance<'_>, root: usize) -> bool {

            if part.address == root {
                return true;
            }
            let mut seen = HashSet::new();

            for _ in 0..=__max_entity_position_depth {

                if !seen.insert(part.address) {
                    return false;
                }
                let Some(parent) = part.parent().ok().flatten() else {
                    return false;
                };
                if parent.address == root {
                    return true;
                }
                let nested_entity =
                    parent.name().ok().and_then(|name| classify_world_entity(&name)).is_some_and(|kind| {
                        parent.class().ok().is_some_and(|class| is_world_entity_class(kind, &class))
                    });
                if nested_entity {
                    return false;
                }
                part = parent;

            }

            false

        }

        pub(super) fn window_geometry(process: &dyn ProcessIo, instance: Instance<'_>) -> Vec<WorldPartGeometry> {

            let Ok(children) = instance.children() else {
                return Vec::new();
            };

            children
                .into_iter()
                .find_map(|child| {

                    let name = child.name().ok()?;

                    if !name.eq_ignore_ascii_case("inviswall") {
                        return None;
                    }
                    let class = child.class().ok()?;

                    is_base_part_class(&class).then(|| read_part_geometry(process, child, &class)).flatten()

                })
                .into_iter()
                .collect()

        }

        pub(super) fn read_part_geometry(
            process: &dyn ProcessIo,
            instance: Instance<'_>,
            class: &str,
        ) -> Option<WorldPartGeometry> {

            let primitive_field = instance.address.checked_add(offsets::base_part::__primitive)?;
            let primitive = read_value::<usize>(process, primitive_field).ok().filter(|value| *value != 0)?;
            let position = read_value(process, primitive.checked_add(offsets::primitive::__position)?).ok()?;
            let rotation: crate::shared::shared_math::Mat3 =
                read_value(process, primitive.checked_add(offsets::primitive::__rotation)?).ok()?;
            let size: Vec3 = read_value(process, primitive.checked_add(offsets::primitive::__size)?).ok()?;

            if !position_is_finite(&position)
                || !position_is_finite(&size)
                || !rotation.data.into_iter().all(f32::is_finite)
                || size.x <= 0.0
                || size.y <= 0.0
                || size.z <= 0.0
            {
                return None;
            }
            let (mesh_id, authored_scale, mesh) = match part_mesh(process, instance, class) {

                PartMesh::Remote { id, scale } => (Some(id), scale, None),
                PartMesh::Native => (
                    None,
                    None,
                    read_native_shape(process, instance.address, class).ok().flatten().and_then(native_geometry),
                ),
                PartMesh::Unresolved => (None, None, None),

            };
            if read_value::<usize>(process, primitive_field).ok() != Some(primitive)
                || instance.class().ok().as_deref() != Some(class)
            {
                return None;
            }
            Some(WorldPartGeometry {
                address: instance.address,
                position,
                rotation,
                size,
                authored_scale,
                mesh_id,
                mesh,
            })

        }

        enum PartMesh {
            Native,
            Remote { id: u64, scale: Option<Vec3> },
            Unresolved,
        }

        fn part_mesh(process: &dyn ProcessIo, instance: Instance<'_>, class: &str) -> PartMesh {

            if matches!(class, "MeshPart" | "UnionOperation") {
                return read_asset_id(
                    process,
                    match instance.address.checked_add(offsets::mesh_part::__mesh_id) {

                        Some(address) => address,
                        None => return PartMesh::Unresolved,

                    },
                )
                .map(|id| PartMesh::Remote { id, scale: None })
                .unwrap_or(PartMesh::Unresolved);
            }
            let Ok(children) = instance.children_complete(64) else {
                return PartMesh::Native;
            };
            let mut meshes = children.into_iter().filter(|child| child.class().ok().as_deref() == Some("SpecialMesh"));
            let Some(mesh) = meshes.next() else {
                return PartMesh::Native;
            };
            if meshes.next().is_some() {
                return PartMesh::Unresolved;
            }
            let Some(address) = mesh.address.checked_add(offsets::special_mesh::__mesh_id) else {
                return PartMesh::Unresolved;
            };
            let Some(id) = read_asset_id(process, address) else {
                return PartMesh::Unresolved;
            };
            let scale = mesh
                .address
                .checked_add(offsets::special_mesh::__scale)
                .and_then(|address| read_value::<Vec3>(process, address).ok())
                .filter(valid_mesh_scale)
                .unwrap_or(Vec3 { x: 1.0, y: 1.0, z: 1.0 });

            PartMesh::Remote { id, scale: Some(scale) }

        }

        fn valid_mesh_scale(scale: &Vec3) -> bool {

            scale.x.is_finite()
                && scale.y.is_finite()
                && scale.z.is_finite()
                && scale.x.abs() > 0.0001
                && scale.y.abs() > 0.0001
                && scale.z.abs() > 0.0001

        }

        pub(super) fn native_geometry(shape: NativeShape) -> Option<Arc<WorldMeshGeometry>> {

            type Cached = OnceLock<Result<Arc<WorldMeshGeometry>, String>>;
            static __block: Cached = Cached::new();
            static __ball: Cached = Cached::new();
            static __cylinder: Cached = Cached::new();
            static __wedge: Cached = Cached::new();
            static __corner: Cached = Cached::new();
            let cache = match shape {

                NativeShape::Block => &__block,
                NativeShape::Ball => &__ball,
                NativeShape::Cylinder => &__cylinder,
                NativeShape::Wedge => &__wedge,
                NativeShape::CornerWedge => &__corner,

            };
            cache
                .get_or_init(|| build_mesh_geometry(native_asset(shape)).map(Arc::new))
                .as_ref()
                .ok()
                .map(Arc::clone)

        }

        #[derive(Clone, Copy)]
        struct MeshEdgeState {
            faces: [u32; 2],
            face_count: u8,
            normal: [f32; 3],
            crease: bool,
        }

        pub(super) fn build_mesh_geometry(asset: MeshAsset) -> Result<WorldMeshGeometry, String> {

            let render_vertices = Arc::clone(&asset.vertices);
            let render_indices = Arc::clone(&asset.indices);
            let mut vertices = Vec::new();
            let mut welded = HashMap::new();
            let mut source_to_welded = Vec::with_capacity(asset.vertices.len());

            for vertex in asset.vertices.iter() {

                let position = Vec3 {
                    x: vertex.position[0],
                    y: vertex.position[1],
                    z: vertex.position[2],
                };
                let key = mesh_vertex_key(position);
                let index = *welded.entry(key).or_insert_with(|| {

                    let index = vertices.len() as u32;

                    vertices.push(position);
                    index

                });

                source_to_welded.push(index);

            }

            let mut triangles = Vec::with_capacity(asset.indices.len() / 3);
            let mut edges = HashMap::<(u32, u32), MeshEdgeState>::new();

            for face in asset.indices.chunks_exact(3) {

                let vertices_for_face = match (
                    source_to_welded.get(face[0] as usize),
                    source_to_welded.get(face[1] as usize),
                    source_to_welded.get(face[2] as usize),
                ) {

                    (Some(a), Some(b), Some(c)) => [*a, *b, *c],
                    _ => continue,

                };
                if vertices_for_face[0] == vertices_for_face[1]
                    || vertices_for_face[1] == vertices_for_face[2]
                    || vertices_for_face[2] == vertices_for_face[0]
                {
                    continue;
                }
                let Some(normal) = face_normal(
                    vertices[vertices_for_face[0] as usize],
                    vertices[vertices_for_face[1] as usize],
                    vertices[vertices_for_face[2] as usize],
                ) else {
                    continue;
                };
                let face_index = triangles.len() as u32;

                triangles.push(WorldMeshTriangle { vertices: vertices_for_face });
                for [start, end] in [
                    [vertices_for_face[0], vertices_for_face[1]],
                    [vertices_for_face[1], vertices_for_face[2]],
                    [vertices_for_face[2], vertices_for_face[0]],
                ] {

                    let key = if start < end { (start, end) } else { (end, start) };

                    edges
                        .entry(key)
                        .and_modify(|edge| {

                            if edge.face_count == 1 {

                                edge.faces[1] = face_index;
                                edge.crease = normal_dot(edge.normal, normal).abs() < __crease_dot;

                            } else {
                                edge.crease = true;
                            }
                            edge.face_count = edge.face_count.saturating_add(1);

                        })
                        .or_insert(MeshEdgeState { faces: [face_index, 0], face_count: 1, normal, crease: false });

                }

            }

            let edges = edges
                .into_iter()
                .map(|((start, end), edge)| WorldMeshEdge {
                    vertices: [start, end],
                    faces: edge.faces,
                    face_count: edge.face_count,
                    crease: edge.crease || edge.face_count > 2,
                })
                .collect::<Vec<_>>();

            if vertices.is_empty() || triangles.is_empty() || edges.is_empty() {
                return Err("mesh topology is empty".to_string());
            }

            Ok(WorldMeshGeometry {
                vertices: Arc::from(vertices),
                triangles: Arc::from(triangles),
                edges: Arc::from(edges),
                render_vertices,
                render_indices,
                center: Vec3 { x: asset.center[0], y: asset.center[1], z: asset.center[2] },
                extent: Vec3 { x: asset.extent[0], y: asset.extent[1], z: asset.extent[2] },
            })

        }

        pub(super) fn mesh_vertex_key(position: Vec3) -> (i64, i64, i64) {

            let quantize = |value: f32| (value as f64 * 10_000.0).round() as i64;

            (quantize(position.x), quantize(position.y), quantize(position.z))

        }

        pub(super) fn face_normal(a: Vec3, b: Vec3, c: Vec3) -> Option<[f32; 3]> {

            let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
            let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
            let normal = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            let length = normal_dot(normal, normal).sqrt();

            (length.is_finite() && length > 0.000001)
                .then(|| [normal[0] / length, normal[1] / length, normal[2] / length])

        }

        pub(super) fn normal_dot(left: [f32; 3], right: [f32; 3]) -> f32 {

            left[0] * right[0] + left[1] * right[1] + left[2] * right[2]

        }

        pub(super) fn geometry_center(parts: &[WorldPartGeometry]) -> Option<crate::shared::shared_math::Vec3> {

            if parts.is_empty() {
                return None;
            }
            let total = parts.iter().fold(crate::shared::shared_math::Vec3::default(), |total, part| crate::shared::shared_math::Vec3 {
                x: total.x + part.position.x,
                y: total.y + part.position.y,
                z: total.z + part.position.z,
            });
            let count = parts.len() as f32;

            Some(crate::shared::shared_math::Vec3 { x: total.x / count, y: total.y / count, z: total.z / count })

        }

        pub(super) fn is_base_part_class(class: &str) -> bool {

            matches!(
        class,
        "Part"
            | "MeshPart"
            | "UnionOperation"
            | "WedgePart"
            | "CornerWedgePart"
            | "TrussPart"
            | "SpawnLocation"
            | "Seat"
            | "VehicleSeat"
    )

        }

        pub(super) fn is_visual_part_class(class: &str) -> bool {

            matches!(
        class,
        "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart" | "TrussPart"
    )

        }

        pub(super) fn is_helper_part(name: &str) -> bool {

            let normalized = name.to_ascii_lowercase();

            normalized == "humanoidrootpart"
                || normalized == "primarypartpallet"
                || normalized == "palletpoint"
                || normalized.contains("hitbox")
                || normalized.contains("collision")
                || normalized.contains("prompt")
                || normalized.contains("trigger")
                || normalized.contains("interaction")

        }

        fn is_generator_support_part(name: &str) -> bool {

            let normalized = normalize_part_name(name);

            ["cable", "wire", "hose", "cord", "generatorpoint", "geninvis", "rootpart"]
                .iter()
                .any(|token| {
                    normalized == *token || normalized.starts_with(token) || normalized.ends_with(token)
                })

        }

        fn is_generator_non_silhouette_part(part: Instance<'_>, root: usize, name: &str) -> bool {

            if is_generator_non_silhouette_name(name) {
                return true;
            }

            let mut current = part;
            let mut seen = HashSet::new();
            for _ in 0..=__max_entity_position_depth {

                if !seen.insert(current.address) {
                    return false;
                }
                let Some(parent) = current.parent().ok().flatten() else {
                    return false;
                };
                if parent.address == root {
                    return false;
                }
                if parent.name().ok().is_some_and(|name| is_generator_non_silhouette_name(&name)) {
                    return true;
                }
                current = parent;

            }

            false

        }

        fn is_generator_non_silhouette_name(name: &str) -> bool {

            is_helper_part(name) || is_generator_support_part(name)

        }

        fn normalize_part_name(name: &str) -> String {

            name.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|character| character.to_ascii_lowercase())
                .collect()

        }
    }
    use world_geometry::*;

    mod world_discovery {
        use std::collections::VecDeque;

        use super::*;

        const __max_world_references: usize = 32_768;

        pub(super) fn world_nodes<'a>(
            map: Instance<'a>,
            observation: &mut WorldObservation,
        ) -> Result<Vec<(Instance<'a>, String)>, String> {

            let mut found = Vec::new();
            let mut queue = VecDeque::from([(map, 0_u16, None)]);
            let mut seen = HashSet::from([map.address]);
            let mut containers = 1;
            while let Some((parent, depth, owner)) = queue.pop_front() {

                let remaining = __max_world_references.saturating_sub(seen.len());
                let children = parent.children_complete(remaining).map_err(|error| error.to_string())?;
                for child in children {

                    if child
                        .parent()
                        .map_err(|error| error.to_string())?
                        .is_none_or(|current| current.address != parent.address)
                    {

                        record_issue(observation, child.address, "hierarchy", "detached child omitted");
                        continue;

                    }
                    if !seen.insert(child.address) {

                        record_issue(observation, child.address, "hierarchy", "cycle or duplicate child omitted");
                        continue;

                    }
                    let class = match child.class() {

                        Ok(class) => class,
                        Err(error) => {

                            record_issue(observation, child.address, "class", error);
                            continue;

                        }

                    };
                    let candidate = if matches!(class.as_str(), "Model" | "MeshPart") {
                        match child.name() {

                            Ok(name) => classify_world_entity(&name)
                                .filter(|kind| is_world_entity_class(*kind, &class)),
                            Err(error) => {

                                record_issue(observation, child.address, "name", error);
                                None

                            }

                        }
                    } else {
                        None
                    };
                    let next_owner = owner.or_else(|| candidate.map(|_| child.address));

                    if candidate.is_some() && owner.is_none() {
                        found.push((child, class.clone()));
                    }
                    if matches!(class.as_str(), "Model" | "Folder") {

                        if depth >= __max_world_depth || containers >= __max_world_nodes {
                            return Err("world entity hierarchy exceeds its bounded container traversal".into());
                        }
                        containers += 1;
                        queue.push_back((child, depth + 1, next_owner));

                    }

                }

            }
            Ok(found)

        }
    }
    use world_discovery::world_nodes;

    mod world_mesh {
        use std::collections::{BTreeMap, VecDeque};

        use super::*;

        const __max_retired_meshes: usize = 128;
        const __max_retired_bytes: usize = 64 * 1024 * 1024;

        type MeshCache = HashMap<u64, Arc<WorldMeshGeometry>>;

        struct Retired {
            meshes: VecDeque<(u64, Arc<WorldMeshGeometry>, usize)>,
            bytes: usize,
            capacity: usize,
            budget: usize,
        }

        impl Retired {
            fn new(capacity: usize, budget: usize) -> Self {

                Self { meshes: VecDeque::new(), bytes: 0, capacity, budget }

            }

            fn update(&mut self, requested: &[Request], ready: &mut MeshCache) {

                // restore this scope before retiring the old one into the same budget.
                self.meshes.retain(|(id, mesh, bytes)| {

                    if !wanted(requested, *id) {
                        return true;
                    }
                    ready.insert(*id, Arc::clone(mesh));
                    self.bytes -= *bytes;
                    false

                });
                ready.retain(|id, mesh| {

                    if wanted(requested, *id) {
                        return true;
                    }
                    self.insert(*id, Arc::clone(mesh));
                    false

                });

            }

            fn insert(&mut self, id: u64, mesh: Arc<WorldMeshGeometry>) {

                let bytes = mesh_bytes(&mesh);
                if self.capacity == 0 || bytes > self.budget {
                    return;
                }
                while self.meshes.len() >= self.capacity || self.bytes > self.budget - bytes {

                    let (_, _, expired) = self.meshes.pop_front().expect("retired mesh budget must match entries");
                    self.bytes -= expired;

                }
                self.meshes.push_back((id, mesh, bytes));
                self.bytes += bytes;

            }
        }

        fn mesh_bytes(mesh: &WorldMeshGeometry) -> usize {

            use std::mem::size_of_val;

            [
                size_of_val(mesh),
                size_of_val(mesh.vertices.as_ref()),
                size_of_val(mesh.triangles.as_ref()),
                size_of_val(mesh.edges.as_ref()),
                size_of_val(mesh.render_vertices.as_ref()),
                size_of_val(mesh.render_indices.as_ref()),
                12 * std::mem::size_of::<usize>(),
            ]
            .into_iter()
            .fold(0, usize::saturating_add)

        }

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        struct Request {
            id: u64,
            anchor: usize,
        }

        struct Retry {
            at: Instant,
            error: Arc<str>,
        }

        #[derive(Debug, Default)]
        struct Mailbox {
            request: LatestSlot<Option<Vec<Request>>>,
            result: LatestSlot<MeshCache>,
            failures: LatestSlot<Vec<(Request, Arc<str>)>>,
        }

        pub(super) struct Meshes {
            mailbox: Arc<Mailbox>,
            running: Arc<AtomicBool>,
            thread: Option<JoinHandle<()>>,
            ready: MeshCache,
            failures: Vec<(Request, Arc<str>)>,
        }

        impl Meshes {
            pub(super) fn spawn(process: TargetProcess) -> Result<Self, String> {

                let mut resident = ResidentMeshState::default();
                Self::spawn_with_loader(move |id, anchor| {
                    load_mesh(Some(&process), id, anchor, &mut resident)
                })

            }

            fn spawn_with_loader(
                loader: impl FnMut(u64, usize) -> Result<MeshAsset, String> + Send + 'static,
            ) -> Result<Self, String> {

                let mailbox = Arc::new(Mailbox::default());
                let running = Arc::new(AtomicBool::new(true));
                let worker_mailbox = Arc::clone(&mailbox);
                let worker_running = Arc::clone(&running);
                let thread = thread::Builder::new()
                    .name("a7omic-violence-meshes".into())
                    .spawn(move || run(loader, worker_mailbox, worker_running))
                    .map_err(|error| format!("world mesh worker could not start: {error}"))?;
                Ok(Self {
                    mailbox,
                    running,
                    thread: Some(thread),
                    ready: HashMap::new(),
                    failures: Vec::new(),
                })

            }

            pub(super) fn refresh(&mut self, observations: &mut [WorldEntityObservation]) -> Result<(), String> {

                if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
                    return Err("world mesh worker stopped before profile cleanup".into());
                }
                let mut requested = observations
                    .iter()
                    .flat_map(|entity| {
                        entity.geometry.iter().filter_map(move |part| {
                            part.mesh_id.map(|id| Request {
                                id,
                                anchor: entity.address,
                            })
                        })
                    })
                    .collect::<Vec<_>>();
                requested.sort_unstable();
                requested.dedup();
                if requested.len() > __max_world_nodes {
                    return Err("world mesh request limit exceeded".into());
                }
                if let Some(ready) = self.mailbox.result.take() {
                    self.ready = ready;
                }
                if let Some(failures) = self.mailbox.failures.take() {
                    self.failures = failures;
                }
                self.ready.retain(|id, _| wanted(&requested, *id));
                self.failures.retain(|(failed, _)| {
                    !self.ready.contains_key(&failed.id) && requested.binary_search(failed).is_ok()
                });
                for part in observations.iter_mut().flat_map(|entity| &mut entity.geometry) {
                    if let Some(id) = part.mesh_id {
                        part.mesh = self.ready.get(&id).map(Arc::clone);
                    }
                }
                self.mailbox.request.publish(Some(requested));
                Ok(())

            }

            pub(super) fn record_issues(&self, observation: &mut WorldObservation) {

                for (request, error, instances) in summarized_failures(&self.failures) {

                    let instances = (instances > 1).then(|| format!(" ({instances} instances)"));

                    record_issue(
                        observation,
                        request.anchor,
                        "mesh asset",
                        format_args!(
                    "{}: {}{}",
                    request.id,
                    failure_summary(&error),
                    instances.as_deref().unwrap_or("")
                ),
                    );

                }

            }
        }

        fn summarized_failures(failures: &[(Request, Arc<str>)]) -> Vec<(Request, Arc<str>, usize)> {

            let mut summary = BTreeMap::<u64, (Request, Arc<str>, usize)>::new();

            for (request, error) in failures {
                summary.entry(request.id).and_modify(|(_, _, instances)| *instances += 1).or_insert((
                    *request,
                    Arc::clone(error),
                    1,
                ));
            }
            summary.into_values().collect()

        }

        fn failure_summary(error: &str) -> &str {

            if error.contains("401 Unauthorized") {
                "asset delivery unauthorized"
            } else if error.contains("local cache unavailable") || error.contains("not in a current typed mesh cache") {
                "mesh cache unavailable"
            } else {
                error
            }

        }

        impl Drop for Meshes {
            fn drop(&mut self) {

                self.running.store(false, Ordering::Release);
                self.mailbox.request.publish(None);
                // decoding owns its reader until the current asset returns.
                drop(self.thread.take());

            }
        }

        fn run(
            mut loader: impl FnMut(u64, usize) -> Result<MeshAsset, String>,
            mailbox: Arc<Mailbox>,
            running: Arc<AtomicBool>,
        ) {

            let mut ready = MeshCache::new();
            let mut retired = Retired::new(__max_retired_meshes, __max_retired_bytes);
            let mut retry = HashMap::<Request, Retry>::new();
            while running.load(Ordering::Acquire) {

                let Some(mut requested) = mailbox.request.wait_blocking() else {
                    break;
                };
                loop {

                    if !running.load(Ordering::Acquire) {
                        return;
                    }
                    if let Some(next) = mailbox.request.take() {

                        let Some(next) = next else {
                            return;
                        };
                        requested = next;

                    }
                    retired.update(&requested, &mut ready);
                    retry.retain(|request, _| requested.binary_search(request).is_ok());
                    let now = Instant::now();
                    let Some(request) = requested.iter().copied().find(|request| {
                        !ready.contains_key(&request.id) && retry.get(request).is_none_or(|retry| now >= retry.at)
                    }) else {

                        publish(&mailbox, &ready, &retry, &requested);
                        break;

                    };
                    let result = loader(request.id, request.anchor).and_then(build_mesh_geometry);
                    if !running.load(Ordering::Acquire) {
                        return;
                    }
                    match result {

                        Ok(mesh) => {

                            ready.insert(request.id, Arc::new(mesh));
                            retry.retain(|candidate, _| candidate.id != request.id);

                        }
                        Err(error) => {
                            retry.insert(
                                request,
                                Retry { at: Instant::now() + __mesh_retry_delay, error: error.into() },
                            );
                        }

                    }
                    if let Some(next) = mailbox.request.take() {

                        let Some(next) = next else {
                            return;
                        };
                        requested = next;

                    }
                    retired.update(&requested, &mut ready);
                    retry.retain(|request, _| requested.binary_search(request).is_ok());
                    publish(&mailbox, &ready, &retry, &requested);

                }

            }

        }

        fn publish(mailbox: &Mailbox, ready: &MeshCache, retry: &HashMap<Request, Retry>, requested: &[Request]) {

            let failures = requested
                .iter()
                .filter_map(|request| {

                    let failure = retry.get(request)?;
                    (!ready.contains_key(&request.id)).then(|| (*request, Arc::clone(&failure.error)))

                })
                .take(__max_world_issues)
                .collect();
            mailbox.failures.publish(failures);
            mailbox.result.publish(ready.clone());

        }

        fn wanted(requested: &[Request], id: u64) -> bool {

            requested.binary_search_by_key(&id, |request| request.id).is_ok()

        }

        #[cfg(test)]
        #[path = "../../../../../../tests/unit/games/violence_district/world/world.services/world_observer/world_mesh/inline_tests.rs"]
        mod tests;

        #[cfg(test)]
        #[path = "../../../../../../tests/unit/games/violence_district/world/world.services/world_observer/world_mesh/test_support.rs"]
        mod test_support;
    }
    use world_mesh::*;

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/world/world.services/world_observer/inline_tests.rs"]
    mod tests;

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/world/world.services/world_observer/inline___model_export.rs"]
    mod model_export;
}

mod world_overlay {
    use std::collections::BTreeMap;
    use std::fmt::Write;
    use std::sync::{Arc, OnceLock};

    use super::visibility::{distance_opacity, fade_commands};
    use crate::games::esp::point_on_screen;
    use crate::process::WindowBounds;
    use crate::services::world::{PalletState, WorldEntityKind, WorldEntitySnapshot, WorldPartGeometry, WorldSnapshot};
    use crate::settings::ViolenceDistrictVisualSettings;
    use crate::shared::frame::{DrawCommand, WorldMeshBatch, WorldMeshInstance, WorldScene};
    use crate::shared::render::{icons, parse_color, push_text_with_outline, with_alpha};
    use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

    mod labels {
        use super::*;

        mod activity {
            use crate::services::world::{GeneratorTrend, WorldEntitySnapshot};

            pub(super) fn generator_activity(entity: &WorldEntitySnapshot) -> Option<String> {

                let activity = entity.generator_activity;
                if activity.repairing.is_none()
                    && activity.kicks.is_none()
                    && activity.trend.is_none()
                    && activity.paused != Some(true)
                {
                    return None;
                }
                let count = |value: Option<u32>| value.map_or_else(|| "?".to_owned(), |value| value.to_string());
                let trend = match activity.trend {

                    Some(GeneratorTrend::Rising) => " · rising",
                    Some(GeneratorTrend::Falling) => " · falling",
                    Some(GeneratorTrend::Steady) => " · steady",
                    None => "",

                };
                let paused = if activity.paused == Some(true) {
                    " · paused"
                } else {
                    ""
                };
                Some(format!("{} repairing · {} kicks{trend}{paused}", count(activity.repairing), count(activity.kicks)))

            }
        }
        use activity::generator_activity;

        pub(in crate::games::violence_district) fn generator_activity_text(
            entity: &WorldEntitySnapshot,
        ) -> Option<String> {

            generator_activity(entity)

        }

        pub(in crate::games::violence_district) fn generator_name(entity: &WorldEntitySnapshot) -> String {

            entity
                .generator_activity
                .number
                .map_or_else(|| "Generator".into(), |number| format!("Generator {number}"))

        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub(super) struct LabelBounds {
            pub min: Vec2,
            pub max: Vec2,
        }

        impl LabelBounds {
            pub(super) fn from_center(center: Vec2, width: f32, height: f32) -> Option<Self> {

                if !center.x.is_finite()
                    || !center.y.is_finite()
                    || !width.is_finite()
                    || !height.is_finite()
                    || width <= 0.0
                    || height <= 0.0
                {
                    return None;
                }
                let half_width = width * 0.5;
                let half_height = height * 0.5;
                Some(Self {
                    min: Vec2 { x: center.x - half_width, y: center.y - half_height },
                    max: Vec2 { x: center.x + half_width, y: center.y + half_height },
                })

            }

            pub(super) fn overlaps(self, other: Self, padding: f32) -> bool {

                self.min.x - padding < other.max.x
                    && self.max.x + padding > other.min.x
                    && self.min.y - padding < other.max.y
                    && self.max.y + padding > other.min.y

            }
        }

        pub(super) fn text_width(text: &str, size: f32) -> f32 {

            text.chars()
                .map(|character| match character {

                    'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
                    'm' | 'w' | 'M' | 'W' | '@' => 0.86,
                    ' ' => 0.32,
                    character if character.is_ascii_uppercase() => 0.66,
                    _ => 0.56,

                })
                .sum::<f32>()
                * size

        }

        pub(super) fn text_label_bounds(position: Vec2, text: &str, size: f32, centered: bool) -> Option<LabelBounds> {

            let width = text_width(text, size) + 4.0;
            let height = size + 4.0;
            let center = Vec2 {
                x: position.x + if centered { 0.0 } else { width * 0.5 },
                y: position.y - height * 0.5,
            };
            LabelBounds::from_center(center, width, height)

        }

        pub(super) fn generator_label_bounds(
            minimum: Vec2,
            maximum: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
        ) -> Option<LabelBounds> {

            let anchor = Vec2 { x: (minimum.x + maximum.x) * 0.5, y: minimum.y };
            let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
            let progress_size = label_size * 1.3;
            let chevron_y = anchor.y - 12.0;
            let label_y = chevron_y - label_size * 1.2 - 5.0;
            let mut bounds =
                text_label_bounds(Vec2 { x: anchor.x, y: label_y }, &generator_name(entity), label_size, true)?;
            bounds.min.y = bounds.min.y.min(chevron_y - 2.0);
            bounds.max.y = bounds.max.y.max(chevron_y + 6.0);

            if settings.generator_progress
                && let Some(activity) = generator_activity(entity)
                && let Some(activity_bounds) =
                    text_label_bounds(Vec2 { x: anchor.x, y: label_y - label_size - 3.0 }, &activity, label_size, true)
            {

                bounds.min.x = bounds.min.x.min(activity_bounds.min.x);
                bounds.max.x = bounds.max.x.max(activity_bounds.max.x);
                bounds.min.y = bounds.min.y.min(activity_bounds.min.y);

            }

            let progress = settings
                .generator_progress
                .then(|| {
                    entity
                        .generator_progress
                        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
                });
            if let Some(Some(progress)) = progress {

                let projected_height = (maximum.y - minimum.y).abs();
                let projected_width = (maximum.x - minimum.x).abs();
                let rail_height = (projected_height * 0.62).clamp(8.0, 96.0);
                let rail_width = (rail_height * 0.075).clamp(2.0, 6.0);
                let rail_left = maximum.x + (projected_width * 0.08).clamp(8.0, 18.0);
                let rail_top = (minimum.y + maximum.y - rail_height) * 0.5;
                let rail_bottom = rail_top + rail_height;
                let progress_label = format!("{:.0}%", progress * 100.0);
                let progress_position = Vec2 {
                    x: rail_left + rail_width * 0.5,
                    y: rail_top - progress_size * 0.7,
                };
                let progress_bounds = text_label_bounds(progress_position, &progress_label, progress_size, true)?;

                bounds.min.x = bounds.min.x.min(rail_left - 2.0).min(progress_bounds.min.x);
                bounds.max.x = bounds.max.x.max(rail_left + rail_width + 2.0).max(progress_bounds.max.x);
                bounds.min.y = bounds.min.y.min(rail_top - 2.0).min(progress_bounds.min.y);
                bounds.max.y = bounds.max.y.max(rail_bottom + 2.0).max(progress_bounds.max.y);

            }
            Some(bounds)

        }

        pub(super) fn pallet_label_bounds(
            anchor: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
        ) -> Option<LabelBounds> {

            settings.world_distance.then(|| {

                let text = format!("{:.0}m", entity.distance * 0.28);
                text_label_bounds(Vec2 { x: anchor.x, y: anchor.y - 8.0 }, &text, settings.text_size, true)

            })?

        }

        pub(super) fn hook_marker_bounds(
            anchor: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
        ) -> Option<LabelBounds> {

            let center = Vec2 { x: anchor.x, y: anchor.y - 46.0 };
            let distance_size = settings.text_size.clamp(12.0, 14.0);
            let distance = format!("{:.0}m", entity.distance * 0.28);
            let distance_bounds = settings
                .world_distance
                .then(|| {
                    text_label_bounds(
                        Vec2 {
                            x: center.x,
                            y: center.y + 32.0,
                        },
                        &distance,
                        distance_size,
                        true,
                    )
                })
                .flatten();
            let mut bounds = LabelBounds::from_center(center, 26.0, 26.0)?;
            bounds.min.y = bounds.min.y.min(center.y + 8.5);
            bounds.max.y = bounds.max.y.max(center.y + 18.0);
            if let Some(distance_bounds) = distance_bounds {

                bounds.min.x = bounds.min.x.min(distance_bounds.min.x);
                bounds.max.x = bounds.max.x.max(distance_bounds.max.x);
                bounds.min.y = bounds.min.y.min(distance_bounds.min.y);
                bounds.max.y = bounds.max.y.max(distance_bounds.max.y);

            }
            Some(bounds)

        }

        pub(super) fn window_label_bounds(
            entity: &WorldEntitySnapshot,
            matrix: Mat4,
            bounds: WindowBounds,
        ) -> Option<LabelBounds> {

            let part = entity.geometry.first()?;
            let points = window_points(part, matrix, bounds)?;
            let minimum = Vec2 {
                x: points.iter().map(|point| point.x).fold(f32::INFINITY, f32::min),
                y: points.iter().map(|point| point.y).fold(f32::INFINITY, f32::min),
            };
            let maximum = Vec2 {
                x: points.iter().map(|point| point.x).fold(f32::NEG_INFINITY, f32::max),
                y: points.iter().map(|point| point.y).fold(f32::NEG_INFINITY, f32::max),
            };
            let width = maximum.x - minimum.x;
            let height = maximum.y - minimum.y;
            if !width.is_finite() || !height.is_finite() || width < 10.0 || height < 18.0 {
                return None;
            }
            let center_x = (minimum.x + maximum.x) * 0.5;
            let half_head = (width * 0.15).min(height * 0.095);
            let core = width.min(height).mul_add(0.012, 0.0).clamp(1.35, 3.2);
            let stroke = core * 2.4 + 2.0;
            let arrow_min = Vec2 {
                x: center_x - half_head - stroke,
                y: minimum.y + height * 0.55 - stroke,
            };
            let arrow_max = Vec2 {
                x: center_x + half_head + stroke,
                y: minimum.y + height * 0.92 + stroke,
            };
            Some(LabelBounds { min: arrow_min, max: arrow_max })

        }

        fn window_points(part: &WorldPartGeometry, matrix: Mat4, bounds: WindowBounds) -> Option<[Vec2; 4]> {

            let sizes = [part.size.x, part.size.y, part.size.z];
            let axes = [
                Vec3 {
                    x: part.rotation.data[0],
                    y: part.rotation.data[3],
                    z: part.rotation.data[6],
                },
                Vec3 {
                    x: part.rotation.data[1],
                    y: part.rotation.data[4],
                    z: part.rotation.data[7],
                },
                Vec3 {
                    x: part.rotation.data[2],
                    y: part.rotation.data[5],
                    z: part.rotation.data[8],
                },
            ];
            let normal = sizes.iter().enumerate().min_by(|(_, left), (_, right)| left.total_cmp(right))?.0;
            let mut plane = (0..3).filter(|axis| *axis != normal);
            let first = plane.next()?;
            let second = plane.next()?;
            let world_points =
                [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(first_sign, second_sign)| {
                    Vec3 {
                        x: part.position.x
                            + axes[first].x * sizes[first] * first_sign
                            + axes[second].x * sizes[second] * second_sign,
                        y: part.position.y
                            + axes[first].y * sizes[first] * first_sign
                            + axes[second].y * sizes[second] * second_sign,
                        z: part.position.z
                            + axes[first].z * sizes[first] * first_sign
                            + axes[second].z * sizes[second] * second_sign,
                    }
                });
            let projected =
                world_points.map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32));
            Some([projected[0]?, projected[1]?, projected[2]?, projected[3]?])

        }

        pub(super) fn generator_color(mut color: [u8; 4]) -> [u8; 4] {

            for channel in &mut color[..3] {
                *channel = (f32::from(*channel) * 0.32 + 68.0).round() as u8;
            }
            color

        }

        pub(super) fn draw_generator_label(
            commands: &mut Vec<DrawCommand>,
            minimum: Vec2,
            maximum: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
            color: [u8; 4],
        ) {

            let progress = settings
                .generator_progress
                .then(|| {
                    entity
                        .generator_progress
                        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
                });
            let progress = progress.flatten();
            let anchor = Vec2 { x: (minimum.x + maximum.x) * 0.5, y: minimum.y };
            let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
            let progress_size = label_size * 1.3;
            let chevron_y = anchor.y - 12.0;
            let label_y = chevron_y - label_size * 1.2 - 5.0;

            push_text_with_outline(
                commands,
                Vec2 { x: anchor.x, y: label_y },
                generator_name(entity),
                color,
                true,
                label_size,
                settings.text_outline,
            );
            if settings.generator_progress
                && let Some(activity) = generator_activity(entity)
            {
                push_text_with_outline(
                    commands,
                    Vec2 { x: anchor.x, y: label_y - label_size - 3.0 },
                    activity,
                    color,
                    true,
                    label_size,
                    settings.text_outline,
                );
            }
            if let Some(progress) = progress {

                let projected_height = (maximum.y - minimum.y).abs();
                let projected_width = (maximum.x - minimum.x).abs();
                let rail_height = (projected_height * 0.62).clamp(8.0, 96.0);
                let rail_width = (rail_height * 0.075).clamp(2.0, 6.0);
                let rail_left = maximum.x + (projected_width * 0.08).clamp(8.0, 18.0);
                let rail_top = (minimum.y + maximum.y - rail_height) * 0.5;
                let rail_bottom = rail_top + rail_height;
                let fill_top = rail_bottom - rail_height * progress;

                push_text_with_outline(
                    commands,
                    Vec2 {
                        x: rail_left + rail_width * 0.5,
                        y: rail_top - progress_size * 0.7,
                    },
                    format!("{:.0}%", progress * 100.0),
                    color,
                    true,
                    progress_size,
                    settings.text_outline,
                );
                commands.push(DrawCommand::FilledRoundedRect {
                    min: Vec2 { x: rail_left, y: rail_top },
                    max: Vec2 { x: rail_left + rail_width, y: rail_bottom },
                    radius: rail_width * 0.35,
                    color: [7, 11, 16, (f32::from(color[3]) * 0.58).round() as u8],
                });
                if fill_top < rail_bottom {
                    commands.push(DrawCommand::FilledRoundedRect {
                        min: Vec2 { x: rail_left, y: fill_top },
                        max: Vec2 { x: rail_left + rail_width, y: rail_bottom },
                        radius: rail_width * 0.35,
                        color,
                    });
                }
                commands.push(DrawCommand::Rect {
                    min: Vec2 { x: rail_left, y: rail_top },
                    max: Vec2 { x: rail_left + rail_width, y: rail_bottom },
                    color,
                    thickness: 1.0,
                });

            }
            let color = generator_color(color);

            commands.extend([
                DrawCommand::Line {
                    start: Vec2 { x: anchor.x - 5.0, y: chevron_y },
                    end: Vec2 { x: anchor.x, y: chevron_y + 4.0 },
                    color,
                    thickness: 1.5,
                },
                DrawCommand::Line {
                    start: Vec2 { x: anchor.x, y: chevron_y + 4.0 },
                    end: Vec2 { x: anchor.x + 5.0, y: chevron_y },
                    color,
                    thickness: 1.5,
                },
            ]);

        }

        pub(super) fn draw_pallet_label(
            commands: &mut Vec<DrawCommand>,
            anchor: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
            color: [u8; 4],
        ) {

            if !settings.world_distance {
                return;
            }
            push_text_with_outline(
                commands,
                Vec2 { x: anchor.x, y: anchor.y - 8.0 },
                format!("{:.0}m", entity.distance * 0.28),
                color,
                true,
                settings.text_size,
                settings.text_outline,
            );

        }

        pub(super) fn draw_hook_marker(
            commands: &mut Vec<DrawCommand>,
            anchor: Vec2,
            entity: &WorldEntitySnapshot,
            settings: &ViolenceDistrictVisualSettings,
            color: [u8; 4],
        ) {

            let center = Vec2 { x: anchor.x, y: anchor.y - 46.0 };
            let icon = icons::hook(center, 11.5);

            commands.push(DrawCommand::Circle { center, radius: 11.0, color, thickness: 1.7 });
            commands.push(DrawCommand::FilledMesh {
                points: icon.points,
                indices: icon.indices,
                color: [245, 245, 248, color[3]],
            });
            commands.push(DrawCommand::Polygon {
                points: vec![
            Vec2 {
                x: center.x - 6.5,
                y: center.y + 8.5,
            },
            Vec2 {
                x: center.x + 6.5,
                y: center.y + 8.5,
            },
            Vec2 {
                x: center.x,
                y: center.y + 18.0,
            },
        ],
                color,
                filled: true,
                thickness: 1.0,
            });
            if settings.world_distance {
                push_text_with_outline(
                    commands,
                    Vec2 { x: center.x, y: center.y + 32.0 },
                    format!("{:.0}m", entity.distance * 0.28),
                    [218, 218, 224, color[3]],
                    true,
                    settings.text_size.clamp(12.0, 14.0),
                    settings.text_outline,
                );
            }

        }
    }
    mod projection {
        use super::*;

        pub(super) fn visibility_signature(
            world: &WorldSnapshot,
            matrix: Mat4,
            settings: &ViolenceDistrictVisualSettings,
        ) -> u64 {

            let mut signature = 0xcbf2_9ce4_8422_2325_u64;

            for entity in world.entities.iter() {

                if !entity_is_valid(entity) || style(entity, settings).is_none() {
                    continue;
                }
                if distance_opacity(entity.distance, settings.distance_culling, settings.fade_by_distance) <= 0.0 {
                    continue;
                }
                let parts = if entity.kind == WorldEntityKind::Window {
                    entity.geometry.get(..1).unwrap_or_default()
                } else if entity_exact_ready(entity) {
                    entity.geometry.as_ref()
                } else {
                    continue;
                };

                for part in parts {

                    if !part_intersects_view(part, matrix) {
                        continue;
                    }
                    signature ^= entity.key.address as u64;
                    signature = signature.wrapping_mul(0x0000_0100_0000_01b3);
                    signature ^= part.address as u64;
                    signature = signature.wrapping_mul(0x0000_0100_0000_01b3);

                }

            }
            signature

        }

        pub(super) fn part_intersects_view(part: &WorldPartGeometry, matrix: Mat4) -> bool {

            let mut clip = [[0.0; 4]; 8];
            let Some(corners) = part_world_corners(part) else {
                return false;
            };

            for (index, world) in corners.into_iter().enumerate() {
                for row in 0..4 {
                    clip[index][row] = matrix.data[row * 4] * world.x
                        + matrix.data[row * 4 + 1] * world.y
                        + matrix.data[row * 4 + 2] * world.z
                        + matrix.data[row * 4 + 3];
                }
            }
            if clip.iter().flatten().any(|value| !value.is_finite()) || !clip.iter().any(|point| point[3] > 0.1) {
                return false;
            }
            // behind-camera corners still constrain edges that cross the view.
            let outside = |axis: usize, side: f32| {
                clip.iter().all(|point| point[axis] * side > point[3] * (1.0 + __world_view_margin))
            };

            !outside(0, -1.0) && !outside(0, 1.0) && !outside(1, -1.0) && !outside(1, 1.0)

        }

        pub(super) fn entity_exact_ready(entity: &WorldEntitySnapshot) -> bool {

            !entity.geometry.is_empty() && entity.geometry.iter().any(|part| part.mesh.is_some())

        }

        pub(super) fn geometry_bounds(
            parts: &[WorldPartGeometry],
            matrix: Mat4,
            bounds: WindowBounds,
        ) -> Option<(Vec2, Vec2)> {

            projected_bounds(parts.iter().filter(|part| part.mesh.is_some()), matrix, bounds)

        }

        pub(super) fn physical_bounds(
            parts: &[WorldPartGeometry],
            matrix: Mat4,
            bounds: WindowBounds,
        ) -> Option<(Vec2, Vec2)> {

            projected_bounds(parts.iter(), matrix, bounds)

        }

        fn projected_bounds<'a>(
            parts: impl Iterator<Item = &'a WorldPartGeometry>,
            matrix: Mat4,
            bounds: WindowBounds,
        ) -> Option<(Vec2, Vec2)> {

            let mut minimum = Vec2 { x: f32::INFINITY, y: f32::INFINITY };
            let mut maximum = Vec2 { x: f32::NEG_INFINITY, y: f32::NEG_INFINITY };
            let mut projected = false;

            for part in parts {

                let Some(corners) = part_world_corners(part) else {
                    continue;
                };

                for world in corners {

                    let Some(point) = world_to_screen(world, matrix, bounds.width as f32, bounds.height as f32) else {
                        continue;
                    };

                    projected = true;
                    minimum.x = minimum.x.min(point.x);
                    minimum.y = minimum.y.min(point.y);
                    maximum.x = maximum.x.max(point.x);
                    maximum.y = maximum.y.max(point.y);

                }

            }
            projected.then_some((minimum, maximum))

        }

        fn part_world_corners(part: &WorldPartGeometry) -> Option<[Vec3; 8]> {

            if let Some(mesh) = part.mesh.as_ref() {

                let model = mesh_model(part, mesh.center, mesh.extent)?;
                let mut corners = [Vec3::default(); 8];
                let mut index = 0;

                for x in [-0.5, 0.5] {
                    for y in [-0.5, 0.5] {
                        for z in [-0.5, 0.5] {

                            let local = Vec3 {
                                x: mesh.center.x + mesh.extent.x * x,
                                y: mesh.center.y + mesh.extent.y * y,
                                z: mesh.center.z + mesh.extent.z * z,
                            };

                            corners[index] = Vec3 {
                                x: model.data[0] * local.x
                                    + model.data[1] * local.y
                                    + model.data[2] * local.z
                                    + model.data[3],
                                y: model.data[4] * local.x
                                    + model.data[5] * local.y
                                    + model.data[6] * local.z
                                    + model.data[7],
                                z: model.data[8] * local.x
                                    + model.data[9] * local.y
                                    + model.data[10] * local.z
                                    + model.data[11],
                            };
                            index += 1;

                        }
                    }
                }
                return Some(corners);

            }
            let mut corners = [Vec3::default(); 8];
            let mut index = 0;

            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {

                        let local = [part.size.x * x, part.size.y * y, part.size.z * z];

                        corners[index] = Vec3 {
                            x: part.position.x
                                + part.rotation.data[0] * local[0]
                                + part.rotation.data[1] * local[1]
                                + part.rotation.data[2] * local[2],
                            y: part.position.y
                                + part.rotation.data[3] * local[0]
                                + part.rotation.data[4] * local[1]
                                + part.rotation.data[5] * local[2],
                            z: part.position.z
                                + part.rotation.data[6] * local[0]
                                + part.rotation.data[7] * local[1]
                                + part.rotation.data[8] * local[2],
                        };
                        index += 1;

                    }
                }
            }
            Some(corners)

        }

        pub(crate) fn mesh_model(part: &WorldPartGeometry, center: Vec3, extent: Vec3) -> Option<Mat4> {

            if [extent.x, extent.y, extent.z].into_iter().any(|value| !value.is_finite() || value.abs() < 0.0001) {
                return None;
            }
            let (scale, center) = match part.authored_scale {

                Some(scale)
                    if [scale.x, scale.y, scale.z]
                        .into_iter()
                        .all(|value| value.is_finite() && value.abs() >= 0.0001) =>
                {
                    (scale, Vec3::default())
                }
                Some(_) => return None,
                None => (
                    Vec3 {
                        x: part.size.x.abs() / extent.x,
                        y: part.size.y.abs() / extent.y,
                        z: part.size.z.abs() / extent.z,
                    },
                    center,
                ),

            };
            let rotation = &part.rotation.data;
            let row_0 = [rotation[0] * scale.x, rotation[1] * scale.y, rotation[2] * scale.z];
            let row_1 = [rotation[3] * scale.x, rotation[4] * scale.y, rotation[5] * scale.z];
            let row_2 = [rotation[6] * scale.x, rotation[7] * scale.y, rotation[8] * scale.z];

            Some(Mat4 {
                data: [
                    row_0[0],
                    row_0[1],
                    row_0[2],
                    part.position.x - row_0[0] * center.x - row_0[1] * center.y - row_0[2] * center.z,
                    row_1[0],
                    row_1[1],
                    row_1[2],
                    part.position.y - row_1[0] * center.x - row_1[1] * center.y - row_1[2] * center.z,
                    row_2[0],
                    row_2[1],
                    row_2[2],
                    part.position.z - row_2[0] * center.x - row_2[1] * center.y - row_2[2] * center.z,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            })

        }
    }
    mod window {
        use super::*;

        pub(super) fn draw_window(
            commands: &mut Vec<DrawCommand>,
            entity: &WorldEntitySnapshot,
            matrix: Mat4,
            bounds: WindowBounds,
            color: [u8; 4],
        ) {

            let Some(points) = entity.geometry.first().and_then(|part| window_points(part, matrix, bounds)) else {
                return;
            };
            draw_window_arrow(commands, points, color);

        }

        pub(super) fn window_points(part: &WorldPartGeometry, matrix: Mat4, bounds: WindowBounds) -> Option<[Vec2; 4]> {

            let sizes = [part.size.x, part.size.y, part.size.z];
            let axes = [
                Vec3 {
                    x: part.rotation.data[0],
                    y: part.rotation.data[3],
                    z: part.rotation.data[6],
                },
                Vec3 {
                    x: part.rotation.data[1],
                    y: part.rotation.data[4],
                    z: part.rotation.data[7],
                },
                Vec3 {
                    x: part.rotation.data[2],
                    y: part.rotation.data[5],
                    z: part.rotation.data[8],
                },
            ];
            let normal = sizes.iter().enumerate().min_by(|(_, left), (_, right)| left.total_cmp(right))?.0;
            let mut plane = (0..3).filter(|axis| *axis != normal);
            let first = plane.next()?;
            let second = plane.next()?;
            let world_points =
                [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(first_sign, second_sign)| {
                    Vec3 {
                        x: part.position.x
                            + axes[first].x * sizes[first] * first_sign
                            + axes[second].x * sizes[second] * second_sign,
                        y: part.position.y
                            + axes[first].y * sizes[first] * first_sign
                            + axes[second].y * sizes[second] * second_sign,
                        z: part.position.z
                            + axes[first].z * sizes[first] * first_sign
                            + axes[second].z * sizes[second] * second_sign,
                    }
                });
            let projected =
                world_points.map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32));

            Some([projected[0]?, projected[1]?, projected[2]?, projected[3]?])

        }

        pub(super) fn window_model(part: &WorldPartGeometry, scale: f32) -> Option<Mat4> {

            let sizes = [part.size.x, part.size.y, part.size.z];

            if sizes.into_iter().any(|size| !size.is_finite() || size <= 0.0) {
                return None;
            }
            let axes = [
                Vec3 {
                    x: part.rotation.data[0],
                    y: part.rotation.data[3],
                    z: part.rotation.data[6],
                },
                Vec3 {
                    x: part.rotation.data[1],
                    y: part.rotation.data[4],
                    z: part.rotation.data[7],
                },
                Vec3 {
                    x: part.rotation.data[2],
                    y: part.rotation.data[5],
                    z: part.rotation.data[8],
                },
            ];
            let normal = sizes.iter().enumerate().min_by(|(_, left), (_, right)| left.total_cmp(right))?.0;
            let mut plane = (0..3).filter(|axis| *axis != normal);
            let first = plane.next()?;
            let second = plane.next()?;
            let vertical = if axes[first].y.abs() >= axes[second].y.abs() {
                first
            } else {
                second
            };
            let horizontal = if vertical == first { second } else { first };
            let width = sizes[horizontal] * scale;
            let height = sizes[vertical] * scale;
            let depth = sizes[normal].max(width.min(height) * 0.035);
            let horizontal = axes[horizontal];
            let vertical = axes[vertical];
            let normal = axes[normal];

            Some(Mat4 {
                data: [
                    horizontal.x * width,
                    vertical.x * height,
                    normal.x * depth,
                    part.position.x,
                    horizontal.y * width,
                    vertical.y * height,
                    normal.y * depth,
                    part.position.y,
                    horizontal.z * width,
                    vertical.z * height,
                    normal.z * depth,
                    part.position.z,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            })

        }

        fn draw_window_arrow(commands: &mut Vec<DrawCommand>, points: [Vec2; 4], color: [u8; 4]) {

            let minimum = Vec2 {
                x: points.iter().map(|point| point.x).fold(f32::INFINITY, f32::min),
                y: points.iter().map(|point| point.y).fold(f32::INFINITY, f32::min),
            };
            let maximum = Vec2 {
                x: points.iter().map(|point| point.x).fold(f32::NEG_INFINITY, f32::max),
                y: points.iter().map(|point| point.y).fold(f32::NEG_INFINITY, f32::max),
            };
            let width = maximum.x - minimum.x;
            let height = maximum.y - minimum.y;

            if !width.is_finite() || !height.is_finite() || width < 10.0 || height < 18.0 {
                return;
            }
            let center_x = (minimum.x + maximum.x) * 0.5;
            let tip = Vec2 { x: center_x, y: minimum.y + height * 0.55 };
            let shoulder_y = minimum.y + height * 0.68;
            let bottom_y = minimum.y + height * 0.92;
            let half_head = (width * 0.15).min(height * 0.095);
            let core = width.min(height).mul_add(0.012, 0.0).clamp(1.35, 3.2);

            for (alpha, thickness) in [(0.12, core * 4.8), (0.34, core * 2.8), (1.0, core)] {

                let mut layer = color;

                layer[3] = ((layer[3] as f32) * alpha).round() as u8;
                commands.extend([
                    DrawCommand::Line {
                        start: Vec2 { x: center_x, y: bottom_y },
                        end: tip,
                        color: layer,
                        thickness,
                    },
                    DrawCommand::Line {
                        start: Vec2 { x: center_x - half_head, y: shoulder_y },
                        end: tip,
                        color: layer,
                        thickness,
                    },
                    DrawCommand::Line {
                        start: Vec2 { x: center_x + half_head, y: shoulder_y },
                        end: tip,
                        color: layer,
                        thickness,
                    },
                ]);

            }

        }
    }
    mod window_mesh {
        use super::*;

        pub(super) fn window_frame_mesh() -> &'static (Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>) {

            static __mesh: OnceLock<(Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __mesh.get_or_init(|| {

                let outer = 0.5;
                let inner = 0.47;
                let depth = 0.5;
                let mut vertices = Vec::with_capacity(64);
                let mut indices = Vec::with_capacity(96);

                for (z, normal) in [(-depth, [0.0, 0.0, -1.0]), (depth, [0.0, 0.0, 1.0])] {

                    push_window_quad(
                        &mut vertices,
                        &mut indices,
                        [[-outer, inner, z], [outer, inner, z], [outer, outer, z], [-outer, outer, z]],
                        normal,
                    );
                    push_window_quad(
                        &mut vertices,
                        &mut indices,
                        [[-outer, -outer, z], [outer, -outer, z], [outer, -inner, z], [-outer, -inner, z]],
                        normal,
                    );
                    push_window_quad(
                        &mut vertices,
                        &mut indices,
                        [[-outer, -inner, z], [-inner, -inner, z], [-inner, inner, z], [-outer, inner, z]],
                        normal,
                    );
                    push_window_quad(
                        &mut vertices,
                        &mut indices,
                        [[inner, -inner, z], [outer, -inner, z], [outer, inner, z], [inner, inner, z]],
                        normal,
                    );

                }

                for (points, normal) in [
                    (
                        [
                            [-outer, outer, -depth],
                            [outer, outer, -depth],
                            [outer, outer, depth],
                            [-outer, outer, depth],
                        ],
                        [0.0, 1.0, 0.0],
                    ),
                    (
                        [
                            [-outer, -outer, -depth],
                            [outer, -outer, -depth],
                            [outer, -outer, depth],
                            [-outer, -outer, depth],
                        ],
                        [0.0, -1.0, 0.0],
                    ),
                    (
                        [
                            [-outer, -outer, -depth],
                            [-outer, outer, -depth],
                            [-outer, outer, depth],
                            [-outer, -outer, depth],
                        ],
                        [-1.0, 0.0, 0.0],
                    ),
                    (
                        [
                            [outer, -outer, -depth],
                            [outer, outer, -depth],
                            [outer, outer, depth],
                            [outer, -outer, depth],
                        ],
                        [1.0, 0.0, 0.0],
                    ),
                    (
                        [
                            [-inner, inner, -depth],
                            [inner, inner, -depth],
                            [inner, inner, depth],
                            [-inner, inner, depth],
                        ],
                        [0.0, -1.0, 0.0],
                    ),
                    (
                        [
                            [-inner, -inner, -depth],
                            [inner, -inner, -depth],
                            [inner, -inner, depth],
                            [-inner, -inner, depth],
                        ],
                        [0.0, 1.0, 0.0],
                    ),
                    (
                        [
                            [-inner, -inner, -depth],
                            [-inner, inner, -depth],
                            [-inner, inner, depth],
                            [-inner, -inner, depth],
                        ],
                        [1.0, 0.0, 0.0],
                    ),
                    (
                        [
                            [inner, -inner, -depth],
                            [inner, inner, -depth],
                            [inner, inner, depth],
                            [inner, -inner, depth],
                        ],
                        [-1.0, 0.0, 0.0],
                    ),
                ] {
                    push_window_quad(&mut vertices, &mut indices, points, normal);
                }

                (Arc::from(vertices), Arc::from(indices))

            })

        }

        fn push_window_quad(
            vertices: &mut Vec<crate::shared::frame::MeshVertex>,
            indices: &mut Vec<u32>,
            mut points: [[f32; 3]; 4],
            normal: [f32; 3],
        ) {

            let edge_a = [
                points[1][0] - points[0][0],
                points[1][1] - points[0][1],
                points[1][2] - points[0][2],
            ];
            let edge_b = [
                points[2][0] - points[0][0],
                points[2][1] - points[0][1],
                points[2][2] - points[0][2],
            ];
            let winding = [
                edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
                edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
                edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
            ];

            if winding[0] * normal[0] + winding[1] * normal[1] + winding[2] * normal[2] < 0.0 {
                points.swap(1, 3);
            }
            let start = vertices.len() as u32;

            vertices.extend(points.map(|position| crate::shared::frame::MeshVertex {
                position,
                normal,
                joints: [0; 4],
                weights: [0.0; 4],
            }));
            indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);

        }
    }

    use labels::{
        LabelBounds, draw_generator_label, draw_hook_marker, draw_pallet_label, generator_color,
        generator_label_bounds, hook_marker_bounds, pallet_label_bounds, text_label_bounds, window_label_bounds,
    };
    pub(super) use labels::{generator_activity_text, generator_name};
    pub(super) use projection::mesh_model;
    use projection::{entity_exact_ready, part_intersects_view, visibility_signature};
    use window::{draw_window, window_model};
    use window_mesh::window_frame_mesh;

    const __geometry_viewport_margin: f32 = 160.0;
    const __world_view_margin: f32 = 0.08;
    const __window_frame_batch_key: u64 = 0x5749_4E44_4F57_3344;
    const __max_world_labels: usize = 6;
    const __world_label_padding: f32 = 4.0;

    pub(super) fn geometry_bounds(
        parts: &[WorldPartGeometry],
        matrix: Mat4,
        bounds: WindowBounds,
    ) -> Option<(Vec2, Vec2)> {

        projection::geometry_bounds(parts, matrix, bounds)

    }

    pub(super) fn physical_bounds(
        parts: &[WorldPartGeometry],
        matrix: Mat4,
        bounds: WindowBounds,
    ) -> Option<(Vec2, Vec2)> {

        projection::physical_bounds(parts, matrix, bounds)

    }

    #[derive(Clone, Copy, Debug)]
    struct WorldLabelCandidate {
        entity_index: usize,
        kind: WorldEntityKind,
        distance: f32,
        address: usize,
        generation: u64,
        bounds: LabelBounds,
    }

    fn snapshot_is_visible(world: &WorldSnapshot, now_ms: u64) -> bool {

        world.fresh(now_ms)

    }

    pub(super) fn occlusion_ignored_parts(world: &WorldSnapshot) -> Arc<[usize]> {

        let mut ignored = Vec::new();

        for entity in world.entities.iter() {
            if entity.occlusion_parts.is_empty() {
                ignored.extend(entity.geometry.iter().map(|part| part.address));
            } else {
                ignored.extend(entity.occlusion_parts.iter().copied());
            }
        }

        ignored.retain(|address| *address != 0);
        ignored.sort_unstable();
        ignored.dedup();
        Arc::from(ignored)

    }

    pub(super) fn build_commands(
        world: &WorldSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> Vec<DrawCommand> {

        if !snapshot_is_visible(world, now_ms) {
            return Vec::new();
        }

        let accepted_labels = select_world_labels(world, matrix, bounds, settings);
        let mut commands = Vec::new();
        for (entity_index, entity) in world.entities.iter().enumerate() {

            if !accepted_labels[entity_index] {
                continue;
            }
            let Some((label, color)) = style(entity, settings) else {
                continue;
            };
            if !entity_is_valid(entity) {
                continue;
            }
            let fade = distance_opacity(entity.distance, settings.distance_culling, settings.fade_by_distance);
            if fade <= 0.0 {
                continue;
            }
            let start = commands.len();
            let color = with_alpha(parse_color(color), opacity(settings.esp_opacity));

            if matches!(
            entity.kind,
            WorldEntityKind::Generator
                | WorldEntityKind::Pallet
                | WorldEntityKind::Window
                | WorldEntityKind::Hook
        ) {

                let Some(center) = world_to_screen(entity.position, matrix, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                if center.x < -__geometry_viewport_margin
                    || center.x > bounds.width as f32 + __geometry_viewport_margin
                    || center.y < -__geometry_viewport_margin
                    || center.y > bounds.height as f32 + __geometry_viewport_margin
                {
                    continue;
                }
                if entity.kind == WorldEntityKind::Window {

                    draw_window(&mut commands, entity, matrix, bounds, color);
                    fade_commands(&mut commands[start..], fade);
                    continue;

                }
                let Some((minimum, maximum)) = geometry_bounds(&entity.geometry, matrix, bounds) else {
                    continue;
                };
                match entity.kind {

                    WorldEntityKind::Generator => {
                        draw_generator_label(&mut commands, minimum, maximum, entity, settings, color)
                    }
                    WorldEntityKind::Pallet => draw_pallet_label(
                        &mut commands,
                        Vec2 { x: (minimum.x + maximum.x) * 0.5, y: minimum.y },
                        entity,
                        settings,
                        color,
                    ),
                    WorldEntityKind::Hook => draw_hook_marker(
                        &mut commands,
                        Vec2 { x: (minimum.x + maximum.x) * 0.5, y: minimum.y },
                        entity,
                        settings,
                        color,
                    ),
                    _ => {}

                }
                fade_commands(&mut commands[start..], fade);
                continue;

            }

            let Some(position) = world_to_screen(entity.position, matrix, bounds.width as f32, bounds.height as f32)
            else {
                continue;
            };
            if !point_on_screen(position, bounds) {
                continue;
            }
            let mut text = label.to_string();

            if settings.world_distance {
                let _ = write!(text, " · {:.0} studs", entity.distance);
            }
            push_text_with_outline(
                &mut commands,
                position,
                text,
                color,
                true,
                settings.text_size,
                settings.text_outline,
            );
            fade_commands(&mut commands[start..], fade);

        }
        commands

    }

    fn select_world_labels(
        world: &WorldSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &ViolenceDistrictVisualSettings,
    ) -> Vec<bool> {

        let mut candidates = Vec::new();
        for (entity_index, entity) in world.entities.iter().enumerate() {

            let Some((label, _)) = style(entity, settings) else {
                continue;
            };
            if !entity_is_valid(entity) {
                continue;
            }
            let fade = distance_opacity(entity.distance, settings.distance_culling, settings.fade_by_distance);
            if fade <= 0.0 {
                continue;
            }

            let label_bounds = if matches!(
            entity.kind,
            WorldEntityKind::Generator
                | WorldEntityKind::Pallet
                | WorldEntityKind::Window
                | WorldEntityKind::Hook
        ) {

                let Some(center) = world_to_screen(entity.position, matrix, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                if center.x < -__geometry_viewport_margin
                    || center.x > bounds.width as f32 + __geometry_viewport_margin
                    || center.y < -__geometry_viewport_margin
                    || center.y > bounds.height as f32 + __geometry_viewport_margin
                {
                    continue;
                }
                match entity.kind {

                    WorldEntityKind::Window => window_label_bounds(entity, matrix, bounds),
                    _ => {

                        let Some((minimum, maximum)) =
                            geometry_bounds(&entity.geometry, matrix, bounds)
                        else {
                            continue;
                        };
                        match entity.kind {

                            WorldEntityKind::Generator => {
                                generator_label_bounds(minimum, maximum, entity, settings)
                            }
                            WorldEntityKind::Pallet => pallet_label_bounds(
                                Vec2 {
                                    x: (minimum.x + maximum.x) * 0.5,
                                    y: minimum.y,
                                },
                                entity,
                                settings,
                            ),
                            WorldEntityKind::Hook => hook_marker_bounds(
                                Vec2 {
                                    x: (minimum.x + maximum.x) * 0.5,
                                    y: minimum.y,
                                },
                                entity,
                                settings,
                            ),
                            _ => None,

                        }

                    }

                }

            } else {

                let Some(position) =
                    world_to_screen(entity.position, matrix, bounds.width as f32, bounds.height as f32)
                else {
                    continue;
                };
                if !point_on_screen(position, bounds) {
                    continue;
                }
                let mut text = label.to_string();
                if settings.world_distance {
                    let _ = write!(text, " · {:.0} studs", entity.distance);
                }
                text_label_bounds(position, &text, settings.text_size, true)

            };

            let Some(label_bounds) = label_bounds else {
                continue;
            };
            candidates.push(WorldLabelCandidate {
                entity_index,
                kind: entity.kind,
                distance: entity.distance,
                address: entity.key.address,
                generation: entity.key.generation,
                bounds: label_bounds,
            });

        }

        candidates.sort_unstable_by(|left, right| {
            world_label_priority(left.kind)
                .cmp(&world_label_priority(right.kind))
                .then_with(|| left.distance.total_cmp(&right.distance))
                .then_with(|| left.address.cmp(&right.address))
                .then_with(|| left.generation.cmp(&right.generation))
        });

        let mut accepted = vec![false; world.entities.len()];
        let mut occupied = Vec::with_capacity(__max_world_labels);
        for candidate in candidates {

            if occupied.len() >= __max_world_labels
                || occupied.iter().any(|bounds: &LabelBounds| {
                    bounds.overlaps(candidate.bounds, __world_label_padding)
                })
            {
                continue;
            }
            accepted[candidate.entity_index] = true;
            occupied.push(candidate.bounds);

        }
        accepted

    }

    fn world_label_priority(kind: WorldEntityKind) -> u8 {

        match kind {

            WorldEntityKind::ExitGate => 0,
            WorldEntityKind::Generator => 1,
            WorldEntityKind::Hook => 2,
            WorldEntityKind::Pallet => 3,
            WorldEntityKind::Hatch => 4,
            WorldEntityKind::Window => 5,

        }

    }

    struct BatchBuilder {
        vertices: Arc<[crate::shared::frame::MeshVertex]>,
        indices: Arc<[u32]>,
        instances: Vec<WorldMeshInstance>,
    }

    #[derive(Default)]
    pub(super) struct SceneCache {
        pub(super) view: super::esp_presets::View,
        cached_view: super::esp_presets::View,
        sequence: u64,
        generation: u64,
        visibility: Option<u64>,
        settings: Option<ViolenceDistrictVisualSettings>,
        batches: Arc<[WorldMeshBatch]>,
    }

    pub(super) fn build_scene(
        cache: &mut SceneCache,
        world: &WorldSnapshot,
        matrix: Mat4,
        depth_meshes: Arc<[crate::shared::frame::DepthMesh]>,
        settings: &ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> Option<WorldScene> {

        if !snapshot_is_visible(world, now_ms) {
            return None;
        }
        let visibility = visibility_signature(world, matrix, settings);

        if cache.sequence == world.sequence
            && cache.cached_view == cache.view
            && cache.visibility == Some(visibility)
            && cache.settings.as_ref() == Some(settings)
        {
            return (!cache.batches.is_empty()).then(|| WorldScene {
                generation: cache.generation,
                view_projection: matrix,
                depth_meshes,
                batches: Arc::clone(&cache.batches),
            });
        }
        let mut batches = BTreeMap::<u64, BatchBuilder>::new();

        for entity in world.entities.iter() {

            if !entity_is_valid(entity) {
                continue;
            }
            let Some((_, color)) = style(entity, settings) else {
                continue;
            };
            let fade = distance_opacity(entity.distance, settings.distance_culling, settings.fade_by_distance);
            if fade <= 0.0 {
                continue;
            }
            let outline_color = with_alpha(
                parse_color(color),
                (f32::from(opacity(settings.esp_opacity)) * fade * cache.view.world_opacity(entity)).round() as u8,
            );

            if entity.kind == WorldEntityKind::Window {

                let Some(part) = entity.geometry.first().filter(|part| part_intersects_view(part, matrix)) else {
                    continue;
                };
                let (vertices, indices) = window_frame_mesh();
                let batch = batches.entry(__window_frame_batch_key).or_insert_with(|| BatchBuilder {
                    vertices: Arc::clone(vertices),
                    indices: Arc::clone(indices),
                    instances: Vec::new(),
                });

                for (scale, outline_alpha, fill_alpha) in [(1.035, 0.14, 0.0), (1.018, 0.32, 0.0), (1.0, 1.0, 0.12)] {

                    let Some(model) = window_model(part, scale) else {
                        continue;
                    };
                    let mut layer_color = outline_color;

                    layer_color[3] = ((layer_color[3] as f32) * outline_alpha).round() as u8;
                    let mut fill_color = layer_color;

                    fill_color[3] = ((outline_color[3] as f32) * fill_alpha).round() as u8;
                    if !settings.character_wallcheck {
                        fill_color[3] = 0;
                    }
                    batch.instances.push(WorldMeshInstance { model, fill_color, outline_color: layer_color });

                }
                continue;

            }
            if !entity_exact_ready(entity) {
                continue;
            }
            let mut outline_color = outline_color;
            let mut fill_color = outline_color;
            fill_color[3] = ((fill_color[3] as f32) * 0.12).round() as u8;
            if entity.kind == WorldEntityKind::Generator {

                outline_color = generator_color(outline_color);
                fill_color = outline_color;
                fill_color[3] = (f32::from(outline_color[3]) * 0.08).round() as u8;
                outline_color[3] = (f32::from(outline_color[3]) * 0.72).round() as u8;

            }
            if !settings.character_wallcheck {
                fill_color[3] = 0;
            }

            for part in entity.geometry.iter() {

                if !part_intersects_view(part, matrix) {
                    continue;
                }
                let Some(mesh) = part.mesh.as_ref() else {
                    continue;
                };
                let Some(model) = mesh_model(part, mesh.center, mesh.extent) else {
                    continue;
                };
                if mesh.render_vertices.len() < 3 || mesh.render_indices.len() < 3 {
                    continue;
                }
                let key = part.mesh_id.unwrap_or_else(|| {

                    let pointer = Arc::as_ptr(mesh) as usize as u64;

                    pointer ^ (mesh.render_vertices.len() as u64).rotate_left(23)

                });
                let batch = batches.entry(key).or_insert_with(|| BatchBuilder {
                    vertices: Arc::clone(&mesh.render_vertices),
                    indices: Arc::clone(&mesh.render_indices),
                    instances: Vec::new(),
                });

                batch.instances.push(WorldMeshInstance { model, fill_color, outline_color });

            }

        }
        cache.sequence = world.sequence;
        cache.cached_view = cache.view;
        cache.generation = cache.generation.wrapping_add(1).max(1);
        cache.visibility = Some(visibility);
        cache.settings = Some(settings.clone());
        cache.batches = Arc::from(
            batches
                .into_iter()
                .map(|(key, batch)| WorldMeshBatch {
                    key,
                    vertices: batch.vertices,
                    indices: batch.indices,
                    instances: Arc::from(batch.instances),
                })
                .collect::<Vec<_>>(),
        );
        (!cache.batches.is_empty()).then(|| WorldScene {
            generation: cache.generation,
            view_projection: matrix,
            depth_meshes,
            batches: Arc::clone(&cache.batches),
        })

    }

    pub(super) fn style<'a>(
        entity: &WorldEntitySnapshot,
        settings: &'a ViolenceDistrictVisualSettings,
    ) -> Option<(&'static str, &'a str)> {

        match entity.kind {

            WorldEntityKind::Generator if settings.generators => {
                Some(("Generator", &settings.generator_color))
            }
            WorldEntityKind::Pallet if settings.pallets => match entity.pallet_state {

                Some(PalletState::Available) => Some(("Pallet", &settings.pallet_color)),
                Some(PalletState::Dropped) => Some(("Pallet", "#E66B61")),
                Some(PalletState::Destroyed) | None => None,

            },
            WorldEntityKind::Window if settings.windows => Some(("Window", &settings.window_color)),
            WorldEntityKind::ExitGate if settings.exit_gates => {
                Some(("Exit Gate", &settings.exit_gate_color))
            }
            WorldEntityKind::Hook if settings.hooks => Some(("Hook", &settings.hook_color)),
            WorldEntityKind::Hatch if settings.hatch => Some(("Hatch", &settings.hatch_color)),
            _ => None,

        }

    }

    pub(super) fn entity_is_valid(entity: &WorldEntitySnapshot) -> bool {

        entity.key.address != 0
            && entity.key.generation != 0
            && entity.position.x.is_finite()
            && entity.position.y.is_finite()
            && entity.position.z.is_finite()
            && entity.distance.is_finite()
            && entity.distance >= 0.0

    }

    fn opacity(value: f32) -> u8 {

        (value.clamp(0.0, 100.0) * 2.55).round() as u8

    }

    pub(super) fn compact_anchor(entity: &WorldEntitySnapshot, matrix: Mat4, bounds: WindowBounds) -> Option<Vec2> {

        geometry_bounds(&entity.geometry, matrix, bounds)
            .map(|(min, max)| Vec2 { x: (min.x + max.x) * 0.5, y: min.y - 20.0 })

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/world/world.services/world_overlay/inline_exact_geometry_tests.rs"]
    mod exact_geometry_tests;

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/world/world.services/world_overlay/inline_label_selection_tests.rs"]
    mod label_selection_tests;
}
