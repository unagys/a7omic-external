use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::games::universal::engine::scene::assets::mesh::MeshAsset;
use crate::games::universal::engine::scene::assets::{
    NativeShape, load_mesh, read_asset_id, read_native_shape,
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

#[path = "__world_values.rs"]
mod values;
use values::*;

const __WORLD_SCAN_INTERVAL: Duration = Duration::from_millis(500);
const __MAX_WORLD_NODES: usize = 4_096;
const __MAX_WORLD_DEPTH: u16 = 12;
const __MAX_ENTITY_POSITION_NODES: usize = 512;
const __MAX_ENTITY_POSITION_DEPTH: u16 = 8;
const __MAX_ENTITY_GEOMETRY_PARTS: usize = 96;
const __MAX_WORLD_ISSUES: usize = 16;
const __MESH_RETRY_DELAY: Duration = Duration::from_secs(30);
const __CREASE_DOT: f32 = 0.25;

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
                let mut mesh_retry_at = Instant::now() + __MESH_RETRY_DELAY;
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
                            mesh_retry_at = Instant::now() + __MESH_RETRY_DELAY;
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
                                mesh_retry_at = Instant::now() + __MESH_RETRY_DELAY;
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
                .is_none_or(|last| now.saturating_duration_since(last) >= __WORLD_SCAN_INTERVAL)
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
#[path = "__world_observer_tests.rs"]
mod __world_observer_tests;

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
    if observation.issues.len() < __MAX_WORLD_ISSUES {
        observation
            .issues
            .push(format!("{stage} at {address:#x}: {error}"));
    } else if observation.issues.len() == __MAX_WORLD_ISSUES {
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

#[path = "__world_geometry.rs"]
mod __world_geometry;
use __world_geometry::*;

#[path = "__world_discovery.rs"]
mod __world_discovery;
use __world_discovery::world_nodes;

#[path = "__world_mesh.rs"]
mod __world_mesh;
use __world_mesh::*;

#[cfg(test)]
#[path = "__world_scan_tests.rs"]
mod tests;
