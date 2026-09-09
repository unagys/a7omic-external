mod __visibility {
use crate::settings::ViolenceDistrictVisualSettings;
use crate::shared::frame::DrawCommand;

pub(super) fn player_limit(settings: &ViolenceDistrictVisualSettings) -> f32 {
    if !settings.player_max_distance.is_finite() || !settings.distance_culling.is_finite() {
        return 0.0;
    }
    settings.player_max_distance.min(settings.distance_culling)
}

pub(super) fn distance_opacity(distance: f32, limit: f32, fade: bool) -> f32 {
    if !distance.is_finite()
        || !limit.is_finite()
        || limit <= 0.0
        || distance < 0.0
        || distance > limit
    {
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
            DrawCommand::AvatarCircle {
                alpha,
                fallback_color,
                ..
            } => {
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
    GeneratorProgress, PalletState, WorldEntityKind, WorldEntityObservation, WorldMeshEdge,
    WorldMeshGeometry, WorldMeshTriangle, WorldObservation, WorldPartGeometry,
};
use crate::shared::latest_slot::LatestSlot;
use crate::shared::shared_math::Vec3;

mod values {
use super::*;

pub(super) fn entity_position(instance: Instance<'_>) -> Option<crate::shared::shared_math::Vec3> {
    base_part_position(instance).or_else(|| {
        instance
            .descendants(__max_entity_position_nodes, __max_entity_position_depth)
            .ok()?
            .into_iter()
            .find_map(|(child, _)| base_part_position(child))
    })
}

pub(super) fn base_part_position(
    instance: Instance<'_>,
) -> Option<crate::shared::shared_math::Vec3> {
    let class = instance.class().ok()?;
    if !is_base_part_class(&class) {
        return None;
    }
    instance
        .position()
        .ok()
        .flatten()
        .filter(position_is_finite)
}

pub(super) fn position_is_finite(position: &crate::shared::shared_math::Vec3) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}

pub(super) fn is_world_entity_class(kind: WorldEntityKind, class: &str) -> bool {
    class == "Model" || (kind == WorldEntityKind::Pallet && class == "MeshPart")
}

pub(super) fn classify_world_entity(name: &str) -> Option<WorldEntityKind> {
    let normalized = normalize_world_name(name)?;
    let numbered_generator = normalized.strip_prefix("generator").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    });
    let lettered_exit_gate = normalized.strip_prefix("exitgate").is_some_and(|suffix| {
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
    let (state, interaction_position) =
        if destroyed {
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
            (
                pallet_part_state(instance, parent.address)?,
                base_part_position(instance)?,
            )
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
            for child in instance
                .children_complete(__max_entity_position_nodes)
                .ok()?
            {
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
                    instance
                        .primary_part()
                        .ok()
                        .flatten()
                        .map(|part| part.address)
                        != Some(primary)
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

    instance.typed_attributes().ok().flatten()
        .and_then(|attributes| attributes.boolean("Destroyed")) == Some(true)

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
    if !is_base_part_class(&class)
        || part.parent().ok()?.map(|parent| parent.address) != Some(parent)
    {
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
            typed
                .is_none()
                .then(|| generator.attribute_number("RepairProgress").ok().flatten())
                .flatten()
        })
        .filter(|value| value.is_finite() && (0.0..=100.0).contains(value));
    if let Some(current) = current {
        return Some(GeneratorProgress {
            current: current as f32,
            maximum: 100.0,
        });
    }

    let current = read_progress_value(process, generator, &["RepairProgress", "Progress"])?;
    let maximum = read_progress_value(
        process,
        generator,
        &["RepairProgressMax", "MaxRepairProgress", "MaxProgress"],
    )?;
    (maximum > 0.0 && current >= 0.0 && current <= maximum)
        .then_some(GeneratorProgress { current, maximum })
}

pub(super) fn read_generator_activity(generator: Instance<'_>) -> crate::services::world::GeneratorActivity {

    let mut activity = crate::services::world::GeneratorActivity::default();
    let parent = generator.parent().ok().flatten().map(|parent| parent.address);
    let Some(attributes) = generator.typed_attributes().ok().flatten() else {
        return activity;
    };
    if parent.is_none()
        || generator.parent().ok().flatten().map(|parent| parent.address) != parent
    {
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
        let mut candidates = children
            .iter()
            .filter(|(_, actual)| actual.as_str() == *name);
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
                let mut meshes = process
                    .try_clone_reader()
                    .map_err(|error| error.to_string())
                    .and_then(Meshes::spawn);
                let mut mesh_retry_at = Instant::now() + __mesh_retry_delay;
                while worker_running.load(Ordering::Acquire) {
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(50))
                    else {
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
                            record_issue(
                                &mut observation,
                                request.workspace,
                                "mesh worker",
                                &error,
                            );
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
            || self
                .last_request
                .is_none_or(|last| now.saturating_duration_since(last) >= __world_scan_interval)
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
mod __world_observer_tests {
use super::*;
use std::sync::mpsc;

#[test]
fn dropping_the_observer_does_not_wait_for_an_in_flight_scan() {
    let (release, wait) = mpsc::channel();
    let (finished, completion) = mpsc::channel();
    let scan = thread::spawn(move || {
        wait.recv().unwrap();
        finished.send(()).unwrap();
    });
    let running = Arc::new(AtomicBool::new(true));
    let observer = WorldObserver {
        mailbox: Arc::new(WorldMailbox::default()),
        running: Arc::clone(&running),
        thread: Some(scan),
        last_request: None,
        workspace: 0,
    };
    let (entered, entry) = mpsc::channel();
    let (dropped, drop_result) = mpsc::channel();
    let dropping = thread::spawn(move || {
        entered.send(()).unwrap();
        drop(observer);
        dropped.send(()).unwrap();
    });
    entry.recv().unwrap();
    let returned = drop_result.recv_timeout(Duration::from_secs(1));
    let cancelled = !running.load(Ordering::Acquire);
    release.send(()).unwrap();
    completion.recv_timeout(Duration::from_secs(1)).unwrap();
    dropping.join().unwrap();
    assert!(
        returned.is_ok(),
        "profile cleanup must not join the scanner on the control thread"
    );
    assert!(cancelled);
}

struct WorldHost {
    workspace: usize,
}

impl ProcessIo for WorldHost {
    fn read_bytes(
        &self,
        address: usize,
        buffer: &mut [u8],
    ) -> Result<(), crate::process::ProcessError> {
        Err(crate::process::ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })
    }
}

impl crate::process::ProcessWrite for WorldHost {
    fn write_bytes(
        &self,
        _address: usize,
        _buffer: &[u8],
    ) -> Result<(), crate::process::ProcessError> {
        Err(crate::process::ProcessError::WriteUnavailable)
    }
}

impl GameModifierHost for WorldHost {
    fn process(&self) -> &dyn crate::process::ProcessMemory {
        self
    }

    fn data_model(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize {
        self.workspace
    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {
        Err("the world mailbox fixture has no process reader".into())
    }

    fn refresh_world_depth(
        &mut self,
        _ignored: Arc<[usize]>,
        _now: Instant,
    ) -> Result<Arc<[crate::shared::frame::DepthMesh]>, String> {
        Ok(Arc::from([]))
    }
}

#[test]
fn old_workspace_results_and_errors_cannot_enter_the_current_world() {
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: None,
        workspace: 0,
    };
    let host = WorldHost { workspace: 0x20000 };
    for result in [
        Ok(WorldObservation::default()),
        Err("old map read failed".into()),
    ] {
        mailbox.result.publish((0x10000, result));
        assert!(observer.refresh(&host, Instant::now()).is_none());
    }
    assert_eq!(mailbox.request.take().unwrap().workspace, host.workspace);
    let observation = WorldObservation {
        updated_at_ms: 1_000,
        ..Default::default()
    };
    mailbox
        .result
        .publish((host.workspace, Ok(observation.clone())));
    assert_eq!(
        observer.refresh(&host, Instant::now()).unwrap().unwrap(),
        observation
    );
}

#[test]
fn current_workspace_failure_is_not_silenced_by_the_mailbox() {
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: None,
        workspace: 0,
    };
    let host = WorldHost { workspace: 0x20000 };
    mailbox
        .result
        .publish((host.workspace, Err("current map read failed".into())));
    assert_eq!(
        observer
            .refresh(&host, Instant::now())
            .unwrap()
            .unwrap_err(),
        "current map read failed"
    );
}

#[test]
fn workspace_change_does_not_wait_for_the_previous_scan_interval() {
    let now = Instant::now();
    let mailbox = Arc::new(WorldMailbox::default());
    let mut observer = WorldObserver {
        mailbox: Arc::clone(&mailbox),
        running: Arc::new(AtomicBool::new(true)),
        thread: None,
        last_request: Some(now),
        workspace: 0x10000,
    };
    let host = WorldHost { workspace: 0x20000 };
    assert!(observer.refresh(&host, now).is_none());
    assert_eq!(mailbox.request.take().unwrap().workspace, host.workspace);
    assert_eq!(observer.workspace, host.workspace);
}

}

fn scan_world(
    process: &dyn ProcessIo,
    workspace_address: usize,
) -> Result<WorldObservation, String> {
    let mut observation = WorldObservation {
        updated_at_ms: crate::shared::time::unix_ms(),
        ..Default::default()
    };
    let workspace = Instance::new(process, workspace_address);
    let Some(map) = find_map(workspace)? else {
        return Ok(observation);
    };
    if map
        .parent()
        .map_err(|error| error.to_string())?
        .map(|parent| parent.address)
        != Some(workspace_address)
    {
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
            record_issue(
                &mut observation,
                instance.address,
                "position",
                "no current finite part position",
            );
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
        || map
            .parent()
            .map_err(|error| error.to_string())?
            .map(|parent| parent.address)
            != Some(workspace_address)
    {
        return Err("world map changed during the scan".into());
    }
    Ok(observation)
}

fn record_issue(
    observation: &mut WorldObservation,
    address: usize,
    stage: &str,
    error: impl std::fmt::Display,
) {
    if observation.issues.len() < __max_world_issues {
        observation
            .issues
            .push(format!("{stage} at {address:#x}: {error}"));
    } else if observation.issues.len() == __max_world_issues {
        observation
            .issues
            .push("Additional world read issues omitted".into());
    }
}

fn find_map(workspace: Instance<'_>) -> Result<Option<Instance<'_>>, String> {
    if let Some(map) = workspace
        .find_child("Map")
        .map_err(|error| error.to_string())?
    {
        return Ok(Some(map));
    }
    workspace
        .find_child("CurrentMap")
        .map_err(|error| error.to_string())
}

mod __world_geometry {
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

    read_geometry_parts(
        process,
        instance.address,
        parts,
        GeometrySelection::Generator,
    )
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
    for child in instance
        .children_complete(32)
        .map_err(|error| error.to_string())?
    {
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
        for part in child
            .children_complete(32)
            .map_err(|error| error.to_string())?
        {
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
        let transparency =
            read_value::<f32>(process, address).map_err(|error| error.to_string())?;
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
        let nested_entity = parent
            .name()
            .ok()
            .and_then(|name| classify_world_entity(&name))
            .is_some_and(|kind| {
                parent
                    .class()
                    .ok()
                    .is_some_and(|class| is_world_entity_class(kind, &class))
            });
        if nested_entity {
            return false;
        }
        part = parent;
    }

    false
}

pub(super) fn window_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
) -> Vec<WorldPartGeometry> {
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

            is_base_part_class(&class)
                .then(|| read_part_geometry(process, child, &class))
                .flatten()
        })
        .into_iter()
        .collect()
}

pub(super) fn read_part_geometry(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
    class: &str,
) -> Option<WorldPartGeometry> {
    let primitive_field = instance
        .address
        .checked_add(offsets::base_part::__primitive)?;
    let primitive = read_value::<usize>(process, primitive_field)
        .ok()
        .filter(|value| *value != 0)?;
    let position = read_value(
        process,
        primitive.checked_add(offsets::primitive::__position)?,
    )
    .ok()?;
    let rotation: crate::shared::shared_math::Mat3 = read_value(
        process,
        primitive.checked_add(offsets::primitive::__rotation)?,
    )
    .ok()?;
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
            read_native_shape(process, instance.address, class)
                .ok()
                .flatten()
                .and_then(native_geometry),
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
    let mut meshes = children
        .into_iter()
        .filter(|child| child.class().ok().as_deref() == Some("SpecialMesh"));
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
        .unwrap_or(Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        });

    PartMesh::Remote {
        id,
        scale: Some(scale),
    }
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

        triangles.push(WorldMeshTriangle {
            vertices: vertices_for_face,
        });
        for [start, end] in [
            [vertices_for_face[0], vertices_for_face[1]],
            [vertices_for_face[1], vertices_for_face[2]],
            [vertices_for_face[2], vertices_for_face[0]],
        ] {
            let key = if start < end {
                (start, end)
            } else {
                (end, start)
            };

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
                .or_insert(MeshEdgeState {
                    faces: [face_index, 0],
                    face_count: 1,
                    normal,
                    crease: false,
                });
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
        center: Vec3 {
            x: asset.center[0],
            y: asset.center[1],
            z: asset.center[2],
        },
        extent: Vec3 {
            x: asset.extent[0],
            y: asset.extent[1],
            z: asset.extent[2],
        },
    })
}

pub(super) fn mesh_vertex_key(position: Vec3) -> (i64, i64, i64) {
    let quantize = |value: f32| (value as f64 * 10_000.0).round() as i64;

    (
        quantize(position.x),
        quantize(position.y),
        quantize(position.z),
    )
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

pub(super) fn geometry_center(
    parts: &[WorldPartGeometry],
) -> Option<crate::shared::shared_math::Vec3> {
    if parts.is_empty() {
        return None;
    }
    let total = parts.iter().fold(
        crate::shared::shared_math::Vec3::default(),
        |total, part| crate::shared::shared_math::Vec3 {
            x: total.x + part.position.x,
            y: total.y + part.position.y,
            z: total.z + part.position.z,
        },
    );
    let count = parts.len() as f32;

    Some(crate::shared::shared_math::Vec3 {
        x: total.x / count,
        y: total.y / count,
        z: total.z / count,
    })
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

    [
        "cable",
        "wire",
        "hose",
        "cord",
        "generatorpoint",
        "geninvis",
        "rootpart",
    ]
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
        if parent
            .name()
            .ok()
            .is_some_and(|name| is_generator_non_silhouette_name(&name))
        {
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
use __world_geometry::*;

mod __world_discovery {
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
        let children = parent
            .children_complete(remaining)
            .map_err(|error| error.to_string())?;
        for child in children {
            if child
                .parent()
                .map_err(|error| error.to_string())?
                .is_none_or(|current| current.address != parent.address)
            {
                record_issue(
                    observation,
                    child.address,
                    "hierarchy",
                    "detached child omitted",
                );
                continue;
            }
            if !seen.insert(child.address) {
                record_issue(
                    observation,
                    child.address,
                    "hierarchy",
                    "cycle or duplicate child omitted",
                );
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
                    return Err(
                        "world entity hierarchy exceeds its bounded container traversal".into(),
                    );
                }
                containers += 1;
                queue.push_back((child, depth + 1, next_owner));
            }
        }
    }
    Ok(found)
}
}
use __world_discovery::world_nodes;

mod __world_mesh {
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
        Self {
            meshes: VecDeque::new(),
            bytes: 0,
            capacity,
            budget,
        }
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
            let (_, _, expired) = self
                .meshes
                .pop_front()
                .expect("retired mesh budget must match entries");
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

    pub(super) fn refresh(
        &mut self,
        observations: &mut [WorldEntityObservation],
    ) -> Result<(), String> {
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
        for part in observations
            .iter_mut()
            .flat_map(|entity| &mut entity.geometry)
        {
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

    #[cfg(test)]
    pub(super) fn wait_for_meshes(
        &mut self,
        observations: &mut [WorldEntityObservation],
        timeout: Duration,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        self.refresh(observations)?;
        loop {
            let missing = observations
                .iter()
                .flat_map(|entity| &entity.geometry)
                .filter(|part| part.mesh_id.is_some() && part.mesh.is_none())
                .count();
            if missing == 0 {
                return Ok(());
            }
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| {
                    format!(
                        "world mesh load timed out with {missing} unresolved parts: {:?}",
                        self.failures
                            .iter()
                            .map(|(request, error)| (request.id, error))
                            .collect::<Vec<_>>()
                    )
                })?;
            if let Some(ready) = self.mailbox.result.wait(remaining) {
                self.ready = ready;
            }
            self.refresh(observations)?;
        }
    }
}

fn summarized_failures(failures: &[(Request, Arc<str>)]) -> Vec<(Request, Arc<str>, usize)> {
    let mut summary = BTreeMap::<u64, (Request, Arc<str>, usize)>::new();

    for (request, error) in failures {
        summary
            .entry(request.id)
            .and_modify(|(_, _, instances)| *instances += 1)
            .or_insert((*request, Arc::clone(error), 1));
    }
    summary.into_values().collect()
}

fn failure_summary(error: &str) -> &str {
    if error.contains("401 Unauthorized") {
        "asset delivery unauthorized"
    } else if error.contains("local cache unavailable")
        || error.contains("not in a current typed mesh cache")
    {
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
                !ready.contains_key(&request.id)
                    && retry.get(request).is_none_or(|retry| now >= retry.at)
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
                        Retry {
                            at: Instant::now() + __mesh_retry_delay,
                            error: error.into(),
                        },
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

fn publish(
    mailbox: &Mailbox,
    ready: &MeshCache,
    retry: &HashMap<Request, Retry>,
    requested: &[Request],
) {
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
    requested
        .binary_search_by_key(&id, |request| request.id)
        .is_ok()
}

#[cfg(test)]
mod tests {
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

use super::*;

fn observation(ids: &[u64], address: usize) -> WorldEntityObservation {
    WorldEntityObservation {
        address,
        kind: WorldEntityKind::Generator,
        name: "Generator".into(),
        position: Vec3::default(),
        geometry: ids
            .iter()
            .enumerate()
            .map(|(index, id)| WorldPartGeometry {
                address: address + index + 1,
                position: Vec3::default(),
                rotation: crate::shared::shared_math::Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
                size: Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                },
                authored_scale: None,
                mesh_id: Some(*id),
                mesh: None,
            })
            .collect(),
        occlusion_parts: Vec::new(),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: None,
    }
}

fn take_completion(worker: &mut Meshes, observations: &mut [WorldEntityObservation]) {
    worker
        .wait_for_meshes(observations, Duration::from_secs(2))
        .unwrap();
}

#[test]
fn a_slow_mesh_does_not_block_world_refresh_and_latest_scope_replaces_old_pending_loads() {
    let (entered, entries) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        if id == 1 {
            released.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut first = [observation(&[1, 2], 0x1000)];
    worker.refresh(&mut first).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 1);
    assert!(first[0].geometry.iter().all(|part| part.mesh.is_none()));
    let mut latest = [observation(&[3], 0x2000)];
    worker.refresh(&mut latest).unwrap();
    release.send(()).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 3);
    take_completion(&mut worker, &mut latest);
    assert!(latest[0].geometry[0].mesh.is_some());
    assert!(
        entries.try_recv().is_err(),
        "obsolete mesh 2 must not enter a FIFO backlog"
    );
}

#[test]
fn a_shared_asset_loads_once_without_replacing_current_entity_transforms() {
    let loads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&loads);
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        assert_eq!(id, 7);
        counted.fetch_add(1, Ordering::Relaxed);
        Ok(native_asset(NativeShape::Cylinder))
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    worker.refresh(&mut entities).unwrap();
    entities[1].geometry[0].position.x = 123.0;
    take_completion(&mut worker, &mut entities);
    assert_eq!(loads.load(Ordering::Relaxed), 1);
    assert_eq!(entities[1].geometry[0].position.x, 123.0);
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        entities[1].geometry[0].mesh.as_ref().unwrap()
    ));
}

#[test]
fn an_unavailable_mesh_does_not_become_a_reference_shape_or_a_box() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        Err("identity-backed mesh unavailable".into())
    })
    .unwrap();
    let mut entities = [observation(&[116_171_774_308_061], 0x1000)];
    worker.refresh(&mut entities).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        116_171_774_308_061
    );
    let result = worker.mailbox.result.wait(Duration::from_secs(1)).unwrap();
    assert!(result.is_empty());
    worker.mailbox.result.publish(result);
    worker.refresh(&mut entities).unwrap();
    assert!(entities[0].geometry[0].mesh.is_none());
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(
        entries.try_recv().is_err(),
        "a failed asset must not retry every world scan"
    );
}

#[test]
fn a_failed_anchor_does_not_hide_a_shared_asset_available_on_another_current_entity() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        if anchor == 0x1000 {
            return Err("mesh owner is unreadable".into());
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    take_completion(&mut worker, &mut entities);
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    assert!(entries.try_recv().is_err());
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        entities[1].geometry[0].mesh.as_ref().unwrap()
    ));
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(report.issues.is_empty());
}

#[test]
fn failing_shared_anchors_each_keep_their_own_retry_delay() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        Err("mesh owner is unreadable".into())
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    worker.refresh(&mut entities).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    worker.refresh(&mut entities).unwrap();
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(
        entries.try_recv().is_err(),
        "failed anchors must not alternate retries on every scan"
    );
    assert!(
        entities
            .iter()
            .flat_map(|entity| &entity.geometry)
            .all(|part| part.mesh.is_none())
    );
}

#[test]
fn a_new_mesh_anchor_retries_without_inheriting_the_previous_failure_delay() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        if anchor == 0x1000 {
            return Err("old mesh owner is unavailable".into());
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut old = [observation(&[7], 0x1000)];
    worker.refresh(&mut old).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    worker.refresh(&mut old).unwrap();
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains("7: old mesh owner is unavailable"))
    );

    let mut current = [observation(&[7], 0x2000)];
    worker.refresh(&mut current).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    take_completion(&mut worker, &mut current);
    assert!(current[0].geometry[0].mesh.is_some());
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(report.issues.is_empty());
}

#[test]
fn native_geometry_does_not_need_a_remote_asset() {
    let mut worker =
        Meshes::spawn_with_loader(|_, _| panic!("native geometry must not be downloaded")).unwrap();
    let mut entity = observation(&[1], 0x1000);
    entity.geometry[0].mesh_id = None;
    let mesh = native_geometry(NativeShape::Ball).unwrap();
    entity.geometry[0].mesh = Some(Arc::clone(&mesh));
    let mut entities = [entity];
    worker.refresh(&mut entities).unwrap();
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        &mesh
    ));
}

#[test]
fn repeated_mesh_failures_are_reported_once_per_asset() {
    let failures = vec![
        (
            Request {
                id: 7,
                anchor: 0x1000,
            },
            Arc::<str>::from("private asset"),
        ),
        (
            Request {
                id: 7,
                anchor: 0x2000,
            },
            Arc::<str>::from("private asset"),
        ),
        (
            Request {
                id: 9,
                anchor: 0x3000,
            },
            Arc::<str>::from("missing asset"),
        ),
    ];
    let summary = summarized_failures(&failures);

    assert_eq!(summary.len(), 2);
    assert_eq!(summary[0].0.id, 7);
    assert_eq!(summary[0].0.anchor, 0x1000);
    assert_eq!(summary[0].2, 2);
    assert_eq!(summary[1].0.id, 9);
    assert_eq!(summary[1].2, 1);
}

#[test]
fn mesh_failure_notes_hide_nested_transport_noise() {
    assert_eq!(
        failure_summary(
            "local cache unavailable; memory lookup failed; asset delivery failed: HTTP status client error (401 Unauthorized)"
        ),
        "asset delivery unauthorized"
    );
    assert_eq!(
        failure_summary("mesh is not in a current typed mesh cache"),
        "mesh cache unavailable"
    );
    assert_eq!(
        failure_summary("invalid mesh header"),
        "invalid mesh header"
    );
}

#[test]
fn clearing_the_world_retires_a_load_that_is_already_in_flight() {
    let (entered, entries) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        released.recv_timeout(Duration::from_secs(2)).unwrap();
        Ok(native_asset(NativeShape::Block))
    })
    .unwrap();
    worker.refresh(&mut [observation(&[1, 2], 0x1000)]).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 1);
    worker.refresh(&mut []).unwrap();
    release.send(()).unwrap();
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(entries.try_recv().is_err());
}

#[test]
fn a_resolved_mesh_survives_a_round_gap_without_loading_evicted_process_data_again() {
    let mut loaded = false;
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        assert_eq!(id, 7);
        if loaded {
            return Err("the process evicted its parsed mesh".into());
        }
        loaded = true;
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut first = [observation(&[7], 0x1000)];
    take_completion(&mut worker, &mut first);
    let first_mesh = Arc::clone(first[0].geometry[0].mesh.as_ref().unwrap());
    worker.refresh(&mut []).unwrap();
    while worker
        .mailbox
        .result
        .wait(Duration::from_secs(1))
        .unwrap()
        .contains_key(&7)
    {}
    let mut next = [observation(&[7], 0x2000)];
    next[0].geometry[0].position.x = 123.0;
    take_completion(&mut worker, &mut next);
    assert!(Arc::ptr_eq(
        &first_mesh,
        next[0].geometry[0].mesh.as_ref().unwrap()
    ));
    assert_eq!(next[0].geometry[0].position.x, 123.0);
}

#[test]
fn retired_meshes_evict_oldest_entries_under_both_count_and_byte_limits() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    for (capacity, budget) in [(2, usize::MAX), (8, bytes * 2)] {
        let mut retired = Retired::new(capacity, budget);
        let mut ready = MeshCache::new();
        for id in 1..=3 {
            ready.insert(id, Arc::clone(&mesh));
            retired.update(&[], &mut ready);
            assert!(ready.is_empty());
            assert!(retired.meshes.len() <= capacity);
            assert!(retired.bytes <= budget);
        }
        assert_eq!(
            retired
                .meshes
                .iter()
                .map(|entry| entry.0)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(retired.bytes, bytes * 2);
    }
}

#[test]
fn requested_mesh_is_restored_before_retiring_the_previous_scope() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    let mut retired = Retired::new(1, bytes);
    let mut ready = MeshCache::from([(1, Arc::clone(&mesh))]);
    retired.update(&[], &mut ready);
    ready.insert(2, Arc::clone(&mesh));
    retired.update(
        &[Request {
            id: 1,
            anchor: 0x2000,
        }],
        &mut ready,
    );
    assert_eq!(ready.len(), 1);
    assert!(Arc::ptr_eq(&ready[&1], &mesh));
    assert_eq!(retired.meshes.front().unwrap().0, 2);
    assert_eq!(retired.bytes, bytes);
}

#[test]
fn retirement_budget_never_drops_active_meshes_or_keeps_oversized_assets() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    for (capacity, budget) in [(0, usize::MAX), (8, bytes - 1)] {
        let mut retired = Retired::new(capacity, budget);
        let mut ready = MeshCache::from([(1, Arc::clone(&mesh)), (2, Arc::clone(&mesh))]);
        let requested = [
            Request {
                id: 1,
                anchor: 0x1000,
            },
            Request {
                id: 2,
                anchor: 0x2000,
            },
        ];
        retired.update(&requested, &mut ready);
        assert_eq!(ready.len(), 2);
        retired.update(&[], &mut ready);
        assert!(ready.is_empty());
        assert!(retired.meshes.is_empty());
        assert_eq!(retired.bytes, 0);
    }
}

}

}
use __world_mesh::*;

#[cfg(test)]
mod tests {
use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

#[derive(Default)]
struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    fn set<T: Pod>(&self, address: usize, value: T) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }

    fn set_bytes(&self, address: usize, value: &[u8]) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in value.iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }

    fn set_name(&self, instance: usize, container: usize, name: &str) {
        let string = container + offsets::instance::__name;
        self.set(instance + offsets::instance::__name_container, container);
        if name.len() >= 16 {
            let data = container + 0x200;
            self.set(string, data);
            self.set_bytes(data, name.as_bytes());
        } else {
            self.set_bytes(string, name.as_bytes());
        }
        self.set(string + offsets::misc::__string_length, name.len() as u64);
    }

    fn set_string(&self, address: usize, storage: usize, value: &str) {
        if value.len() >= 16 {
            self.set(address, storage);
            self.set_bytes(storage, value.as_bytes());
        } else {
            self.set_bytes(address, value.as_bytes());
        }
        self.set(address + offsets::misc::__string_length, value.len() as u64);
    }

    fn set_class(&self, instance: usize, descriptor: usize, name: usize, class: &str) {
        self.set(instance + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, name);
        if class.len() >= 16 {
            let data = name + 0x200;
            self.set(name, data);
            self.set_bytes(data, class.as_bytes());
        } else {
            self.set_bytes(name, class.as_bytes());
        }
        self.set(name + offsets::misc::__string_length, class.len() as u64);
    }

    fn set_child(&self, parent: usize, listing: usize, child: usize) {
        self.set(parent + offsets::instance::__children_start, listing);
        self.set(listing, listing + 0x100);
        self.set(listing + offsets::instance::__children_end, listing + 0x110);
        self.set(listing + 0x100, child);
    }

    fn set_children(&self, parent: usize, listing: usize, children: &[usize]) {
        let entries = listing + 0x100;
        self.set(parent + offsets::instance::__children_start, listing);
        self.set(listing, entries);
        self.set(
            listing + offsets::instance::__children_end,
            entries + children.len() * 0x10,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }
    }

    fn set_number_attribute(
        &self,
        instance: usize,
        component: usize,
        entry: usize,
        listing: usize,
        key: usize,
        name: &str,
        value: f64,
    ) {
        self.set(instance + 0x38, component);
        self.set(component, component + 0x100);
        self.set(component + 0x8, component + 0x110);
        self.set(component + 0x100, entry);
        self.set(component + 0x108, 10_usize);
        self.set(entry, 0_u64);
        self.set(entry + 0x8, listing);
        self.set(entry + 0x10, (1_u64 << 32) | 1);
        self.set(listing, key);
        self.set(listing + 0x8, key + 0x200);
        self.set(key + 0x208, key + 0x300);
        self.set_bytes(key + 0x300, b"double");
        self.set(key + 0x300 + offsets::misc::__string_length, 6_u64);
        self.set_bytes(key + 0x8, name.as_bytes());
        self.set(key + 0x8 + offsets::misc::__string_length, name.len() as u64);
        self.set(listing + 0x18, value);
    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())
    }
}

#[test]
fn classifies_all_violence_district_world_entities_from_names() {
    assert_eq!(
        classify_world_entity("Generator_01"),
        Some(WorldEntityKind::Generator)
    );
    assert_eq!(classify_world_entity("GeneratorPoint2"), None);
    assert_eq!(classify_world_entity("GeneratorBody"), None);
    assert_eq!(
        classify_world_entity("Palletwrong"),
        Some(WorldEntityKind::Pallet)
    );
    assert_eq!(
        classify_world_entity("PalletModel"),
        Some(WorldEntityKind::Pallet)
    );
    assert_eq!(classify_world_entity("PalletCrateV1(Y)"), None);
    assert_eq!(classify_world_entity("PalletCrateV2(B)"), None);
    assert_eq!(classify_world_entity("PalletCrateV4(R)"), None);
    assert_eq!(
        classify_world_entity("WindowFrame"),
        Some(WorldEntityKind::Window)
    );
    assert_eq!(
        classify_world_entity("Exit_Gate_A"),
        Some(WorldEntityKind::ExitGate)
    );
    assert_eq!(
        classify_world_entity("Gate"),
        Some(WorldEntityKind::ExitGate)
    );
    assert_eq!(classify_world_entity("FinishLine"), None);
    assert_eq!(classify_world_entity("FininshLine"), None);
    assert_eq!(classify_world_entity("Hook"), Some(WorldEntityKind::Hook));
    assert_eq!(classify_world_entity("HooksMeat"), None);
    assert_eq!(classify_world_entity("HookDecoration"), None);
    assert_eq!(classify_world_entity("Hatch"), Some(WorldEntityKind::Hatch));
    for decoy in [
        "Generator.Point.2",
        "Generator__01",
        "Generator_01_",
        "Exit/Gate/A",
        "Exit__Gate_A",
        " Hook",
        "Hook!",
    ] {
        assert_eq!(classify_world_entity(decoy), None, "accepted {decoy}");
    }
}

#[test]
fn world_discovery_keeps_outer_canonical_roots_and_omits_detached_decoys() {
    let process = FakeProcess::default();
    let map = 0x10_000;
    let generator = 0x20_000;
    let holder = 0x30_000;
    let live_hook = 0x40_000;
    let nested_hook = 0x50_000;
    let nested_pallet = 0x60_000;
    let detached_hook = 0x70_000;

    process.set_children(map, 0x80_000, &[generator, holder, detached_hook]);
    process.set_children(generator, 0x81_000, &[nested_hook, nested_pallet]);
    process.set_child(holder, 0x82_000, live_hook);
    for (child, parent) in [
        (generator, map),
        (holder, map),
        (live_hook, holder),
        (nested_hook, generator),
        (nested_pallet, generator),
    ] {
        process.set(child + offsets::instance::__parent, parent);
    }
    process.set(detached_hook + offsets::instance::__parent, 0xdead);
    for (index, (address, class, name)) in [
        (generator, "Model", "Generator_01"),
        (holder, "Folder", "Hooks"),
        (live_hook, "Model", "Hook"),
        (nested_hook, "Model", "Hook"),
        (nested_pallet, "MeshPart", "PalletModel"),
        (detached_hook, "Model", "Hook"),
    ]
    .into_iter()
    .enumerate()
    {
        process.set_class(
            address,
            0x90_000 + index * 0x1000,
            0x90_100 + index * 0x1000,
            class,
        );
        process.set_name(address, 0xa0_000 + index * 0x1000, name);
    }
    let mut observation = WorldObservation::default();
    let nodes = world_nodes(Instance::new(&process, map), &mut observation).unwrap();
    let addresses = nodes
        .into_iter()
        .map(|(instance, _)| instance.address)
        .collect::<Vec<_>>();

    assert_eq!(addresses, vec![generator, live_hook]);
    assert!(
        observation
            .issues
            .iter()
            .any(|issue| issue.contains("detached child omitted"))
    );
}

#[test]
fn exit_gate_geometry_keeps_only_the_canonical_box_and_lever_main() {
    let process = FakeProcess::default();
    let gate = 0x10_000;
    let wall = 0x20_000;
    let box_part = 0x30_000;
    let lever = 0x40_000;
    let main = 0x50_000;
    process.set_children(gate, 0x60_000, &[wall, box_part, lever]);
    process.set_child(lever, 0x61_000, main);
    for (child, parent) in [(wall, gate), (box_part, gate), (lever, gate), (main, lever)] {
        process.set(child + offsets::instance::__parent, parent);
    }
    process.set_class(gate, 0x70_000, 0x71_000, "Model");
    process.set_class(wall, 0x72_000, 0x73_000, "Part");
    process.set_class(box_part, 0x74_000, 0x75_000, "Part");
    process.set_class(lever, 0x76_000, 0x77_000, "Model");
    process.set_class(main, 0x78_000, 0x79_000, "Part");
    process.set_name(wall, 0x80_000, "Wall");
    process.set_name(box_part, 0x81_000, "Box");
    process.set_name(lever, 0x82_000, "ExitLever");
    process.set_name(main, 0x83_000, "Main");
    for (index, part) in [wall, box_part, main].into_iter().enumerate() {
        let primitive = 0x90_000 + index * 0x1_000;
        process.set(part + offsets::base_part::__primitive, primitive);
        process.set(part + offsets::base_part::__transparency, 0.0_f32);
        process.set(
            primitive + offsets::primitive::__position,
            Vec3 {
                x: index as f32,
                y: 0.0,
                z: 0.0,
            },
        );
        process.set(
            primitive + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        );
        process.set(
            primitive + offsets::primitive::__size,
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        process.set(part + offsets::base_part::__shape, 1_u8);
    }

    let (geometry, occlusion) = gate_geometry(&process, Instance::new(&process, gate)).unwrap();
    let addresses = geometry.iter().map(|part| part.address).collect::<Vec<_>>();

    assert_eq!(addresses, vec![box_part, main]);
    assert_eq!(occlusion, vec![box_part, main]);
    assert_eq!(gate_position(Instance::new(&process, gate)).unwrap().x, 2.0);
}

#[test]
fn exit_gate_geometry_rejects_duplicate_canonical_parts() {
    let process = FakeProcess::default();
    let gate = 0x10_000;
    let first = 0x20_000;
    let second = 0x30_000;
    process.set_children(gate, 0x40_000, &[first, second]);
    for (index, part) in [first, second].into_iter().enumerate() {
        process.set(part + offsets::instance::__parent, gate);
        process.set_class(
            part,
            0x50_000 + index * 0x1000,
            0x50_100 + index * 0x1000,
            "Part",
        );
        process.set_name(part, 0x60_000 + index * 0x1000, "Box");
    }

    assert_eq!(
        gate_geometry(&process, Instance::new(&process, gate)).unwrap_err(),
        "exit gate has duplicate canonical Box parts"
    );
    assert!(gate_position(Instance::new(&process, gate)).is_none());
}

#[test]
fn ignores_names_without_a_world_kind() {
    assert_eq!(classify_world_entity("Map"), None);
    assert_eq!(classify_world_entity("FinishPlatform"), None);
}

#[test]
fn accepts_world_models_and_the_pallet_mesh_schema_only() {
    for kind in [
        WorldEntityKind::Generator,
        WorldEntityKind::Pallet,
        WorldEntityKind::Window,
        WorldEntityKind::ExitGate,
        WorldEntityKind::Hook,
        WorldEntityKind::Hatch,
    ] {
        assert!(is_world_entity_class(kind, "Model"));
        assert_eq!(
            is_world_entity_class(kind, "MeshPart"),
            kind == WorldEntityKind::Pallet
        );
        for class in ["Part", "Motor6D", "StringValue"] {
            assert!(!is_world_entity_class(kind, class));
        }
    }
}

#[test]
fn resolves_only_live_pallet_states_from_the_gameplay_folder() {
    let process = FakeProcess::default();
    let pallets = 0x1000;
    let active = 0x2000;
    let active_root = 0x3000;
    let map = 0x4000;
    let decorative = 0x5000;
    let decorative_root = 0x6000;
    let consumed = 0x7000;
    let dropped = 0x8000;
    let dropped_root = 0x9000;
    let active_primitive = 0xa000;
    let dropped_primitive = 0xb000;

    process.set_name(pallets, 0x10000, "Pallets");
    process.set(pallets + offsets::instance::__parent, map);
    process.set_name(active_root, 0x11000, "HumanoidRootPart");
    process.set_name(map, 0x12000, "Map");
    process.set_name(decorative_root, 0x13000, "HumanoidRootPart");
    process.set_name(dropped_root, 0x14000, "HumanoidRootPart");
    for (index, address) in [active, decorative, consumed, dropped]
        .into_iter()
        .enumerate()
    {
        process.set_name(address, 0x30000 + index * 0x1000, "Palletwrong");
        process.set_class(
            address,
            0x40000 + index * 0x1000,
            0x40100 + index * 0x1000,
            "Model",
        );
    }
    for (index, (root, parent)) in [
        (active_root, active),
        (decorative_root, decorative),
        (dropped_root, dropped),
    ]
    .into_iter()
    .enumerate()
    {
        process.set_class(
            root,
            0x50000 + index * 0x1000,
            0x50100 + index * 0x1000,
            "Part",
        );
        process.set(root + offsets::instance::__parent, parent);
    }
    process.set(active + offsets::instance::__parent, pallets);
    process.set(consumed + offsets::instance::__parent, pallets);
    process.set(decorative + offsets::instance::__parent, map);
    process.set(dropped + offsets::instance::__parent, pallets);
    process.set_child(active, 0x20000, active_root);
    process.set_child(decorative, 0x21000, decorative_root);
    process.set_child(dropped, 0x22000, dropped_root);
    process.set(
        active_root + offsets::base_part::__primitive,
        active_primitive,
    );
    process.set(
        dropped_root + offsets::base_part::__primitive,
        dropped_primitive,
    );
    process.set(
        active_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    process.set(
        dropped_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
        },
    );

    assert_eq!(
        read_pallet_state(Instance::new(&process, active), map),
        Some(PalletState::Available)
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, dropped), map),
        Some(PalletState::Dropped)
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, consumed), map),
        None
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, decorative), map),
        None
    );
}

#[test]
fn resolves_a_finite_descendant_when_the_entity_position_is_invalid() {
    let process = FakeProcess::default();
    let entity = 0x1000;
    let model = 0x2000;
    let part = 0x3000;
    let invalid_primitive = 0x4000;
    let part_primitive = 0x5000;
    let expected = crate::shared::shared_math::Vec3 {
        x: 12.0,
        y: 8.0,
        z: -4.0,
    };
    process.set(entity + offsets::base_part::__primitive, invalid_primitive);
    process.set(
        invalid_primitive + offsets::primitive::__position,
        crate::shared::shared_math::Vec3 {
            x: f32::NAN,
            y: f32::INFINITY,
            z: 0.0,
        },
    );
    process.set_child(entity, 0x6000, model);
    process.set_child(model, 0x7000, part);
    process.set_class(entity, 0x8000, 0x9000, "Folder");
    process.set_class(model, 0xa000, 0xb000, "Model");
    process.set_class(part, 0xc000, 0xd000, "Part");
    process.set(part + offsets::base_part::__primitive, part_primitive);
    process.set(part_primitive + offsets::primitive::__position, expected);

    assert_eq!(
        entity_position(Instance::new(&process, entity)),
        Some(expected)
    );
}

#[test]
fn reads_live_visual_part_geometry_for_world_outlines() {
    let process = FakeProcess::default();
    let entity = 0x1000;
    let part = 0x2000;
    let primitive = 0x3000;
    let position = crate::shared::shared_math::Vec3 {
        x: 12.0,
        y: 8.0,
        z: -4.0,
    };
    let rotation = crate::shared::shared_math::Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let size = crate::shared::shared_math::Vec3 {
        x: 4.0,
        y: 5.0,
        z: 6.0,
    };

    process.set_child(entity, 0x4000, part);
    process.set(part + offsets::instance::__parent, entity);
    process.set_class(entity, 0x8000, 0x8100, "Model");
    process.set_class(part, 0x5000, 0x6000, "MeshPart");
    process.set_name(part, 0x7000, "GeneratorBody");
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(primitive + offsets::primitive::__position, position);
    process.set(primitive + offsets::primitive::__rotation, rotation);
    process.set(primitive + offsets::primitive::__size, size);

    assert_eq!(
        entity_geometry(&process, Instance::new(&process, entity)).unwrap(),
        (
            vec![WorldPartGeometry {
                address: part,
                position,
                rotation,
                size,
                authored_scale: None,
                mesh_id: None,
                mesh: None,
            }],
            vec![part],
        )
    );
}

#[test]
fn generator_geometry_keeps_structural_meshes_and_ignores_support_parts() {
    let process = FakeProcess::default();
    let generator = 0x1000;
    let cable = 0x7000;
    let parts = [
        (0x2000, "RootPart", "Part"),
        (0x3000, "Machines", "MeshPart"),
        (0x4000, "CrankShaft.001", "MeshPart"),
        (0x5000, "PistonOutside", "MeshPart"),
        (0x6000, "Lamp1", "MeshPart"),
        (cable, "Cables", "MeshPart"),
        (0x8000, "GeneratorBody", "MeshPart"),
        (0x9000, "GeneratorPoint2", "Part"),
        (0xa000, "Gen Invis", "Part"),
        (0xb000, "HitBox", "Part"),
        (0xc000, "DefaultMaterialCable", "MeshPart"),
    ];
    let children = 0xd000;
    let cable_segment = 0x4_0000;
    let cable_children = 0x4_1000;

    process.set_children(
        generator,
        children,
        &parts.iter().map(|(part, _, _)| *part).collect::<Vec<_>>(),
    );
    process.set_children(cable, cable_children, &[cable_segment]);
    process.set_class(generator, 0xe000, 0xe100, "Model");
    for (index, (part, name, class)) in parts.into_iter().enumerate() {
        process.set(part + offsets::instance::__parent, generator);
        process.set_class(
            part,
            0x5_0000 + index * 0x1000,
            0x5_0100 + index * 0x1000,
            class,
        );
        process.set_name(part, 0x6_0000 + index * 0x1000, name);
        if matches!(
            name,
            "Machines" | "CrankShaft.001" | "PistonOutside" | "Lamp1" | "GeneratorBody"
        ) {
            let primitive = 0x7_0000 + index * 0x1000;
            process.set(part + offsets::base_part::__primitive, primitive);
            process.set(
                primitive + offsets::primitive::__position,
                Vec3 {
                    x: index as f32,
                    y: 3.0,
                    z: 4.0,
                },
            );
            process.set(
                primitive + offsets::primitive::__rotation,
                crate::shared::shared_math::Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
            );
            process.set(
                primitive + offsets::primitive::__size,
                Vec3 {
                    x: 4.0,
                    y: 5.0,
                    z: 6.0,
                },
            );
        }
    }
    process.set(cable_segment + offsets::instance::__parent, cable);
    process.set_class(cable_segment, 0x4_2000, 0x4_3000, "Part");
    process.set_name(cable_segment, 0x4_4000, "Segment");
    let segment_primitive = 0x4_5000;
    process.set(
        cable_segment + offsets::base_part::__primitive,
        segment_primitive,
    );
    process.set(
        segment_primitive + offsets::primitive::__position,
        Vec3 {
            x: 8.0,
            y: 5.0,
            z: 4.0,
        },
    );
    process.set(
        segment_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    process.set(
        segment_primitive + offsets::primitive::__size,
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 2.0,
        },
    );

    let (geometry, ignored) =
        generator_geometry(&process, Instance::new(&process, generator)).unwrap();

    assert_eq!(
        geometry.iter().map(|part| part.address).collect::<Vec<_>>(),
        [0x3000, 0x4000, 0x5000, 0x6000, 0x8000]
    );
    assert_eq!(
        ignored,
        [
            0x2000, 0x3000, 0x4000, 0x5000, 0x6000, 0x7000, 0x8000, 0x9000, 0xa000, 0xb000, 0xc000,
            0x4_0000,
        ]
    );
}

#[test]
fn standalone_mesh_part_keeps_its_own_exact_geometry() {
    let process = FakeProcess::default();
    let part = 0x2000;
    let primitive = 0x3000;
    let position = Vec3 {
        x: 4.0,
        y: 2.0,
        z: 8.0,
    };
    let rotation = crate::shared::shared_math::Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    let size = Vec3 {
        x: 6.0,
        y: 1.0,
        z: 3.0,
    };

    process.set_class(part, 0x5000, 0x6000, "MeshPart");
    process.set_name(part, 0x7000, "PalletModel");
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(part + offsets::base_part::__transparency, 0.0_f32);
    process.set(primitive + offsets::primitive::__position, position);
    process.set(primitive + offsets::primitive::__rotation, rotation);
    process.set(primitive + offsets::primitive::__size, size);

    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, part)).unwrap();

    assert_eq!(geometry.len(), 1);
    assert_eq!(geometry[0].address, part);
    assert_eq!(geometry[0].position, position);
    assert_eq!(geometry[0].size, size);
    assert_eq!(ignored, vec![part]);
}

#[test]
fn special_mesh_keeps_its_authored_scale_and_never_becomes_a_part_box() {
    let process = FakeProcess::default();
    let part = 0x20_000;
    let primitive = 0x30_000;
    let mesh = 0x40_000;
    let scale = Vec3 {
        x: 2.0,
        y: 3.0,
        z: 4.0,
    };

    process.set_class(part, 0x50_000, 0x51_000, "Part");
    process.set_class(mesh, 0x52_000, 0x53_000, "SpecialMesh");
    process.set_child(part, 0x60_000, mesh);
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(primitive + offsets::primitive::__position, Vec3::default());
    process.set(
        primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    process.set(
        primitive + offsets::primitive::__size,
        Vec3 {
            x: 20.0,
            y: 20.0,
            z: 20.0,
        },
    );
    process.set(part + offsets::base_part::__shape, 1_u8);
    process.set(mesh + offsets::special_mesh::__scale, scale);
    process.set_string(
        mesh + offsets::special_mesh::__mesh_id,
        0x70_000,
        "rbxassetid://12345",
    );

    let geometry = read_part_geometry(&process, Instance::new(&process, part), "Part").unwrap();

    assert_eq!(geometry.mesh_id, Some(12_345));
    assert_eq!(geometry.authored_scale, Some(scale));
    assert!(geometry.mesh.is_none());

    process.set(
        mesh + offsets::special_mesh::__mesh_id + offsets::misc::__string_length,
        0_u64,
    );
    let unresolved = read_part_geometry(&process, Instance::new(&process, part), "Part").unwrap();

    assert_eq!(unresolved.mesh_id, None);
    assert_eq!(unresolved.authored_scale, None);
    assert!(unresolved.mesh.is_none());
}

#[test]
fn mixed_models_keep_visible_native_parts_and_exact_mesh_parts() {
    let process = FakeProcess::default();
    let entity = 0x10000;
    let native = 0x20000;
    let mesh = 0x30000;
    let hidden = 0x40000;
    let listing = 0x50000;
    process.set_class(entity, entity + 0x1000, entity + 0x1100, "Model");
    process.set(entity + offsets::instance::__children_start, listing);
    process.set(listing, listing + 0x100);
    process.set(listing + offsets::instance::__children_end, listing + 0x130);
    for (index, (address, class)) in [(native, "Part"), (mesh, "MeshPart"), (hidden, "Part")]
        .into_iter()
        .enumerate()
    {
        process.set(listing + 0x100 + index * 0x10, address);
        process.set(address + offsets::instance::__parent, entity);
        process.set_class(address, address + 0x1000, address + 0x1100, class);
        process.set_name(address, address + 0x2000, "Body");
        process.set(address + offsets::base_part::__primitive, address + 0x3000);
        process.set(
            address + offsets::base_part::__transparency,
            if address == hidden { 1.0_f32 } else { 0.0 },
        );
        process.set(address + offsets::base_part::__shape, 2_u8);
        process.set(
            address + 0x3000 + offsets::primitive::__position,
            Vec3::default(),
        );
        process.set(
            address + 0x3000 + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        );
        process.set(
            address + 0x3000 + offsets::primitive::__size,
            Vec3 {
                x: 4.0,
                y: 2.0,
                z: 2.0,
            },
        );
    }
    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, entity)).unwrap();
    assert_eq!(geometry.len(), 2);
    let cylinder = geometry.iter().find(|part| part.address == native).unwrap();
    assert!(cylinder.mesh_id.is_none());
    assert!(cylinder.mesh.as_ref().unwrap().render_vertices.len() > 8);
    assert!(geometry.iter().any(|part| part.address == mesh));
    assert_eq!(ignored, vec![native, mesh, hidden]);
}

#[test]
fn geometry_omits_helper_transparent_and_detached_parts_from_the_outline() {
    let process = FakeProcess::default();
    let entity = 0x10000;
    let visible = 0x20000;
    let helper = 0x30000;
    let transparent = 0x40000;
    let detached = 0x50000;
    process.set_children(entity, 0x60000, &[visible, helper, transparent, detached]);
    process.set_class(entity, 0x70000, 0x70100, "Model");
    for (index, (part, class, name, parent, alpha)) in [
        (visible, "Part", "Body", entity, 0.0_f32),
        (helper, "MeshPart", "InteractionHitbox", entity, 0.0_f32),
        (transparent, "Part", "GlassHelper", entity, 0.9995_f32),
        (detached, "Part", "Body", 0xdead, 0.0_f32),
    ]
    .into_iter()
    .enumerate()
    {
        process.set_class(
            part,
            0x71000 + index * 0x1000,
            0x71100 + index * 0x1000,
            class,
        );
        process.set_name(part, 0x91000 + index * 0x1000, name);
        process.set(part + offsets::instance::__parent, parent);
        process.set(part + offsets::base_part::__transparency, alpha);
    }
    let primitive = 0x80000;
    process.set(visible + offsets::base_part::__primitive, primitive);
    process.set(visible + offsets::base_part::__shape, 1_u8);
    process.set(primitive + offsets::primitive::__position, Vec3::default());
    process.set(
        primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    process.set(
        primitive + offsets::primitive::__size,
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 2.0,
        },
    );

    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, entity)).unwrap();

    assert_eq!(
        geometry.iter().map(|part| part.address).collect::<Vec<_>>(),
        vec![visible]
    );
    assert_eq!(ignored, vec![visible, helper, transparent]);
}

#[test]
fn repeated_native_world_parts_reuse_the_same_topology() {
    let first = native_geometry(NativeShape::Wedge).unwrap();
    let second = native_geometry(NativeShape::Wedge).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(first.triangles.len(), 8);
    assert_eq!(first.vertices.len(), 6);
}

#[test]
fn reads_generator_progress_from_the_live_model_attribute() {
    let process = FakeProcess::default();
    let generator = 0x1000;
    process.set_number_attribute(
        generator,
        0x2000,
        0x3000,
        0x4000,
        0x5000,
        "RepairProgress",
        63.0,
    );

    assert_eq!(
        read_generator_progress(&process, Instance::new(&process, generator)),
        Some(GeneratorProgress {
            current: 63.0,
            maximum: 100.0,
        })
    );
}

#[test]
fn generator_progress_rejects_non_numeric_attribute_payloads() {
    for kind in ["bool", "string", "int64"] {
        let process = FakeProcess::default();
        let generator = 0x1000;
        let key = 0x5000;
        process.set_number_attribute(
            generator,
            0x2000,
            0x3000,
            0x4000,
            key,
            "RepairProgress",
            63.0,
        );
        process.set_bytes(key + 0x300, kind.as_bytes());
        process.set(
            key + 0x300 + offsets::misc::__string_length,
            kind.len() as u64,
        );
        assert!(read_generator_progress(&process, Instance::new(&process, generator)).is_none());
    }
}

fn progress_child(process: &FakeProcess, class: &str) -> (usize, usize) {
    let generator = 0x1000;
    let child = 0x2000;
    process.set_child(generator, 0x3000, child);
    process.set(child + offsets::instance::__parent, generator);
    process.set_name(child, 0x4000, "Progress");
    process.set_class(child, 0x5000, 0x6000, class);
    (generator, child)
}

#[test]
fn generator_number_values_use_their_value_field_not_stats_storage() {
    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "NumberValue");
    process.set(child + offsets::misc::__value, 63.25_f64);
    process.set(child + offsets::stats_item::__value, 12.0_f64);
    assert_eq!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
        Some(63.25)
    );
}

#[test]
fn generator_integer_values_are_not_reinterpreted_as_floats() {
    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "IntValue");
    process.set(child + offsets::misc::__value, 63_i64);
    process.set(child + offsets::stats_item::__value, 12.0_f64);
    assert_eq!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
        Some(63.0)
    );
}

#[test]
fn generator_stats_values_use_their_class_specific_storage() {
    for class in ["StatsItem", "IntValueInstance", "DoubleValueInstance"] {
        let process = FakeProcess::default();
        let (generator, child) = progress_child(&process, class);
        process.set(child + offsets::misc::__value, 12.0_f64);
        process.set(child + offsets::stats_item::__value, 63.0_f64);
        assert_eq!(
            read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
            Some(63.0)
        );
    }
}

#[test]
fn generator_progress_does_not_read_non_numeric_values_or_detached_children() {
    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "StringValue");
    process.set(child + offsets::misc::__value, 63.0_f64);
    process.set(child + offsets::stats_item::__value, 63.0_f64);
    let instance = Instance::new(&process, generator);
    assert!(read_progress_value(&process, instance, &["Progress"]).is_none());
    process.set_class(child, 0x5000, 0x6000, "NumberValue");
    process.set(child + offsets::instance::__parent, 0_usize);
    assert!(read_progress_value(&process, instance, &["Progress"]).is_none());
}

#[test]
fn invalid_generator_numbers_do_not_fall_back_to_a_different_float_layout() {
    for value in [f64::NAN, f64::INFINITY, -1.0, 100_001.0] {
        let process = FakeProcess::default();
        let (generator, child) = progress_child(&process, "NumberValue");
        process.set(child + offsets::misc::__value, value);
        process.set(child + offsets::stats_item::__value, 42.0_f64);
        assert!(
            read_progress_value(&process, Instance::new(&process, generator), &["Progress"])
                .is_none()
        );
    }
}

#[test]
fn generator_progress_rejects_duplicate_numeric_aliases() {
    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "NumberValue");
    process.set(child + offsets::misc::__value, 63.0_f64);
    let duplicate = 0x7000;
    process.set(0x3000 + offsets::instance::__children_end, 0x3120_usize);
    process.set(0x3110, duplicate);
    process.set(duplicate + offsets::instance::__parent, generator);
    process.set_name(duplicate, 0x8000, "Progress");
    process.set_class(duplicate, 0x9000, 0xa000, "NumberValue");
    process.set(duplicate + offsets::misc::__value, 20.0_f64);
    assert!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]).is_none()
    );
}

mod pallet_tests {
use super::*;

const __upright: crate::shared::shared_math::Mat3 = crate::shared::shared_math::Mat3 {
    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
};
const __dropped: crate::shared::shared_math::Mat3 = crate::shared::shared_math::Mat3 {
    data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
};

struct PalletFixture {
    process: FakeProcess,
    workspace: usize,
    map: usize,
    folder: usize,
    pallet: usize,
    anchor: usize,
    body: usize,
}

fn node(process: &FakeProcess, address: usize, parent: usize, name: &str, class: &str) {
    process.set_name(address, address + 0x1000, name);
    process.set_class(address, address + 0x2000, address + 0x2100, class);
    process.set(address + offsets::instance::__parent, parent);
}

fn children(process: &FakeProcess, address: usize, values: &[usize]) {
    let listing = address + 0x3000;
    process.set(address + offsets::instance::__children_start, listing);
    process.set(listing, listing + 0x100);
    process.set(
        listing + offsets::instance::__children_end,
        listing + 0x100 + values.len() * 0x10,
    );
    for (index, value) in values.iter().enumerate() {
        process.set(listing + 0x100 + index * 0x10, *value);
    }
}

fn part(process: &FakeProcess, address: usize, transparency: f32) {
    let primitive = address + 0x4000;
    process.set(address + offsets::base_part::__primitive, primitive);
    process.set(address + offsets::base_part::__transparency, transparency);
    process.set(address + offsets::base_part::__shape, 1_u8);
    process.set(
        primitive + offsets::primitive::__position,
        Vec3 {
            x: 12.0,
            y: 2.0,
            z: -8.0,
        },
    );
    process.set(primitive + offsets::primitive::__rotation, __upright);
    process.set(
        primitive + offsets::primitive::__size,
        Vec3 {
            x: 4.0,
            y: 5.0,
            z: 1.0,
        },
    );
}

fn fixture(mesh: bool, collection: bool, anchor_name: &str) -> PalletFixture {
    let process = FakeProcess::default();
    let (workspace, map, folder, pallet, anchor, body) =
        (0x10000, 0x20000, 0x30000, 0x40000, 0x50000, 0x60000);
    node(&process, workspace, 0, "Workspace", "Workspace");
    node(&process, map, workspace, "Map", "Model");
    node(&process, folder, map, "Pallets", "Folder");
    children(&process, workspace, &[map]);
    let parent = if collection { folder } else { map };
    children(&process, map, &[if collection { folder } else { pallet }]);
    if collection {
        children(&process, folder, &[pallet]);
    }
    node(
        &process,
        pallet,
        parent,
        if mesh { "PalletModel" } else { "Palletwrong" },
        if mesh { "MeshPart" } else { "Model" },
    );
    let anchor = if mesh {
        part(&process, pallet, 0.0);
        pallet
    } else {
        node(&process, anchor, pallet, anchor_name, "Part");
        node(&process, body, pallet, "Boards", "Part");
        part(&process, anchor, 1.0);
        part(&process, body, 0.0);
        children(&process, pallet, &[anchor, body]);
        anchor
    };
    PalletFixture {
        process,
        workspace,
        map,
        folder,
        pallet,
        anchor,
        body,
    }
}

#[test]
fn complete_scan_keeps_both_named_model_anchor_variants() {
    for name in ["HumanoidRootPart", "PrimaryPartPallet"] {
        let fixture = fixture(false, true, name);
        fixture
            .process
            .set(fixture.anchor + offsets::base_part::__transparency, 0.0_f32);
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
        assert_eq!(observations.len(), 1);
        let pallet = &observations[0];
        assert_eq!(pallet.address, fixture.pallet);
        assert_eq!(pallet.kind, WorldEntityKind::Pallet);
        assert_eq!(pallet.pallet_state, Some(PalletState::Available));
        assert_eq!(pallet.geometry.len(), 1);
        assert_eq!(pallet.geometry[0].address, fixture.body);
        assert!(pallet.occlusion_parts.contains(&fixture.anchor));
    }
}

#[test]
fn visible_pallet_points_stay_occlusion_only() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let point = 0x70000;
    node(
        &fixture.process,
        point,
        fixture.pallet,
        "PalletPoint",
        "Part",
    );
    part(&fixture.process, point, 0.0);
    children(
        &fixture.process,
        fixture.pallet,
        &[fixture.anchor, point, fixture.body],
    );

    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;

    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].geometry.len(), 1);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
    assert!(observations[0].occlusion_parts.contains(&point));
}

#[test]
fn pallet_actions_use_the_exact_anchor_instead_of_the_visual_center() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let interaction = Vec3 {
        x: 12.0,
        y: 2.0,
        z: -8.0,
    };
    fixture.process.set(
        fixture.body + 0x4000 + offsets::primitive::__position,
        Vec3 {
            x: 80.0,
            y: 2.0,
            z: -8.0,
        },
    );

    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;

    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].position, interaction);
}

#[test]
fn a_direct_map_pallet_requires_its_live_primary_anchor() {
    for name in ["HumanoidRootPart", "PrimaryPartPallet"] {
        let fixture = fixture(false, false, name);
        fixture.process.set(
            fixture.pallet + offsets::model::__primary_part,
            fixture.anchor,
        );
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].address, fixture.pallet);
        assert_eq!(observations[0].pallet_state, Some(PalletState::Available));
        assert_eq!(observations[0].geometry.len(), 1);
        assert_eq!(observations[0].geometry[0].address, fixture.body);
    }
}

#[test]
fn a_direct_map_pallet_cannot_borrow_an_unrelated_primary_part() {
    for primary in [0, 0x50000, 0x60000, 0x70000] {
        let fixture = fixture(false, false, "HumanoidRootPart");
        fixture
            .process
            .set(fixture.pallet + offsets::model::__primary_part, primary);
        if primary == fixture.anchor {
            fixture
                .process
                .set(fixture.anchor + offsets::instance::__parent, fixture.map);
        }
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
}

#[test]
fn a_primary_anchor_replaced_during_the_read_is_not_published() {
    struct ChangedPrimary<'a> {
        fixture: &'a PalletFixture,
    }
    impl ProcessIo for ChangedPrimary<'_> {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.fixture.process.read_bytes(address, buffer)?;
            if address == self.fixture.anchor + 0x4000 + offsets::primitive::__rotation {
                self.fixture.process.set(
                    self.fixture.pallet + offsets::model::__primary_part,
                    self.fixture.body,
                );
            }
            Ok(())
        }
    }
    let fixture = fixture(false, false, "HumanoidRootPart");
    fixture.process.set(
        fixture.pallet + offsets::model::__primary_part,
        fixture.anchor,
    );
    let process = ChangedPrimary { fixture: &fixture };
    assert!(
        scan_world(&process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty()
    );
}

#[test]
fn decorative_mesh_payload_does_not_exhaust_world_entity_discovery() {
    let fixture = fixture(false, true, "HumanoidRootPart");
    let decoration = 0x80000;
    node(
        &fixture.process,
        decoration,
        fixture.map,
        "Decoration",
        "Model",
    );
    let parts: Vec<_> = (0..4_096).map(|index| 0x100000 + index * 0x10000).collect();
    for address in &parts {
        node(&fixture.process, *address, decoration, "Boards", "Part");
    }
    children(&fixture.process, decoration, &parts);
    children(&fixture.process, fixture.map, &[decoration, fixture.folder]);

    let observation = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(observation.entities.len(), 1);
    assert_eq!(observation.entities[0].address, fixture.pallet);
    assert_eq!(
        observation.entities[0].pallet_state,
        Some(PalletState::Available)
    );
    assert!(observation.issues.is_empty());
}

#[test]
fn standalone_pallet_mesh_uses_its_own_native_geometry_once() {
    for collection in [false, true] {
        let fixture = fixture(true, collection, "unused");
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
        assert_eq!(observations.len(), 1);
        let pallet = &observations[0];
        assert_eq!(pallet.address, fixture.pallet);
        assert_eq!(pallet.pallet_state, Some(PalletState::Available));
        assert_eq!(pallet.geometry.len(), 1);
        assert_eq!(pallet.geometry[0].address, fixture.pallet);
        assert_eq!(
            pallet.geometry[0].size,
            Vec3 {
                x: 4.0,
                y: 5.0,
                z: 1.0
            }
        );
        assert!(
            pallet.geometry[0].mesh.is_none(),
            "unresolved mesh data must not become a box"
        );
        assert_eq!(pallet.occlusion_parts, [fixture.pallet]);
    }
}

#[test]
fn every_supported_anchor_reports_the_observed_drop_orientation() {
    for (mesh, name) in [
        (false, "HumanoidRootPart"),
        (false, "PrimaryPartPallet"),
        (true, "unused"),
    ] {
        let fixture = fixture(mesh, true, name);
        fixture.process.set(
            fixture.anchor + 0x4000 + offsets::primitive::__rotation,
            __dropped,
        );
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].pallet_state, Some(PalletState::Dropped));
    }
}

#[test]
fn a_pallet_mesh_inside_a_canonical_model_is_not_a_second_entity() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    node(
        &fixture.process,
        fixture.body,
        fixture.pallet,
        "PalletModel",
        "MeshPart",
    );
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
}

#[test]
fn a_nested_pallets_folder_does_not_duplicate_the_owning_pallet_model() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let nested = 0x70000;
    node(
        &fixture.process,
        nested,
        fixture.pallet,
        "Pallets",
        "Folder",
    );
    node(
        &fixture.process,
        fixture.body,
        nested,
        "PalletModel",
        "MeshPart",
    );
    children(&fixture.process, fixture.pallet, &[fixture.anchor, nested]);
    children(&fixture.process, nested, &[fixture.body]);
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
}

#[test]
fn a_pallet_reparented_outside_the_current_map_is_not_a_current_entity() {
    for mesh in [false, true] {
        let fixture = fixture(mesh, true, "HumanoidRootPart");
        fixture
            .process
            .set(fixture.folder + offsets::instance::__parent, 0_usize);
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
        fixture
            .process
            .set(fixture.folder + offsets::instance::__parent, fixture.folder);
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
}

#[test]
fn a_collection_moved_during_the_anchor_read_is_not_published() {
    struct MovingCollection {
        process: FakeProcess,
        rotation: usize,
        folder: usize,
    }
    impl ProcessIo for MovingCollection {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.process.read_bytes(address, buffer)?;
            if address == self.rotation {
                self.process
                    .set(self.folder + offsets::instance::__parent, 0_usize);
            }
            Ok(())
        }
    }
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let process = MovingCollection {
        process: fixture.process,
        rotation: fixture.anchor + 0x4000 + offsets::primitive::__rotation,
        folder: fixture.folder,
    };
    assert!(
        scan_world(&process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty()
    );
}

#[test]
fn alternate_schema_does_not_promote_decorations_or_wrong_classes() {
    for (mesh, name, class) in [
        (true, "PalletCrateV1(Y)", "MeshPart"),
        (true, "PalletModelDecoration", "MeshPart"),
        (true, "PalletModel", "Part"),
        (true, "Palletwrong", "MeshPart"),
        (false, "PalletModel", "Model"),
    ] {
        let fixture = fixture(mesh, true, "HumanoidRootPart");
        node(
            &fixture.process,
            fixture.pallet,
            fixture.folder,
            name,
            class,
        );
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
    let fixture = fixture(true, true, "unused");
    node(
        &fixture.process,
        fixture.folder,
        fixture.map,
        "Decorations",
        "Folder",
    );
    assert!(
        scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty()
    );
}

#[test]
fn duplicate_conflicting_or_reparented_anchors_are_not_available_pallets() {
    for mode in 0..3 {
        let fixture = fixture(false, true, "HumanoidRootPart");
        let other = 0x70000;
        node(
            &fixture.process,
            other,
            fixture.pallet,
            if mode == 0 {
                "HumanoidRootPart"
            } else {
                "PrimaryPartPallet"
            },
            "Part",
        );
        part(&fixture.process, other, 1.0);
        if mode == 1 {
            fixture
                .process
                .set(other + 0x4000 + offsets::primitive::__rotation, __dropped);
        } else if mode == 2 {
            fixture
                .process
                .set(other + offsets::instance::__parent, fixture.map);
        }
        children(
            &fixture.process,
            fixture.pallet,
            &[fixture.anchor, other, fixture.body],
        );
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
}

#[test]
fn consistent_named_anchors_do_not_duplicate_a_pallet() {
    let fixture = fixture(false, true, "HumanoidRootPart");
    let other = 0x70000;
    node(
        &fixture.process,
        other,
        fixture.pallet,
        "PrimaryPartPallet",
        "Part",
    );
    part(&fixture.process, other, 1.0);
    children(
        &fixture.process,
        fixture.pallet,
        &[fixture.anchor, other, fixture.body],
    );
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
}

#[test]
fn broken_anchor_rotation_or_class_does_not_masquerade_as_dropped() {
    for value in [0.0, f32::NAN, f32::INFINITY] {
        let fixture = fixture(false, true, "PrimaryPartPallet");
        fixture.process.set(
            fixture.anchor + 0x4000 + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 { data: [value; 9] },
        );
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
    let fixture = fixture(false, true, "PrimaryPartPallet");
    node(
        &fixture.process,
        fixture.anchor,
        fixture.pallet,
        "PrimaryPartPallet",
        "Folder",
    );
    assert!(
        scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty()
    );
}

#[test]
fn hidden_standalone_pallet_has_no_visible_geometry() {
    let fixture = fixture(true, false, "unused");
    fixture
        .process
        .set(fixture.pallet + offsets::base_part::__transparency, 1.0_f32);
    assert!(
        scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty()
    );
}

fn action_players(
    position: Vec3,
    now_ms: u64,
) -> (
    crate::services::players::PlayerSnapshot,
    crate::services::players::PlayerRosterSnapshot,
) {
    use crate::services::players::{
        PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    let local = PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
        character_address: 2,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(position),
        sequence: 1,
        updated_at_ms: now_ms,
        state_updated_at_ms: now_ms,
        ..Default::default()
    };
    let mut killer = PlayerSnapshot {
        key: PlayerKey {
            player_address: 3,
            generation: 1,
        },
        character_address: 4,
        team_name: Some("Killer".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(Vec3 {
            z: position.z + 3.0,
            ..position
        }),
        sequence: 1,
        updated_at_ms: now_ms,
        state_updated_at_ms: now_ms,
        ..Default::default()
    };
    killer
        .part_rotations
        .insert("HumanoidRootPart".into(), __upright);
    let roster = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: now_ms,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([killer]),
        error: None,
    };
    (local, roster)
}

#[test]
fn another_objects_geometry_failure_does_not_remove_an_actionable_pallet() {
    use crate::games::violence_district::__action_types::{Action, Target};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (generator, body) = (0x70000, 0x80000);
    node(
        &fixture.process,
        generator,
        fixture.map,
        "Generator",
        "Model",
    );
    node(&fixture.process, body, generator, "Body", "Part");
    children(&fixture.process, fixture.map, &[fixture.folder, generator]);
    children(&fixture.process, generator, &[body]);
    part(&fixture.process, body, 0.0);
    fixture
        .process
        .set(body + 0x4000 + offsets::primitive::__size, Vec3::default());
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 2);
    assert!(
        batch
            .issues
            .iter()
            .any(|issue| issue.contains("0x70000") && issue.contains("geometry"))
    );
    let broken = batch
        .entities
        .iter()
        .find(|entity| entity.address == generator)
        .unwrap();
    assert!(
        broken.geometry.is_empty(),
        "an incomplete model must not become a partial shape or box"
    );
    let position = batch
        .entities
        .iter()
        .find(|entity| entity.address == fixture.pallet)
        .unwrap()
        .position;
    let now_ms = batch.updated_at_ms;
    let mut service = crate::services::world::WorldService::default();
    service.commit_observation(batch, position, now_ms).unwrap();
    let world = service.snapshot();
    let pallet = world
        .entities
        .iter()
        .find(|entity| entity.key.address == fixture.pallet)
        .unwrap();
    let (local, roster) = action_players(position, now_ms);
    assert_eq!(
        Action::Pallet.target(
            &local,
            &roster,
            Some(&world),
            &crate::settings::ViolenceDistrictSettings::default(),
            now_ms,
            None
        ),
        Some(Target::World(pallet.key))
    );
}

#[test]
fn pallet_action_state_does_not_depend_on_its_render_geometry() {
    use crate::games::violence_district::__action_types::{Action, Target};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    fixture.process.set(
        fixture.body + 0x4000 + offsets::primitive::__size,
        Vec3::default(),
    );
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 1);
    assert_eq!(batch.entities[0].pallet_state, Some(PalletState::Available));
    assert!(batch.entities[0].geometry.is_empty());
    assert!(batch.issues.iter().any(|issue| issue.contains("0x40000")));
    let position = batch.entities[0].position;
    let now_ms = batch.updated_at_ms;
    let mut service = crate::services::world::WorldService::default();
    service.commit_observation(batch, position, now_ms).unwrap();
    let world = service.snapshot();
    let (local, roster) = action_players(position, now_ms);
    assert!(Action::Pallet.eligible(&local, now_ms));
    assert_eq!(
        Action::Pallet.target(
            &local,
            &roster,
            Some(&world),
            &crate::settings::ViolenceDistrictSettings::default(),
            now_ms,
            None
        ),
        Some(Target::World(world.entities[0].key))
    );

    fixture.process.set(
        fixture.anchor + 0x4000 + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [0.0; 9] },
    );
    assert!(
        scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities
            .is_empty(),
        "geometry recovery must not invent a valid pallet state"
    );
}

#[test]
fn missing_geometry_and_position_do_not_invent_a_world_origin_target() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (generator, body) = (0x70000, 0x80000);
    node(
        &fixture.process,
        generator,
        fixture.map,
        "Generator",
        "Model",
    );
    node(&fixture.process, body, generator, "Body", "Part");
    children(&fixture.process, fixture.map, &[fixture.folder, generator]);
    children(&fixture.process, generator, &[body]);
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 1);
    assert_eq!(batch.entities[0].address, fixture.pallet);
    assert!(batch.issues.iter().any(|issue| issue.contains("0x70000")));
}

#[test]
fn detached_map_reference_does_not_discard_valid_pallets() {
    let cyclic = fixture(false, true, "PrimaryPartPallet");
    children(&cyclic.process, cyclic.map, &[cyclic.folder, cyclic.map]);
    let batch = scan_world(&cyclic.process, cyclic.workspace).unwrap();
    assert_eq!(batch.entities.len(), 1);
    assert_eq!(batch.entities[0].address, cyclic.pallet);
    assert!(
        batch
            .issues
            .iter()
            .any(|issue| issue.contains("detached child omitted"))
    );
}

#[test]
fn replaced_map_cannot_publish_a_partial_current_world() {
    struct ChangedMap<'a> {
        fixture: &'a PalletFixture,
        changed: AtomicBool,
    }
    impl ProcessIo for ChangedMap<'_> {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.fixture.process.read_bytes(address, buffer)?;
            if address == self.fixture.body + 0x4000 + offsets::primitive::__size
                && !self.changed.swap(true, Ordering::AcqRel)
            {
                children(&self.fixture.process, self.fixture.workspace, &[]);
            }
            Ok(())
        }
    }
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let process = ChangedMap {
        fixture: &fixture,
        changed: AtomicBool::new(false),
    };
    let result = scan_world(&process, fixture.workspace);
    assert!(process.changed.load(Ordering::Acquire));
    assert!(
        result.is_err(),
        "a completed geometry read cannot validate a map that was replaced"
    );
}

#[test]
fn gate_and_hatch_reach_the_shared_3d_scene_and_expire_with_action_data() {
    use crate::games::violence_district::{__action_types::Action, world_overlay};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (gate, gate_body, hatch, hatch_body) = (0x70000, 0x80000, 0x90000, 0xa0000);
    children(&fixture.process, fixture.map, &[gate, hatch]);
    node(&fixture.process, gate, fixture.map, "ExitGate", "Model");
    node(&fixture.process, gate_body, gate, "Box", "Part");
    children(&fixture.process, gate, &[gate_body]);
    part(&fixture.process, gate_body, 0.0);
    fixture
        .process
        .set(gate_body + offsets::base_part::__shape, 2_u8);
    node(&fixture.process, hatch, fixture.map, "Hatch", "Model");
    node(&fixture.process, hatch_body, hatch, "Body", "Part");
    children(&fixture.process, hatch, &[hatch_body]);
    part(&fixture.process, hatch_body, 0.0);
    fixture
        .process
        .set(hatch_body + offsets::base_part::__shape, 2_u8);
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 2);
    assert!(batch.issues.is_empty());
    for entity in &batch.entities {
        assert_eq!(entity.geometry.len(), 1);
        let part = &entity.geometry[0];
        assert!(part.mesh_id.is_none());
        assert!(
            part.mesh.as_ref().unwrap().render_vertices.len() > 8,
            "use the native cylinder, not its bounds"
        );
        assert_eq!(entity.occlusion_parts, vec![part.address]);
    }
    let position = batch.entities[0].position;
    let now_ms = batch.updated_at_ms;
    let mut service = crate::services::world::WorldService::default();
    service.commit_observation(batch, position, now_ms).unwrap();
    let world = service.snapshot();
    let settings = crate::settings::ViolenceDistrictSettings {
        visuals: crate::settings::ViolenceDistrictVisualSettings {
            exit_gates: true,
            hatch: true,
            fade_by_distance: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut matrix = crate::shared::shared_math::Mat4::default();
    matrix.data[0] = 0.025;
    matrix.data[5] = 0.025;
    matrix.data[11] = 0.5;
    matrix.data[15] = 1.0;
    let bounds = crate::process::WindowBounds {
        width: 800,
        height: 600,
        ..Default::default()
    };
    let mut cache = world_overlay::SceneCache::default();
    for age in [0, 1_000] {
        let at_ms = now_ms + age;
        let (local, roster) = action_players(position, at_ms);
        assert!(Action::Gate.eligible(&local, at_ms));
        let scene = world_overlay::build_scene(
            &mut cache,
            &world,
            matrix,
            Arc::from([]),
            &settings.visuals,
            at_ms,
        )
        .unwrap();
        assert_eq!(
            scene
                .batches
                .iter()
                .map(|batch| batch.instances.len())
                .sum::<usize>(),
            2
        );
        assert!(
            !world_overlay::build_commands(&world, matrix, bounds, &settings.visuals, at_ms)
                .is_empty()
        );
        assert!(
            Action::Gate
                .target(&local, &roster, Some(&world), &settings, at_ms, None)
                .is_some()
        );
    }
    for age in [1_001, 30_000] {
        let at_ms = now_ms + age;
        let (local, roster) = action_players(position, at_ms);
        assert!(Action::Gate.eligible(&local, at_ms));
        assert!(
            world_overlay::build_scene(
                &mut cache,
                &world,
                matrix,
                Arc::from([]),
                &settings.visuals,
                at_ms
            )
            .is_none()
        );
        assert!(
            world_overlay::build_commands(&world, matrix, bounds, &settings.visuals, at_ms)
                .is_empty()
        );
        assert!(
            Action::Gate
                .target(&local, &roster, Some(&world), &settings, at_ms, None)
                .is_none()
        );
    }
}

#[test]
fn geometry_issue_reporting_is_bounded_without_dropping_other_objects() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let mut entities = vec![fixture.folder];
    for index in 0..32 {
        let generator = 0x100000 + index * 0x20000;
        let body = generator + 0x10000;
        node(
            &fixture.process,
            generator,
            fixture.map,
            "Generator",
            "Model",
        );
        node(&fixture.process, body, generator, "Body", "Part");
        children(&fixture.process, generator, &[body]);
        part(&fixture.process, body, 0.0);
        fixture
            .process
            .set(body + 0x4000 + offsets::primitive::__size, Vec3::default());
        entities.push(generator);
    }
    children(&fixture.process, fixture.map, &entities);
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 33);
    assert!(batch.issues.len() <= __max_world_issues + 1);
    assert!(batch.issues.last().unwrap().contains("omitted"));
    assert!(
        batch
            .entities
            .iter()
            .find(|entity| entity.address == fixture.pallet)
            .unwrap()
            .geometry[0]
            .mesh
            .is_some()
    );
}

#[test]
fn collecting_gate_geometry_uses_only_the_exact_lever_and_box() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (gate, exit_lever, main, box_part, wall) = (0x70000, 0x80000, 0x90000, 0xa0000, 0xb0000);
    children(&fixture.process, fixture.map, &[gate]);
    node(&fixture.process, gate, fixture.map, "Gate", "Model");
    children(&fixture.process, gate, &[exit_lever, box_part, wall]);
    node(&fixture.process, exit_lever, gate, "ExitLever", "Model");
    children(&fixture.process, exit_lever, &[main]);
    for (address, parent, name) in [
        (main, exit_lever, "Main"),
        (box_part, gate, "Box"),
        (wall, gate, "Wall"),
    ] {
        node(&fixture.process, address, parent, name, "Part");
        part(&fixture.process, address, 0.0);
    }
    let position = Vec3 {
        x: 12.0,
        y: 2.0,
        z: -8.0,
    };
    fixture.process.set(
        wall + 0x4000 + offsets::primitive::__position,
        Vec3 {
            x: 92.0,
            ..position
        },
    );
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 1);
    assert_eq!(batch.entities[0].geometry.len(), 2);
    let mut addresses = batch.entities[0]
        .geometry
        .iter()
        .map(|part| part.address)
        .collect::<Vec<_>>();
    addresses.sort_unstable();
    assert_eq!(addresses, [main, box_part]);
    assert_eq!(
        batch.entities[0].position, position,
        "the gate interaction anchor must stay on ExitLever.Main"
    );
}

}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_view_depth_uses_reversed_z() {
    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live depth probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live depth probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live depth probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live depth probe could not enumerate the data model")
        .expect("live depth probe found no Workspace");
    let render_engine: usize = process
        .read(process.module_base + offsets::visual_engine::__pointer)
        .expect("live depth probe could not read the render engine");
    let matrix: crate::shared::shared_math::Mat4 = process
        .read(render_engine + offsets::visual_engine::__view_matrix)
        .expect("live depth probe could not read the view matrix");
    let camera: usize = process
        .read(workspace.address + offsets::workspace::__current_camera)
        .expect("live depth probe could not read the current camera");
    let position: Vec3 = process
        .read(camera + offsets::camera::__position)
        .expect("live depth probe could not read the camera position");
    let rotation: crate::shared::shared_math::Mat3 = process
        .read(camera + offsets::camera::__rotation)
        .expect("live depth probe could not read the camera rotation");
    let forward = Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    };
    let point = |distance: f32| Vec3 {
        x: position.x + forward.x * distance,
        y: position.y + forward.y * distance,
        z: position.z + forward.z * distance,
    };
    let near = clip_depth(point(5.0), matrix).expect("near point did not project");
    let far = clip_depth(point(50.0), matrix).expect("far point did not project");

    assert!(
        near > far,
        "live projection must remain reversed-z: near={near}, far={far}"
    );
}

fn clip_depth(world: Vec3, matrix: crate::shared::shared_math::Mat4) -> Option<f32> {
    let z = world.x * matrix.data[8]
        + world.y * matrix.data[9]
        + world.z * matrix.data[10]
        + matrix.data[11];
    let w = world.x * matrix.data[12]
        + world.y * matrix.data[13]
        + world.z * matrix.data[14]
        + matrix.data[15];

    (z.is_finite() && w.is_finite() && w.abs() > f32::EPSILON).then_some(z / w)
}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_generator_progress_probe() {
    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let observations = scan_world(&process, workspace.address)
        .expect("live probe world scan failed")
        .entities;
    let generators = observations
        .iter()
        .filter(|observation| observation.kind == WorldEntityKind::Generator)
        .collect::<Vec<_>>();

    assert!(!generators.is_empty(), "live probe found no generator");
    assert!(
        generators
            .iter()
            .all(|generator| generator.generator_progress.is_some()),
        "a live generator has no repair percentage"
    );
}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_hook_mesh_probe() {
    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let mut observations = scan_world(&process, workspace.address)
        .expect("live probe world scan failed")
        .entities;
    observations.retain(|observation| observation.kind == WorldEntityKind::Hook);
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    meshes
        .wait_for_meshes(&mut observations, Duration::from_secs(30))
        .expect("live hook mesh loading failed");
    let mut observation = scan_world(&process, workspace.address)
        .expect("live hook rescan failed after mesh loading");
    observation
        .entities
        .retain(|entity| entity.kind == WorldEntityKind::Hook);
    meshes
        .refresh(&mut observation.entities)
        .expect("live hook mesh refresh failed");
    assert!(
        observation.fresh(crate::shared::time::unix_ms()),
        "live hook rescan is stale"
    );
    let hooks = observation
        .entities
        .iter()
        .filter(|observation| observation.kind == WorldEntityKind::Hook)
        .collect::<Vec<_>>();

    assert!(!hooks.is_empty(), "live probe found no hook");
    assert!(
        hooks.iter().all(|hook| !hook.geometry.is_empty()),
        "a live hook has no geometry"
    );
    assert!(
        hooks
            .iter()
            .all(|hook| hook.geometry.iter().all(|part| part.mesh.is_some())),
        "a live hook has unresolved visible geometry"
    );
}

#[test]
#[ignore = "requires an attached live Violence District round with a generator or pallet in view"]
fn live_world_mesh_probe() {
    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let mut observations = scan_world(&process, workspace.address)
        .expect("live probe world scan failed")
        .entities;
    observations.retain(|observation| {
        matches!(
            observation.kind,
            WorldEntityKind::Generator | WorldEntityKind::Pallet
        )
    });
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    let loaded = meshes.wait_for_meshes(&mut observations, Duration::from_secs(30));
    for kind in [WorldEntityKind::Generator, WorldEntityKind::Pallet] {
        let parts = observations
            .iter()
            .filter(|entity| entity.kind == kind)
            .flat_map(|entity| &entity.geometry)
            .collect::<Vec<_>>();
        let missing = parts
            .iter()
            .filter(|part| part.mesh.is_none())
            .filter_map(|part| part.mesh_id)
            .collect::<std::collections::BTreeSet<_>>();
        eprintln!(
            "live world meshes: kind={kind:?} parts={} resolved={} unresolved_ids={missing:?}",
            parts.len(),
            parts.iter().filter(|part| part.mesh.is_some()).count()
        );
    }
    loaded.expect("live generator/pallet mesh loading failed");
    let mut observation = scan_world(&process, workspace.address)
        .expect("live world rescan failed after mesh loading");
    observation.entities.retain(|entity| {
        matches!(
            entity.kind,
            WorldEntityKind::Generator | WorldEntityKind::Pallet
        )
    });
    meshes
        .refresh(&mut observation.entities)
        .expect("live world mesh refresh failed");

    let targets = observation
        .entities
        .iter()
        .filter(|observation| {
            matches!(
                observation.kind,
                WorldEntityKind::Generator | WorldEntityKind::Pallet
            )
        })
        .collect::<Vec<_>>();
    let resolved_parts = targets
        .iter()
        .flat_map(|observation| observation.geometry.iter())
        .filter_map(|part| part.mesh.as_ref())
        .collect::<Vec<_>>();
    let local_position = targets
        .first()
        .map(|target| target.position)
        .expect("live probe has no target position");

    assert!(
        !targets.is_empty(),
        "live probe found no generator or pallet"
    );
    assert!(
        targets
            .iter()
            .all(|observation| !observation.geometry.is_empty()
                && observation.geometry.iter().all(|part| part.mesh.is_some())),
        "a live generator or pallet has unresolved visible geometry"
    );
    assert!(
        resolved_parts
            .iter()
            .all(|mesh| !mesh.render_vertices.is_empty()
                && !mesh.render_indices.is_empty()
                && mesh.render_indices.len() % 3 == 0
                && mesh
                    .render_indices
                    .iter()
                    .all(|index| (*index as usize) < mesh.render_vertices.len())),
        "a resolved live mesh has no valid indexed render surface"
    );

    let now_ms = crate::shared::time::unix_ms();
    let mut service = crate::services::world::WorldService::default();

    service
        .commit_observation(observation, local_position, now_ms)
        .expect("live probe could not publish its world snapshot");
    let render_engine: usize = process
        .read(process.module_base + offsets::visual_engine::__pointer)
        .expect("live mesh probe could not read the render engine");
    let matrix: crate::shared::shared_math::Mat4 = process
        .read(render_engine + offsets::visual_engine::__view_matrix)
        .expect("live mesh probe could not read the current view matrix");
    let settings = crate::settings::ViolenceDistrictVisualSettings {
        generators: true,
        pallets: true,
        world_distance: false,
        generator_progress: false,
        ..Default::default()
    };
    let world = service.snapshot();
    let mut cache = crate::games::violence_district::world_overlay::SceneCache::default();
    let scene = crate::games::violence_district::world_overlay::build_scene(
        &mut cache,
        &world,
        matrix,
        Arc::from([]),
        &settings,
        crate::shared::time::unix_ms(),
    )
    .expect("no current live mesh reached the scene; keep a generator or pallet in view");

    // scene submission is not native pixel or occlusion acceptance.
    assert!(!scene.batches.is_empty());
    for batch in scene.batches.iter() {
        assert!(!batch.instances.is_empty());
        assert!(
            world
                .entities
                .iter()
                .flat_map(|entity| entity.geometry.iter())
                .filter_map(|part| part.mesh.as_ref())
                .any(|mesh| Arc::ptr_eq(&batch.vertices, &mesh.render_vertices)
                    && Arc::ptr_eq(&batch.indices, &mesh.render_indices)),
            "the native scene must reuse the decoded world surface, not HUD lines or bounds"
        );
    }
}

}

#[cfg(test)]
mod __model_export {
use super::*;
use std::fmt::Write;

#[test]
#[ignore = "reads the verified live VD target and exports its current model geometry"]
fn export_live_vd_models() {
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(
        crate::auth::AuthControl::default(),
    ))
    .expect("attach verified target");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .unwrap();
    let model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .unwrap();
    let data = Instance::new(&process, model);
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        let active = data
            .find_class("Players")
            .ok()
            .flatten()
            .and_then(|players| players.children().ok())
            .is_some_and(|players| {
                players.iter().any(|player| {
                    let team: usize = process
                        .read(player.address + offsets::player::__team)
                        .unwrap_or(0);
                    Instance::new(&process, team).name().ok().as_deref() == Some("Killer")
                        && player.model().ok().flatten().is_some()
                })
            });
        if active {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no current killer model within capture window"
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    let captured_at_ms = crate::shared::time::unix_ms();
    let workspace = data.find_class("Workspace").unwrap().unwrap();
    let scan = scan_world(&process, workspace.address).expect("scan VD map");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("work/vd_model_capture");
    std::fs::create_dir_all(&root).unwrap();
    let mut receipt = Vec::new();
    let mut entities = Vec::new();
    let mut ids = Vec::new();
    for (id, kind) in [
        ("generator", WorldEntityKind::Generator),
        ("pallet", WorldEntityKind::Pallet),
        ("hook", WorldEntityKind::Hook),
        ("exit_gate", WorldEntityKind::ExitGate),
        ("window", WorldEntityKind::Window),
    ] {
        if let Some(entity) = scan
            .entities
            .iter()
            .find(|entity| entity.kind == kind && !entity.geometry.is_empty())
        {
            entities.push(entity.clone());
            ids.push(id.to_string());
        }
    }
    if let Some(players) = data.find_class("Players").unwrap() {
        for player in players.children().unwrap() {
            let Some(character) = player.model().unwrap_or(None) else {
                continue;
            };
            let team: usize = process
                .read(player.address + offsets::player::__team)
                .unwrap_or(0);
            let team_name = Instance::new(&process, team).name().unwrap_or_default();
            let attributes = character.typed_attributes().ok().flatten();
            eprintln!(
                "actor {:?} team={team_name:?} attributes={attributes:?}",
                player.name()
            );
            let id = if team_name == "Killer" {
                "killer"
            } else if team_name == "Survivors" {
                "survivor"
            } else {
                continue;
            };
            if ids.iter().any(|candidate| candidate == id) {
                continue;
            }
            let (geometry, occlusion_parts) = match actor_geometry(&process, character) {
                Ok(geometry) => geometry,
                Err(error) => {
                    eprintln!("{id} geometry: {error}");
                    continue;
                }
            };
            if geometry.is_empty() {
                continue;
            }
            ids.push(id.to_string());
            entities.push(WorldEntityObservation {
                address: character.address,
                kind: WorldEntityKind::Hook,
                name: id.to_string(),
                position: entity_position(character).unwrap_or_default(),
                geometry,
                occlusion_parts,
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            });
        }
    }
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    if let Err(error) = meshes.wait_for_meshes(&mut entities, Duration::from_secs(45)) {
        eprintln!("mesh capture: {error}");
    }
    let mut failures = WorldObservation::default();
    meshes.record_issues(&mut failures);
    eprintln!("mesh issues: {:?}", failures.issues);
    for (id, entity) in ids.iter().zip(&entities) {
        let unresolved = entity
            .geometry
            .iter()
            .filter(|part| part.mesh.is_none())
            .count();
        for part in entity.geometry.iter().filter(|part| part.mesh.is_none()) {
            let instance = Instance::new(&process, part.address);
            eprintln!(
                "{id} missing {:?} {:?} mesh={:?}",
                instance.name(),
                instance.class(),
                part.mesh_id
            );
        }
        let mut text = String::new();
        let mut vertices = 0usize;
        let mut triangles = 0usize;
        for (index, part) in entity.geometry.iter().enumerate() {
            let Some(mesh) = part.mesh.as_ref() else {
                continue;
            };
            let Some(model) =
                super::super::world_overlay::mesh_model(part, mesh.center, mesh.extent)
            else {
                continue;
            };
            let name = Instance::new(&process, part.address)
                .name()
                .unwrap_or_else(|_| format!("part_{index}"));
            writeln!(text, "o {}", name.replace(['\n', '\r'], "_")).unwrap();
            let m = model.data;
            for vertex in mesh.render_vertices.iter() {
                let [x, y, z] = vertex.position;
                let point = [
                    m[0] * x + m[1] * y + m[2] * z + m[3],
                    m[4] * x + m[5] * y + m[6] * z + m[7],
                    m[8] * x + m[9] * y + m[10] * z + m[11],
                ];
                assert!(point.iter().all(|value| value.is_finite()));
                writeln!(text, "v {:.6} {:.6} {:.6}", point[0], point[1], point[2]).unwrap();
                let [nx, ny, nz] = vertex.normal;
                let sx = m[0] * m[0] + m[4] * m[4] + m[8] * m[8];
                let sy = m[1] * m[1] + m[5] * m[5] + m[9] * m[9];
                let sz = m[2] * m[2] + m[6] * m[6] + m[10] * m[10];
                let normal = [
                    m[0] * nx / sx + m[1] * ny / sy + m[2] * nz / sz,
                    m[4] * nx / sx + m[5] * ny / sy + m[6] * nz / sz,
                    m[8] * nx / sx + m[9] * ny / sy + m[10] * nz / sz,
                ];
                let length = normal.iter().map(|value| value * value).sum::<f32>().sqrt();
                assert!(length.is_finite() && length > 0.00001);
                writeln!(
                    text,
                    "vn {:.6} {:.6} {:.6}",
                    normal[0] / length,
                    normal[1] / length,
                    normal[2] / length
                )
                .unwrap();
            }
            for face in mesh.render_indices.chunks_exact(3) {
                assert!(
                    face.iter()
                        .all(|index| (*index as usize) < mesh.render_vertices.len())
                );
                let a = vertices + face[0] as usize + 1;
                let b = vertices + face[1] as usize + 1;
                let c = vertices + face[2] as usize + 1;
                writeln!(text, "f {a}//{a} {b}//{b} {c}//{c}").unwrap();
                triangles += 1;
            }
            vertices += mesh.render_vertices.len();
        }
        receipt.push(serde_json::json!({"id": id, "source_name": entity.name, "parts": entity.geometry.len(), "unresolved_parts": unresolved, "vertices": vertices, "triangles": triangles}));
        if unresolved == 0 && triangles > 0 {
            std::fs::write(root.join(format!("{id}.obj")), text).unwrap();
            let record = serde_json::json!({"captured_at_ms": captured_at_ms, "model": receipt.last().unwrap(), "surface": "untextured native and cached mesh geometry"});
            std::fs::write(
                root.join(format!("{id}.manifest.json")),
                serde_json::to_vec_pretty(&record).unwrap(),
            )
            .unwrap();
        }
    }
    let manifest = serde_json::json!({"captured_at_ms": captured_at_ms, "source": "verified live Violence District target", "surface": "untextured native and cached mesh geometry", "models": receipt, "scan_issues": scan.issues});
    std::fs::write(
        root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    eprintln!("{manifest}");
    assert!(
        ["killer", "survivor"]
            .iter()
            .all(|id| receipt.iter().any(|record| record["id"] == *id
                && record["unresolved_parts"] == 0
                && record["triangles"].as_u64().is_some_and(|count| count > 0))),
        "current role models are incomplete"
    );
}

fn actor_geometry(
    process: &TargetProcess,
    character: Instance<'_>,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {
    let mut geometry = Vec::new();
    for (part, _) in character
        .descendants_complete(8_192, 16)
        .map_err(|error| error.to_string())?
    {
        let class = part.class().map_err(|error| error.to_string())?;
        if !is_base_part_class(&class) {
            continue;
        }
        let transparency: f32 = process
            .read(part.address + offsets::base_part::__transparency)
            .map_err(|error| error.to_string())?;
        if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
            return Err("invalid actor transparency".into());
        }
        if transparency >= 0.999 || part.name().ok().as_deref() == Some("HumanoidRootPart") {
            continue;
        }
        let mut shape = read_part_geometry(process, part, &class)
            .ok_or("actor geometry changed during capture")?;
        if shape.mesh.is_none() && shape.mesh_id.is_none() {
            if let Some(mesh) = part.find_class("SpecialMesh").ok().flatten() {
                let mut uri =
                    crate::sdk::read_string(process, mesh.address + offsets::special_mesh::__mesh_id)
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                if uri.is_empty()
                    && part.name().ok().as_deref() == Some("Head")
                    && std::path::Path::new(&process.executable_path)
                        .parent()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                        == Some("version-e7d81637d42c4b23")
                    && process.read::<u32>(mesh.address + 0x148).ok() == Some(0)
                {
                    // this capture verified head=0 against five file meshes=5 at 0x148.
                    uri = "rbxasset://avatar/heads/head.mesh".into();
                }
                eprintln!("builtin candidate {:?}: {uri:?}", part.name());
                if let Some(relative) = uri.strip_prefix("rbxasset://") {
                    let relative = std::path::Path::new(relative);
                    if relative
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
                    {
                        let path = std::path::Path::new(&process.executable_path)
                            .parent()
                            .unwrap()
                            .join("content")
                            .join(relative);
                        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                        let asset =
                            crate::games::universal::engine::scene::assets::mesh::parse_mesh(
                                &bytes,
                            )?;
                        shape.mesh = Some(Arc::new(build_mesh_geometry(asset)?));
                        shape.authored_scale = process
                            .read(mesh.address + offsets::special_mesh::__scale)
                            .ok();
                    }
                }
            }
        }
        geometry.push(shape);
        if geometry.len() > 512 {
            return Err("actor has more than 512 visible parts".into());
        }
    }
    Ok((geometry, Vec::new()))
}

}

}

mod world_overlay {
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use super::__visibility::{distance_opacity, fade_commands};
use crate::games::esp::point_on_screen;
use crate::process::WindowBounds;
use crate::services::world::{
    PalletState, WorldEntityKind, WorldEntitySnapshot, WorldPartGeometry, WorldSnapshot,
};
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
    let paused = if activity.paused == Some(true) { " · paused" } else { "" };
    Some(format!("{} repairing · {} kicks{trend}{paused}", count(activity.repairing), count(activity.kicks)))

}
}
use activity::generator_activity;

pub(in crate::games::violence_district) fn generator_activity_text(
    entity: &WorldEntitySnapshot,
) -> Option<String> {

    generator_activity(entity)

}

pub(in crate::games::violence_district) fn generator_name(
    entity: &WorldEntitySnapshot,
) -> String {

    entity.generator_activity.number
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
            min: Vec2 {
                x: center.x - half_width,
                y: center.y - half_height,
            },
            max: Vec2 {
                x: center.x + half_width,
                y: center.y + half_height,
            },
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

pub(super) fn text_label_bounds(
    position: Vec2,
    text: &str,
    size: f32,
    centered: bool,
) -> Option<LabelBounds> {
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
    let anchor = Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: minimum.y,
    };
    let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
    let progress_size = label_size * 1.3;
    let chevron_y = anchor.y - 12.0;
    let label_y = chevron_y - label_size * 1.2 - 5.0;
    let mut bounds = text_label_bounds(
        Vec2 {
            x: anchor.x,
            y: label_y,
        },
        &generator_name(entity),
        label_size,
        true,
    )?;
    bounds.min.y = bounds.min.y.min(chevron_y - 2.0);
    bounds.max.y = bounds.max.y.max(chevron_y + 6.0);

    if settings.generator_progress
        && let Some(activity) = generator_activity(entity)
        && let Some(activity_bounds) = text_label_bounds(
            Vec2 { x: anchor.x, y: label_y - label_size - 3.0 },
            &activity,
            label_size,
            true,
        )
    {
        bounds.min.x = bounds.min.x.min(activity_bounds.min.x);
        bounds.max.x = bounds.max.x.max(activity_bounds.max.x);
        bounds.min.y = bounds.min.y.min(activity_bounds.min.y);
    }

    let progress = settings.generator_progress.then(|| {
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
        let progress_bounds =
            text_label_bounds(progress_position, &progress_label, progress_size, true)?;

        bounds.min.x = bounds.min.x.min(rail_left - 2.0).min(progress_bounds.min.x);
        bounds.max.x = bounds
            .max
            .x
            .max(rail_left + rail_width + 2.0)
            .max(progress_bounds.max.x);
        bounds.min.y = bounds.min.y.min(rail_top - 2.0).min(progress_bounds.min.y);
        bounds.max.y = bounds
            .max
            .y
            .max(rail_bottom + 2.0)
            .max(progress_bounds.max.y);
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
        text_label_bounds(
            Vec2 {
                x: anchor.x,
                y: anchor.y - 8.0,
            },
            &text,
            settings.text_size,
            true,
        )
    })?
}

pub(super) fn hook_marker_bounds(
    anchor: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
) -> Option<LabelBounds> {
    let center = Vec2 {
        x: anchor.x,
        y: anchor.y - 46.0,
    };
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
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min),
    };
    let maximum = Vec2 {
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max),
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
    Some(LabelBounds {
        min: arrow_min,
        max: arrow_max,
    })
}

fn window_points(
    part: &WorldPartGeometry,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<[Vec2; 4]> {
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
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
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
    let projected = world_points
        .map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32));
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
    let progress = settings.generator_progress.then(|| {
        entity
            .generator_progress
            .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
    });
    let progress = progress.flatten();
    let anchor = Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: minimum.y,
    };
    let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
    let progress_size = label_size * 1.3;
    let chevron_y = anchor.y - 12.0;
    let label_y = chevron_y - label_size * 1.2 - 5.0;

    push_text_with_outline(
        commands,
        Vec2 {
            x: anchor.x,
            y: label_y,
        },
        generator_name(entity),
        color,
        true,
        label_size,
        settings.text_outline,
    );
    if settings.generator_progress && let Some(activity) = generator_activity(entity) {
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
            min: Vec2 {
                x: rail_left,
                y: rail_top,
            },
            max: Vec2 {
                x: rail_left + rail_width,
                y: rail_bottom,
            },
            radius: rail_width * 0.35,
            color: [7, 11, 16, (f32::from(color[3]) * 0.58).round() as u8],
        });
        if fill_top < rail_bottom {
            commands.push(DrawCommand::FilledRoundedRect {
                min: Vec2 {
                    x: rail_left,
                    y: fill_top,
                },
                max: Vec2 {
                    x: rail_left + rail_width,
                    y: rail_bottom,
                },
                radius: rail_width * 0.35,
                color,
            });
        }
        commands.push(DrawCommand::Rect {
            min: Vec2 {
                x: rail_left,
                y: rail_top,
            },
            max: Vec2 {
                x: rail_left + rail_width,
                y: rail_bottom,
            },
            color,
            thickness: 1.0,
        });
    }
    let color = generator_color(color);

    commands.extend([
        DrawCommand::Line {
            start: Vec2 {
                x: anchor.x - 5.0,
                y: chevron_y,
            },
            end: Vec2 {
                x: anchor.x,
                y: chevron_y + 4.0,
            },
            color,
            thickness: 1.5,
        },
        DrawCommand::Line {
            start: Vec2 {
                x: anchor.x,
                y: chevron_y + 4.0,
            },
            end: Vec2 {
                x: anchor.x + 5.0,
                y: chevron_y,
            },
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
        Vec2 {
            x: anchor.x,
            y: anchor.y - 8.0,
        },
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
    let center = Vec2 {
        x: anchor.x,
        y: anchor.y - 46.0,
    };
    let icon = icons::hook(center, 11.5);

    commands.push(DrawCommand::Circle {
        center,
        radius: 11.0,
        color,
        thickness: 1.7,
    });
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
            Vec2 {
                x: center.x,
                y: center.y + 32.0,
            },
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
        if distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        ) <= 0.0
        {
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
    if clip.iter().flatten().any(|value| !value.is_finite())
        || !clip.iter().any(|point| point[3] > 0.1)
    {
        return false;
    }
    // behind-camera corners still constrain edges that cross the view.
    let outside = |axis: usize, side: f32| {
        clip.iter()
            .all(|point| point[axis] * side > point[3] * (1.0 + __world_view_margin))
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

    let mut minimum = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut maximum = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    let mut projected = false;

    for part in parts {
        let Some(corners) = part_world_corners(part) else {
            continue;
        };

        for world in corners {
            let Some(point) =
                world_to_screen(world, matrix, bounds.width as f32, bounds.height as f32)
            else {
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
    if [extent.x, extent.y, extent.z]
        .into_iter()
        .any(|value| !value.is_finite() || value.abs() < 0.0001)
    {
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
    let row_0 = [
        rotation[0] * scale.x,
        rotation[1] * scale.y,
        rotation[2] * scale.z,
    ];
    let row_1 = [
        rotation[3] * scale.x,
        rotation[4] * scale.y,
        rotation[5] * scale.z,
    ];
    let row_2 = [
        rotation[6] * scale.x,
        rotation[7] * scale.y,
        rotation[8] * scale.z,
    ];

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
    let Some(points) = entity
        .geometry
        .first()
        .and_then(|part| window_points(part, matrix, bounds))
    else {
        return;
    };
    draw_window_arrow(commands, points, color);
}

pub(super) fn window_points(
    part: &WorldPartGeometry,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<[Vec2; 4]> {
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
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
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
    let projected = world_points
        .map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32));

    Some([projected[0]?, projected[1]?, projected[2]?, projected[3]?])
}

pub(super) fn window_model(part: &WorldPartGeometry, scale: f32) -> Option<Mat4> {
    let sizes = [part.size.x, part.size.y, part.size.z];

    if sizes
        .into_iter()
        .any(|size| !size.is_finite() || size <= 0.0)
    {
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
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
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
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min),
    };
    let maximum = Vec2 {
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max),
    };
    let width = maximum.x - minimum.x;
    let height = maximum.y - minimum.y;

    if !width.is_finite() || !height.is_finite() || width < 10.0 || height < 18.0 {
        return;
    }
    let center_x = (minimum.x + maximum.x) * 0.5;
    let tip = Vec2 {
        x: center_x,
        y: minimum.y + height * 0.55,
    };
    let shoulder_y = minimum.y + height * 0.68;
    let bottom_y = minimum.y + height * 0.92;
    let half_head = (width * 0.15).min(height * 0.095);
    let core = width.min(height).mul_add(0.012, 0.0).clamp(1.35, 3.2);

    for (alpha, thickness) in [(0.12, core * 4.8), (0.34, core * 2.8), (1.0, core)] {
        let mut layer = color;

        layer[3] = ((layer[3] as f32) * alpha).round() as u8;
        commands.extend([
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x,
                    y: bottom_y,
                },
                end: tip,
                color: layer,
                thickness,
            },
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x - half_head,
                    y: shoulder_y,
                },
                end: tip,
                color: layer,
                thickness,
            },
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x + half_head,
                    y: shoulder_y,
                },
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

pub(super) fn window_frame_mesh() -> &'static (Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>)
{
    static __mesh: OnceLock<(Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>)> =
        OnceLock::new();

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
                [
                    [-outer, inner, z],
                    [outer, inner, z],
                    [outer, outer, z],
                    [-outer, outer, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [-outer, -outer, z],
                    [outer, -outer, z],
                    [outer, -inner, z],
                    [-outer, -inner, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [-outer, -inner, z],
                    [-inner, -inner, z],
                    [-inner, inner, z],
                    [-outer, inner, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [inner, -inner, z],
                    [outer, -inner, z],
                    [outer, inner, z],
                    [inner, inner, z],
                ],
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
    generator_label_bounds, hook_marker_bounds, pallet_label_bounds, text_label_bounds,
    window_label_bounds,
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
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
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
            let Some(center) = world_to_screen(
                entity.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            ) else {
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
                    Vec2 {
                        x: (minimum.x + maximum.x) * 0.5,
                        y: minimum.y,
                    },
                    entity,
                    settings,
                    color,
                ),
                WorldEntityKind::Hook => draw_hook_marker(
                    &mut commands,
                    Vec2 {
                        x: (minimum.x + maximum.x) * 0.5,
                        y: minimum.y,
                    },
                    entity,
                    settings,
                    color,
                ),
                _ => {}
            }
            fade_commands(&mut commands[start..], fade);
            continue;
        }

        let Some(position) = world_to_screen(
            entity.position,
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        ) else {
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
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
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
            let Some(center) = world_to_screen(
                entity.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            ) else {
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
            let Some(position) = world_to_screen(
                entity.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            ) else {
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
    pub(super) view: super::__esp_presets::View,
    cached_view: super::__esp_presets::View,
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
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
        if fade <= 0.0 {
            continue;
        }
        let outline_color = with_alpha(
            parse_color(color),
            (f32::from(opacity(settings.esp_opacity)) * fade * cache.view.world_opacity(entity))
                .round() as u8,
        );

        if entity.kind == WorldEntityKind::Window {
            let Some(part) = entity
                .geometry
                .first()
                .filter(|part| part_intersects_view(part, matrix))
            else {
                continue;
            };
            let (vertices, indices) = window_frame_mesh();
            let batch = batches
                .entry(__window_frame_batch_key)
                .or_insert_with(|| BatchBuilder {
                    vertices: Arc::clone(vertices),
                    indices: Arc::clone(indices),
                    instances: Vec::new(),
                });

            for (scale, outline_alpha, fill_alpha) in
                [(1.035, 0.14, 0.0), (1.018, 0.32, 0.0), (1.0, 1.0, 0.12)]
            {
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
                batch.instances.push(WorldMeshInstance {
                    model,
                    fill_color,
                    outline_color: layer_color,
                });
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

            batch.instances.push(WorldMeshInstance {
                model,
                fill_color,
                outline_color,
            });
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

pub(super) fn compact_anchor(
    entity: &WorldEntitySnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<Vec2> {
    geometry_bounds(&entity.geometry, matrix, bounds).map(|(min, max)| Vec2 {
        x: (min.x + max.x) * 0.5,
        y: min.y - 20.0,
    })
}

#[cfg(test)]
mod exact_geometry_tests {
use super::*;
use crate::services::world::{WorldEntityKey, WorldMeshGeometry, WorldMeshTriangle};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::Mat3;

fn entity(mesh: Option<Arc<WorldMeshGeometry>>) -> WorldEntitySnapshot {
    WorldEntitySnapshot {
        key: WorldEntityKey {
            address: 1,
            generation: 1,
        },
        kind: WorldEntityKind::Hook,
        name: "Hook".to_string(),
        position: Vec3::default(),
        distance: 1.0,
        geometry: Arc::from([WorldPartGeometry {
            address: 2,
            position: Vec3::default(),
            rotation: Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            size: Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            authored_scale: None,
            mesh_id: Some(42),
            mesh,
        }]),
        occlusion_parts: Arc::from([]),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: None,
    }
}

fn triangle() -> Arc<WorldMeshGeometry> {
    Arc::new(WorldMeshGeometry {
        vertices: Arc::from([
            Vec3::default(),
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ]),
        triangles: Arc::from([WorldMeshTriangle {
            vertices: [0, 1, 2],
        }]),
        edges: Arc::from([]),
        render_vertices: Arc::from([
            MeshVertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
        ]),
        render_indices: Arc::from([0, 1, 2]),
        center: Vec3::default(),
        extent: Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    })
}

#[test]
fn gate_label_survives_a_crowded_world_without_a_loaded_gate_mesh() {
    let mut entities = Vec::new();
    for index in 0..6 {
        let mut generator = entity(Some(triangle()));
        generator.kind = WorldEntityKind::Generator;
        generator.key.address = index + 1;
        generator.position.x = -0.9 + index as f32 * 0.27;
        generator.distance = index as f32 + 1.0;
        let part = &mut Arc::make_mut(&mut generator.geometry)[0];
        part.position = generator.position;
        part.size = Vec3 {
            x: 0.05,
            y: 0.05,
            z: 0.05,
        };
        entities.push(generator);
    }
    let mut gate = entity(None);
    gate.key.address = 20;
    gate.kind = WorldEntityKind::ExitGate;
    gate.position.x = 0.85;
    gate.distance = 200.0;
    entities.push(gate);
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from(entities),
    };
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    let settings = ViolenceDistrictVisualSettings {
        generators: true,
        exit_gates: true,
        world_distance: false,
        ..Default::default()
    };
    let bounds = WindowBounds {
        width: 3_000,
        height: 1_000,
        ..Default::default()
    };
    assert!(select_world_labels(&world, matrix, bounds, &settings)[6]);
    assert!(build_commands(&world, matrix, bounds, &settings, 1_000).iter().any(|command| matches!(command, DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == "Exit Gate"))));
}

#[test]
fn world_scene_refreshes_focus_opacity_without_a_new_world_snapshot() {
    use super::super::__esp_presets::{Target, View};
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([entity(Some(triangle()))]),
    };
    let settings = ViolenceDistrictVisualSettings {
        hooks: true,
        esp_preset: crate::settings::ViolenceDistrictEspPreset::Focus,
        ..Default::default()
    };
    let mut cache = SceneCache::default();
    cache.view = View {
        preset: settings.esp_preset,
        focus: None,
    };
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    let faded = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000).unwrap();
    cache.view.focus = Some(Target::World(world.entities[0].key));
    let focused = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000).unwrap();
    assert_ne!(faded.generation, focused.generation);
    assert!(
        focused.batches[0].instances[0].outline_color[3]
            > faded.batches[0].instances[0].outline_color[3]
    );
}

#[test]
fn occluded_fill_toggle_preserves_every_world_outline_and_refreshes_cached_colors() {
    for kind in [
        WorldEntityKind::Generator,
        WorldEntityKind::Pallet,
        WorldEntityKind::Window,
        WorldEntityKind::ExitGate,
        WorldEntityKind::Hook,
        WorldEntityKind::Hatch,
    ] {
        let mut target = entity(Some(triangle()));
        target.kind = kind;
        target.pallet_state = Some(crate::services::world::PalletState::Available);
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([target]),
        };
        let mut settings = ViolenceDistrictVisualSettings {
            generators: true,
            pallets: true,
            windows: true,
            exit_gates: true,
            hooks: true,
            hatch: true,
            character_wallcheck: false,
            ..Default::default()
        };
        let mut cache = SceneCache::default();
        let mut matrix = Mat4::default();
        for index in [0, 5, 10, 15] {
            matrix.data[index] = 1.0;
        }
        let mut outlines = Vec::new();
        let mut generation = 0;
        for enabled in [false, true, false] {
            settings.character_wallcheck = enabled;
            let scene = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                .unwrap_or_else(|| panic!("missing {kind:?} scene"));
            let colors = scene
                .batches
                .iter()
                .flat_map(|batch| batch.instances.iter())
                .map(|instance| instance.outline_color)
                .collect::<Vec<_>>();
            assert!(
                colors.iter().any(|color| color[3] > 0),
                "missing {kind:?} outline"
            );
            if outlines.is_empty() {
                outlines = colors.clone();
            }
            assert_eq!(colors, outlines, "fill toggle changed the {kind:?} outline");
            assert_eq!(
                scene
                    .batches
                    .iter()
                    .flat_map(|batch| batch.instances.iter())
                    .any(|instance| instance.fill_color[3] > 0),
                enabled,
                "wrong {kind:?} fill state"
            );
            assert_ne!(
                scene.generation, generation,
                "cached {kind:?} colors did not refresh"
            );
            generation = scene.generation;
        }
    }
}

#[test] // # Test asf
fn resolved_world_parts_render_without_inventing_unresolved_geometry() {
    assert!(!entity_exact_ready(&entity(None)));
    let mut partial = entity(Some(triangle()));
    let resolved = partial.geometry[0].clone();
    let unresolved = WorldPartGeometry {
        address: 3,
        mesh_id: Some(43),
        mesh: None,
        ..resolved.clone()
    };
    partial.geometry = Arc::from([resolved, unresolved]);
    assert!(entity_exact_ready(&partial));
}

#[test] // # Test asf
fn native_render_geometry_does_not_require_a_remote_mesh_id() {
    let mut native = entity(Some(triangle()));
    Arc::make_mut(&mut native.geometry)[0].mesh_id = None;
    assert!(entity_exact_ready(&native));
    Arc::make_mut(&mut native.geometry)[0].mesh = None;
    assert!(!entity_exact_ready(&native));
}

#[test] // # Test asf
fn authored_special_mesh_scale_does_not_get_refit_into_the_part_bounds() {
    let mut entity = entity(Some(triangle()));
    let part = &mut Arc::make_mut(&mut entity.geometry)[0];

    part.position = Vec3 {
        x: 10.0,
        y: 20.0,
        z: 30.0,
    };
    part.size = Vec3 {
        x: 100.0,
        y: 100.0,
        z: 100.0,
    };
    part.authored_scale = Some(Vec3 {
        x: 2.0,
        y: 3.0,
        z: 4.0,
    });
    let mesh = part.mesh.as_ref().unwrap();
    let model = mesh_model(part, mesh.center, mesh.extent).unwrap();

    assert_eq!(model.data[0], 2.0);
    assert_eq!(model.data[5], 3.0);
    assert_eq!(model.data[10], 4.0);
    assert_eq!(
        [model.data[3], model.data[7], model.data[11]],
        [10.0, 20.0, 30.0]
    );
}

#[test]
fn cached_world_scene_tracks_the_current_camera_visibility() {
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([{
            let mut entity = entity(Some(triangle()));

            entity.position.x = 4.0;
            Arc::make_mut(&mut entity.geometry)[0].position.x = 4.0;
            entity
        }]),
    };
    let settings = ViolenceDistrictVisualSettings {
        hooks: true,
        ..Default::default()
    };
    let mut cache = SceneCache::default();
    let mut offscreen = Mat4::default();

    offscreen.data[0] = 1.0;
    offscreen.data[5] = 1.0;
    offscreen.data[10] = 1.0;
    offscreen.data[15] = 1.0;
    let mut onscreen = offscreen;

    onscreen.data[3] = -4.0;

    assert!(
        build_scene(
            &mut cache,
            &world,
            offscreen,
            Arc::from([]),
            &settings,
            1_000,
        )
        .is_none(),
        "offscreen exact geometry must not consume gpu work"
    );
    assert!(
        build_scene(
            &mut cache,
            &world,
            onscreen,
            Arc::from([]),
            &settings,
            1_000,
        )
        .is_some(),
        "the same world snapshot must become visible on the next camera frame"
    );
}

}

#[cfg(test)]
mod label_selection_tests {
    use super::*;

    fn generic_entity(
        kind: WorldEntityKind,
        address: usize,
        x: f32,
        distance: f32,
    ) -> WorldEntitySnapshot {
        WorldEntitySnapshot {
            key: crate::services::world::WorldEntityKey {
                address,
                generation: 1,
            },
            kind,
            name: "WorldObject".to_string(),
            position: Vec3 { x, y: 0.0, z: 0.0 },
            distance,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: None,
        }
    }

    fn identity() -> Mat4 {
        let mut matrix = Mat4::default();
        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        matrix
    }

    #[test]
    fn world_labels_keep_objective_priority_order() {
        assert!(
            world_label_priority(WorldEntityKind::Generator)
                < world_label_priority(WorldEntityKind::Hook)
        );
        assert!(
            world_label_priority(WorldEntityKind::Hook)
                < world_label_priority(WorldEntityKind::Pallet)
        );
        assert!(
            world_label_priority(WorldEntityKind::Pallet)
                < world_label_priority(WorldEntityKind::Window)
        );
    }

    #[test]
    fn world_labels_cap_visible_candidates_and_drop_overlaps() {
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([
                generic_entity(WorldEntityKind::Hatch, 1, -0.9, 1.0),
                generic_entity(WorldEntityKind::Hatch, 2, -0.6, 2.0),
                generic_entity(WorldEntityKind::Hatch, 3, -0.3, 3.0),
                generic_entity(WorldEntityKind::Hatch, 4, 0.0, 4.0),
                generic_entity(WorldEntityKind::Hatch, 5, 0.3, 5.0),
                generic_entity(WorldEntityKind::Hatch, 6, 0.6, 6.0),
                generic_entity(WorldEntityKind::Hatch, 7, 0.9, 7.0),
            ]),
        };
        let settings = ViolenceDistrictVisualSettings {
            hatch: true,
            ..Default::default()
        };
        let accepted = select_world_labels(
            &world,
            identity(),
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
            &settings,
        );

        assert_eq!(accepted.iter().filter(|accepted| **accepted).count(), 6);
        assert!(accepted[..6].iter().all(|accepted| *accepted));
        assert!(!accepted[6]);

        let overlap = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([
                generic_entity(WorldEntityKind::Hatch, 8, 0.0, 1.0),
                generic_entity(WorldEntityKind::Hatch, 9, 0.01, 2.0),
            ]),
        };
        let accepted = select_world_labels(
            &overlap,
            identity(),
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
            &settings,
        );
        assert_eq!(accepted.as_slice(), &[true, false]);
    }
}

}
