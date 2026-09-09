mod __ability_hazard {
use std::sync::Arc;

use crate::process::WindowBounds;
use crate::services::players::PlayerKey;
use crate::services::world::WorldPartGeometry;
use crate::shared::frame::DrawCommand;
use crate::shared::render::parse_color;
use crate::shared::shared_math::{Mat4, Vec2, Vec3};

const __max_age_ms: u64 = 100;
pub(crate) const __observed_spear_schema: u64 = 1;

mod observer {
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::services::world::WorldPartGeometry;
use crate::shared::latest_slot::LatestSlot;
use crate::shared::shared_math::Vec3;

use super::{
    Coverage, CoverageState, DiscoveryRoot, Evidence, GeometryMeaning, Kind, Object, RawVisual,
    RawVisualKind, Snapshot,
};

const __max_workspace_children: usize = 4_096;
const __max_vfx_nodes: usize = 4_096;
const __max_terrain_nodes: usize = 8_192;
const __max_effect_depth: u16 = 16;
const __max_raw_visuals: usize = 4_096;

#[derive(Clone, Copy)]
struct Request {
    data_model: usize,
    workspace: usize,
}

#[derive(Default)]
struct Mailbox {
    request: LatestSlot<Request>,
    result: LatestSlot<(usize, usize, Snapshot)>,
}

#[derive(Default)]
struct Reader {
    workspace: usize,
    candidates: Vec<(usize, Arc<str>)>,
    raw_candidates: Vec<RawCandidate>,
    coverage: Vec<Coverage>,
    generations: HashMap<usize, u64>,
    present: HashSet<usize>,
    generation: u64,
    sequence: u64,
    discovered_at: Option<Instant>,
}

#[derive(Clone)]
struct RawCandidate {
    address: usize,
    parent: usize,
    root: DiscoveryRoot,
    root_address: usize,
    kind: RawVisualKind,
    name: Arc<str>,
    class: Arc<str>,
}

pub(crate) struct Observer {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Observer {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let pending = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let alive = Arc::clone(&running);
        let worker = thread::Builder::new()
            .name("a7omic-vd-observed-hazards".into())
            .spawn(move || {
                let mut reader = Reader::default();
                while alive.load(Ordering::Acquire) {
                    let Some(request) = pending.request.wait(Duration::from_millis(100)) else {
                        continue;
                    };
                    if !alive.load(Ordering::Acquire) {
                        break;
                    }
                    let observed_at_ms = crate::shared::time::unix_ms();
                    let mut snapshot = Snapshot {
                        source_data_model: request.data_model,
                        source_workspace: request.workspace,
                        updated_at_ms: observed_at_ms,
                        ..Default::default()
                    };
                    let workspace = Instance::new(&process, request.workspace);
                    let valid = workspace.parent().ok().flatten().is_some_and(|parent| {
                        parent.address == request.data_model
                            && parent.class().ok().as_deref() == Some("DataModel")
                    });
                    if valid {
                        match reader.sample(&process, request.workspace, observed_at_ms) {
                            Ok((sequence, objects, raw_visuals, coverage)) => {
                                snapshot.sequence = sequence;
                                snapshot.objects = objects.into();
                                snapshot.raw_visuals = raw_visuals.into();
                                snapshot.coverage = coverage.into();
                            }
                            Err(error) => snapshot.unavailable = Some(error.into()),
                        }
                    } else {
                        reader = Reader::default();
                        snapshot.unavailable = Some("Observed hazard workspace identity changed".into());
                    }
                    if alive.load(Ordering::Acquire) {
                        pending.result.publish((request.data_model, request.workspace, snapshot));
                    }
                }
            })
            .map_err(|error| format!("observed hazard worker could not start: {error}"))?;
        Ok(Self {
            mailbox,
            running,
            worker: Some(worker),
        })

    }

    pub(crate) fn refresh(&self, host: &dyn GameModifierHost) -> Option<Snapshot> {

        let data_model = host.data_model();
        let workspace = host.workspace();
        if data_model == 0 || workspace == 0 {
            return Some(Snapshot::default());
        }
        self.mailbox.request.publish(Request {
            data_model,
            workspace,
        });
        self.mailbox
            .result
            .take()
            .filter(|(source_data_model, source_workspace, snapshot)| {
                *source_data_model == data_model
                    && *source_workspace == workspace
                    && snapshot.source_data_model == data_model
                    && snapshot.source_workspace == workspace
            })
            .map(|(_, _, snapshot)| snapshot)

    }

    pub(crate) fn stopped(&self) -> bool {

        self.worker.as_ref().is_none_or(JoinHandle::is_finished)

    }
}

impl Drop for Observer {
    fn drop(&mut self) {

        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        drop(self.worker.take());

    }
}

impl Reader {
    fn sample(
        &mut self,
        process: &TargetProcess,
        workspace: usize,
        observed_at_ms: u64,
    ) -> Result<(u64, Vec<Object>, Vec<RawVisual>, Vec<Coverage>), String> {

        if self.workspace != workspace {
            *self = Self {
                workspace,
                ..Default::default()
            };
        }
        let root = Instance::new(process, workspace);
        if root.class().map_err(|error| error.to_string())? != "Workspace" {
            return Err("Observed hazard workspace identity changed".into());
        }
        if self
            .discovered_at
            .is_none_or(|at| at.elapsed() >= Duration::from_millis(100))
        {
            let children = root
                .children_complete(__max_workspace_children)
                .map_err(|error| error.to_string())?;
            let mut candidates = Vec::new();
            for node in &children {
                let name = node.name().map_err(|error| error.to_string())?;
                if name.eq_ignore_ascii_case("SpearProjectile")
                    && node.class().map_err(|error| error.to_string())? == "Model"
                {
                    candidates.push((node.address, name.into()));
                    if candidates.len() > 32 {
                        return Err("Observed spear model limit exceeded".into());
                    }
                }
            }
            let mut raw_candidates = Vec::new();
            let mut coverage = vec![Coverage {
                root: DiscoveryRoot::Workspace,
                address: workspace,
                state: CoverageState::Complete,
                visited: children.len() + 1,
                maximum_depth: 1,
                captured_at_ms: observed_at_ms,
                error: None,
            }];
            discover_root(
                &children,
                "Vfx",
                DiscoveryRoot::Vfx,
                __max_vfx_nodes,
                observed_at_ms,
                &mut raw_candidates,
                &mut coverage,
            );
            discover_root(
                &children,
                "Terrain",
                DiscoveryRoot::Terrain,
                __max_terrain_nodes,
                observed_at_ms,
                &mut raw_candidates,
                &mut coverage,
            );
            self.candidates = candidates;
            self.raw_candidates = raw_candidates;
            self.discovered_at = Some(Instant::now());
            self.coverage = coverage;
        }
        let mut objects = Vec::new();
        let mut present = HashSet::new();
        for (address, name) in &self.candidates {
            let Some(mut object) = read_object(process, *address, name, workspace, observed_at_ms)
            else {
                continue;
            };
            if !self.present.contains(address) {
                self.generation = self.generation.wrapping_add(1).max(1);
                self.generations.insert(*address, self.generation);
            }
            object.generation = self.generations.get(address).copied().unwrap_or(0);
            present.insert(*address);
            objects.push(object);
        }
        let mut raw_visuals = Vec::with_capacity(self.raw_candidates.len());
        for candidate in &self.raw_candidates {
            let instance = Instance::new(process, candidate.address);
            if instance.name().ok().as_deref() != Some(candidate.name.as_ref())
                || instance.class().ok().as_deref() != Some(candidate.class.as_ref())
                || instance.parent().ok().flatten().map(|parent| parent.address)
                    != Some(candidate.parent)
                || !belongs(instance, candidate.root_address)
            {
                continue;
            }
            if !self.present.contains(&candidate.address) {
                self.generation = self.generation.wrapping_add(1).max(1);
                self.generations.insert(candidate.address, self.generation);
            }
            let generation = self
                .generations
                .get(&candidate.address)
                .copied()
                .unwrap_or(0);
            present.insert(candidate.address);
            raw_visuals.push(RawVisual {
                address: candidate.address,
                generation,
                parent: candidate.parent,
                root: candidate.root,
                root_address: candidate.root_address,
                kind: candidate.kind,
                observed_name: Arc::clone(&candidate.name),
                observed_class: Arc::clone(&candidate.class),
                position: matches!(candidate.kind, RawVisualKind::WorldPart)
                    .then(|| instance.position().ok().flatten())
                    .flatten()
                    .filter(|position| finite(*position)),
                updated_at_ms: observed_at_ms,
            });
        }
        self.generations.retain(|address, _| present.contains(address));
        self.present = present;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        Ok((self.sequence, objects, raw_visuals, self.coverage.clone()))

    }
}

fn discover_root(
    workspace_children: &[Instance<'_>],
    expected_name: &str,
    root_kind: DiscoveryRoot,
    maximum_nodes: usize,
    captured_at_ms: u64,
    raw_candidates: &mut Vec<RawCandidate>,
    coverage: &mut Vec<Coverage>,
) {

    let mut roots = Vec::new();
    for child in workspace_children {
        match child.name() {
            Ok(name) if name == expected_name => roots.push(*child),
            Ok(_) => {}
            Err(error) => {
                coverage.push(unavailable_coverage(root_kind, 0, captured_at_ms, error.to_string()));
                return;
            }
        }
    }
    let [root] = roots.as_slice() else {
        coverage.push(if roots.is_empty() {
            Coverage {
                root: root_kind,
                address: 0,
                state: CoverageState::Missing,
                visited: 0,
                maximum_depth: __max_effect_depth,
                captured_at_ms,
                error: None,
            }
        } else {
            unavailable_coverage(
                root_kind,
                0,
                captured_at_ms,
                format!("Multiple Workspace/{expected_name} roots were observed"),
            )
        });
        return;
    };
    let nodes = match root.descendants_complete(maximum_nodes, __max_effect_depth) {
        Ok(nodes) => nodes,
        Err(error) => {
            coverage.push(unavailable_coverage(
                root_kind,
                root.address,
                captured_at_ms,
                error.to_string(),
            ));
            return;
        }
    };
    let start = raw_candidates.len();
    for (node, depth) in &nodes {
        if *depth == 0 {
            continue;
        }
        let read = || -> Result<Option<RawCandidate>, String> {
            let class = node.class().map_err(|error| error.to_string())?;
            let kind = match class.as_str() {
                "Part" | "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart" => {
                    RawVisualKind::WorldPart
                }
                "ParticleEmitter" => RawVisualKind::ParticleEmitter,
                _ => return Ok(None),
            };
            let name = node.name().map_err(|error| error.to_string())?;
            let parent = node
                .parent()
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "Raw visual candidate lost its parent".to_string())?;
            Ok(Some(RawCandidate {
                address: node.address,
                parent: parent.address,
                root: root_kind,
                root_address: root.address,
                kind,
                name: name.into(),
                class: class.into(),
            }))
        };
        match read() {
            Ok(Some(candidate)) => {
                if raw_candidates.len() - start >= __max_raw_visuals {
                    raw_candidates.truncate(start);
                    coverage.push(unavailable_coverage(
                        root_kind,
                        root.address,
                        captured_at_ms,
                        "Observed raw visual candidate limit exceeded".into(),
                    ));
                    return;
                }
                raw_candidates.push(candidate);
            }
            Ok(None) => {}
            Err(error) => {
                raw_candidates.truncate(start);
                coverage.push(unavailable_coverage(
                    root_kind,
                    root.address,
                    captured_at_ms,
                    error,
                ));
                return;
            }
        }
    }
    coverage.push(Coverage {
        root: root_kind,
        address: root.address,
        state: CoverageState::Complete,
        visited: nodes.len(),
        maximum_depth: __max_effect_depth,
        captured_at_ms,
        error: None,
    });

}

fn unavailable_coverage(
    root: DiscoveryRoot,
    address: usize,
    captured_at_ms: u64,
    error: String,
) -> Coverage {

    Coverage {
        root,
        address,
        state: CoverageState::Unavailable,
        visited: 0,
        maximum_depth: match root {
            DiscoveryRoot::Workspace => 1,
            DiscoveryRoot::Vfx | DiscoveryRoot::Terrain => __max_effect_depth,
        },
        captured_at_ms,
        error: Some(error.into()),
    }

}

fn read_object(
    process: &TargetProcess,
    address: usize,
    expected_name: &str,
    workspace: usize,
    updated_at_ms: u64,
) -> Option<Object> {

    let model = Instance::new(process, address);
    if model.class().ok()? != "Model"
        || model.name().ok()? != expected_name
        || !belongs(model, workspace)
    {
        return None;
    }
    let mut geometry = Vec::new();
    let mut position = Vec3::default();
    for (part, _) in model.descendants_complete(256, 12).ok()? {
        if !matches!(
            part.class().ok()?.as_str(),
            "Part" | "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart"
        ) {
            continue;
        }
        let transparency = part.transparency().ok()?;
        if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
            return None;
        }
        if transparency >= 1.0 {
            continue;
        }
        let primitive = part.primitive().ok()??;
        let part_position = part.position().ok()??;
        let rotation = part.rotation().ok()??;
        let size = part.size().ok()??;
        if !finite(part_position)
            || !finite(size)
            || !rotation.data.into_iter().all(f32::is_finite)
            || size.x <= 0.0
            || size.y <= 0.0
            || size.z <= 0.0
            || size.x > 100.0
            || size.y > 100.0
            || size.z > 100.0
            || part.primitive().ok()? != Some(primitive)
            || !belongs(part, address)
        {
            return None;
        }
        position.x += part_position.x;
        position.y += part_position.y;
        position.z += part_position.z;
        geometry.push(WorldPartGeometry {
            address: part.address,
            position: part_position,
            rotation,
            size,
            authored_scale: None,
            mesh_id: None,
            mesh: None,
        });
        if geometry.len() > 64 {
            return None;
        }
    }
    let count = geometry.len() as f32;
    if count == 0.0 {
        return None;
    }
    position.x /= count;
    position.y /= count;
    position.z /= count;
    if model.class().ok()? != "Model"
        || model.name().ok()? != expected_name
        || !belongs(model, workspace)
    {
        return None;
    }
    Some(Object {
        address,
        generation: 0,
        kind: Kind::ObservedSpear,
        evidence: Evidence::RawObserved,
        geometry_meaning: GeometryMeaning::VisualOnly,
        schema: super::__observed_spear_schema,
        observed_name: expected_name.into(),
        observed_class: "Model".into(),
        attributes_source: 0,
        owner: PlayerKey::default(),
        owner_character: 0,
        owner_source: 0,
        lifecycle_source: workspace,
        active: Some(true),
        position,
        geometry: geometry.into(),
        updated_at_ms,
    })

}

fn belongs(instance: Instance<'_>, ancestor: usize) -> bool {

    let mut current = instance;
    for _ in 0..32 {
        let Some(parent) = current.parent().ok().flatten() else {
            return false;
        };
        if parent.address == ancestor {
            return true;
        }
        if parent.address == current.address {
            return false;
        }
        current = parent;
    }
    false

}

fn finite(point: Vec3) -> bool {

    [point.x, point.y, point.z]
        .into_iter()
        .all(|value| value.is_finite() && value.abs() < 100_000.0)

}

}
pub(crate) use observer::Observer;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    StalkerFocus,
    CureFlask,
    CureArea,
    HiddenMark,
    HiddenLeapLanding,
    ObservedSpear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Evidence {
    RawObserved,
    GameplaySchema,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GeometryMeaning {
    VisualOnly,
    GameplayBounds,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum DiscoveryRoot {
    Workspace,
    Vfx,
    Terrain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CoverageState {
    Missing,
    Complete,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Coverage {
    pub(crate) root: DiscoveryRoot,
    pub(crate) address: usize,
    pub(crate) state: CoverageState,
    pub(crate) visited: usize,
    pub(crate) maximum_depth: u16,
    pub(crate) captured_at_ms: u64,
    pub(crate) error: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RawVisualKind {
    WorldPart,
    ParticleEmitter,
}

#[derive(Clone, Debug)]
pub(crate) struct RawVisual {
    pub(crate) address: usize,
    pub(crate) generation: u64,
    pub(crate) parent: usize,
    pub(crate) root: DiscoveryRoot,
    pub(crate) root_address: usize,
    pub(crate) kind: RawVisualKind,
    pub(crate) observed_name: Arc<str>,
    pub(crate) observed_class: Arc<str>,
    pub(crate) position: Option<Vec3>,
    pub(crate) updated_at_ms: u64,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::StalkerFocus => "STALKER FOCUS",
            Self::CureFlask => "CURE FLASK",
            Self::CureArea => "CURE AREA",
            Self::HiddenMark => "HIDDEN MARK",
            Self::HiddenLeapLanding => "HIDDEN LEAP",
            Self::ObservedSpear => "OBSERVED SPEAR",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Object {
    pub(crate) address: usize,
    pub(crate) generation: u64,
    pub(crate) kind: Kind,
    pub(crate) evidence: Evidence,
    pub(crate) geometry_meaning: GeometryMeaning,
    pub(crate) schema: u64,
    pub(crate) observed_name: Arc<str>,
    pub(crate) observed_class: Arc<str>,
    pub(crate) attributes_source: usize,
    pub(crate) owner: PlayerKey,
    pub(crate) owner_character: usize,
    pub(crate) owner_source: usize,
    pub(crate) lifecycle_source: usize,
    pub(crate) active: Option<bool>,
    pub(crate) position: Vec3,
    pub(crate) geometry: Arc<[WorldPartGeometry]>,
    pub(crate) updated_at_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    pub(crate) source_data_model: usize,
    pub(crate) source_workspace: usize,
    pub(crate) sequence: u64,
    pub(crate) updated_at_ms: u64,
    pub(crate) objects: Arc<[Object]>,
    pub(crate) raw_visuals: Arc<[RawVisual]>,
    pub(crate) coverage: Arc<[Coverage]>,
    pub(crate) unavailable: Option<Arc<str>>,
}

impl Snapshot {
    pub(crate) fn status(&self, now_ms: u64) -> String {

        if let Some(reason) = self.unavailable.as_deref() {
            return reason.to_string();
        }
        if self.source_data_model == 0
            || self.source_workspace == 0
            || self.sequence == 0
            || self.updated_at_ms == 0
            || self.updated_at_ms > now_ms
            || now_ms - self.updated_at_ms > __max_age_ms
        {
            return "Waiting for a current observed hazard model".to_string();
        }
        let spears = self
            .objects
            .iter()
            .filter(|object| object.kind == Kind::ObservedSpear && verified(object, self, now_ms))
            .count();
        let complete = self
            .coverage
            .iter()
            .filter(|coverage| {
                coverage.state == CoverageState::Complete
                    && coverage.captured_at_ms <= now_ms
                    && now_ms - coverage.captured_at_ms <= __max_age_ms
            })
            .count();
        format!(
            "{spears} current observed spear models; {complete}/3 discovery roots complete; owner and effect are unknown"
        )

    }
}

pub(crate) fn draw(
    commands: &mut Vec<DrawCommand>,
    snapshot: &Snapshot,
    matrix: Mat4,
    screen_bounds: WindowBounds,
    now_ms: u64,
) {
    if snapshot.unavailable.is_some()
        || snapshot.source_data_model == 0
        || snapshot.source_workspace == 0
        || snapshot.sequence == 0
        || snapshot.updated_at_ms == 0
        || snapshot.updated_at_ms > now_ms
        || now_ms - snapshot.updated_at_ms > __max_age_ms
    {
        return;
    }
    for object in snapshot
        .objects
        .iter()
        .filter(|object| verified(object, snapshot, now_ms))
    {
        let projected = if object.kind == Kind::ObservedSpear {
            super::world_overlay::physical_bounds(&object.geometry, matrix, screen_bounds)
        } else {
            super::world_overlay::geometry_bounds(&object.geometry, matrix, screen_bounds)
        };
        let Some((minimum, maximum)) = projected
        else {
            continue;
        };
        if !on_screen(minimum, maximum, screen_bounds) {
            continue;
        }
        let color = match object.kind {
            Kind::StalkerFocus => parse_color("#E86A5F"),
            Kind::CureFlask | Kind::CureArea => parse_color("#A8E66B"),
            Kind::HiddenMark | Kind::HiddenLeapLanding => parse_color("#A77BFF"),
            Kind::ObservedSpear => parse_color("#E4B65D"),
        };
        commands.push(DrawCommand::Rect {
            min: minimum,
            max: maximum,
            color,
            thickness: 1.5,
        });
        commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: (minimum.x + maximum.x) * 0.5,
                y: minimum.y - 4.0,
            },
            segments: vec![crate::shared::frame::TextSegment {
                text: object.kind.label().to_string(),
                color,
            }],
            size: 13.0,
            font: crate::shared::frame::TextFont::InterMedium,
            centered: true,
            outline: true,
        });
    }
}

fn verified(object: &Object, snapshot: &Snapshot, now_ms: u64) -> bool {

    let common = object.address != 0
        && object.generation != 0
        && object.schema != 0
        && !object.observed_name.is_empty()
        && !object.observed_class.is_empty()
        && object.lifecycle_source != 0
        && object.active == Some(true)
        && finite(object.position)
        && object.updated_at_ms == snapshot.updated_at_ms
        && object.updated_at_ms <= now_ms
        && now_ms - object.updated_at_ms <= __max_age_ms
        && !object.geometry.is_empty();
    if !common {
        return false;
    }
    let physical = object.geometry.iter().all(|part| {
            part.address != 0
                && finite(part.position)
                && finite(part.size)
                && part.size.x > 0.0
                && part.size.y > 0.0
                && part.size.z > 0.0
                && part.rotation.data.iter().all(|value| value.is_finite())
        });
    if !physical {
        return false;
    }
    if object.kind == Kind::ObservedSpear {
        return object.evidence == Evidence::RawObserved
            && object.geometry_meaning == GeometryMeaning::VisualOnly
            && object.schema == __observed_spear_schema
            && object.observed_name.eq_ignore_ascii_case("SpearProjectile")
            && object.observed_class.as_ref() == "Model"
            && object.attributes_source == 0
            && object.owner == PlayerKey::default()
            && object.owner_character == 0
            && object.owner_source == 0
            && object.lifecycle_source == snapshot.source_workspace;
    }
    object.evidence == Evidence::GameplaySchema
        && object.geometry_meaning == GeometryMeaning::GameplayBounds
        && object.attributes_source != 0
        && object.owner.player_address != 0
        && object.owner.generation != 0
        && object.owner_character != 0
        && object.owner_source != 0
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

fn on_screen(minimum: Vec2, maximum: Vec2, bounds: WindowBounds) -> bool {
    minimum.x.is_finite()
        && minimum.y.is_finite()
        && maximum.x.is_finite()
        && maximum.y.is_finite()
        && maximum.x >= 0.0
        && maximum.y >= 0.0
        && minimum.x <= bounds.width as f32
        && minimum.y <= bounds.height as f32
}

fn finite(point: Vec3) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.z.is_finite()
        && point.x.abs() <= 100_000.0
        && point.y.abs() <= 100_000.0
        && point.z.abs() <= 100_000.0
}

#[cfg(test)]
mod tests {
use super::*;

use crate::services::world::{WorldMeshEdge, WorldMeshGeometry, WorldMeshTriangle};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::{Mat3, Mat4};

fn object() -> Object {
    let render_vertices = Arc::from([
        MeshVertex {
            position: [-1.0, -1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [1.0, -1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.0, 1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
    ]);
    let geometry = WorldMeshGeometry {
        vertices: Arc::from([
            Vec3 {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Vec3 {
                x: 1.0,
                y: -1.0,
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
        edges: Arc::from([WorldMeshEdge {
            vertices: [0, 1],
            faces: [0, 0],
            face_count: 1,
            crease: false,
        }]),
        render_vertices,
        render_indices: Arc::from([0_u32, 1, 2]),
        center: Vec3::default(),
        extent: Vec3 {
            x: 2.0,
            y: 2.0,
            z: 0.1,
        },
    };

    Object {
        address: 10,
        generation: 1,
        kind: Kind::CureFlask,
        evidence: Evidence::GameplaySchema,
        geometry_meaning: GeometryMeaning::GameplayBounds,
        schema: 2,
        observed_name: Arc::from("observed flask"),
        observed_class: Arc::from("MeshPart"),
        attributes_source: 11,
        owner: PlayerKey {
            player_address: 3,
            generation: 1,
        },
        owner_character: 4,
        owner_source: 5,
        lifecycle_source: 6,
        active: Some(true),
        position: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 5.0,
        },
        geometry: Arc::from([WorldPartGeometry {
            address: 10,
            position: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 5.0,
            },
            rotation: Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            size: Vec3 {
                x: 2.0,
                y: 2.0,
                z: 0.1,
            },
            authored_scale: None,
            mesh_id: None,
            mesh: Some(Arc::new(geometry)),
        }]),
        updated_at_ms: 1_000,
    }
}

fn matrix() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.2, 0.0,
        ],
    }
}

#[test]
fn exact_verified_object_draws_with_schema_label() {
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert_eq!(commands.len(), 2);
    let DrawCommand::TextLine { segments, .. } = &commands[1] else {
        panic!("expected label");
    };
    assert_eq!(segments[0].text, "CURE FLASK");
}

#[test]
fn name_or_geometry_alone_never_becomes_an_esp_object() {
    let mut value = object();
    value.attributes_source = 0;
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert!(commands.is_empty());
}

#[test]
fn stale_lifecycle_is_not_buffered_on_screen() {
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_101,
    );

    assert!(commands.is_empty());
}

#[test]
fn unavailable_snapshot_never_draws_caller_asserted_objects() {
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: Some(Arc::from("missing verified lifecycle")),
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert!(commands.is_empty());
}

#[test]
fn exact_spear_model_is_presented_as_observed_without_owner_or_effect_claims() {

    let mut value = object();
    value.schema = __observed_spear_schema;
    value.kind = Kind::ObservedSpear;
    value.evidence = Evidence::RawObserved;
    value.geometry_meaning = GeometryMeaning::VisualOnly;
    value.observed_name = "SpearProjectile".into();
    value.observed_class = "Model".into();
    value.attributes_source = 0;
    value.owner = PlayerKey::default();
    value.owner_character = 0;
    value.owner_source = 0;
    value.lifecycle_source = 30;
    value.geometry = value
        .geometry
        .iter()
        .cloned()
        .map(|mut part| {
            part.mesh = None;
            part
        })
        .collect::<Vec<_>>()
        .into();
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([
            Coverage {
                root: DiscoveryRoot::Workspace,
                address: 30,
                state: CoverageState::Complete,
                visited: 2,
                maximum_depth: 1,
                captured_at_ms: 1_000,
                error: None,
            },
            Coverage {
                root: DiscoveryRoot::Vfx,
                address: 0,
                state: CoverageState::Missing,
                visited: 0,
                maximum_depth: 16,
                captured_at_ms: 1_000,
                error: None,
            },
            Coverage {
                root: DiscoveryRoot::Terrain,
                address: 31,
                state: CoverageState::Complete,
                visited: 1,
                maximum_depth: 16,
                captured_at_ms: 1_000,
                error: None,
            },
        ]),
        unavailable: None,
    };
    let mut commands = Vec::new();
    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert_eq!(commands.len(), 2);
    let DrawCommand::TextLine { segments, .. } = &commands[1] else {
        panic!("expected observed spear label");
    };
    assert_eq!(segments[0].text, "OBSERVED SPEAR");
    assert_eq!(
        snapshot.status(1_050),
        "1 current observed spear models; 2/3 discovery roots complete; owner and effect are unknown"
    );

}

#[test]
fn raw_visual_candidates_never_become_gameplay_hazards() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([]),
        raw_visuals: Arc::from([
            RawVisual {
                address: 40,
                generation: 1,
                parent: 39,
                root: DiscoveryRoot::Vfx,
                root_address: 38,
                kind: RawVisualKind::ParticleEmitter,
                observed_name: "fireRealistic".into(),
                observed_class: "ParticleEmitter".into(),
                position: None,
                updated_at_ms: 1_000,
            },
            RawVisual {
                address: 41,
                generation: 1,
                parent: 39,
                root: DiscoveryRoot::Vfx,
                root_address: 38,
                kind: RawVisualKind::ParticleEmitter,
                observed_name: "fireRealistic".into(),
                observed_class: "ParticleEmitter".into(),
                position: None,
                updated_at_ms: 1_000,
            },
        ]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert!(commands.is_empty());
    assert_eq!(snapshot.raw_visuals.len(), 2);
    assert_ne!(snapshot.raw_visuals[0].address, snapshot.raw_visuals[1].address);

}

#[test]
fn cure_label_requires_gameplay_schema_and_gameplay_geometry() {

    let mut value = object();
    value.evidence = Evidence::RawObserved;
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(
        &mut commands,
        &snapshot,
        matrix(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        1_050,
    );

    assert!(commands.is_empty());

}

#[test]
fn stale_root_scan_is_not_reported_as_current_complete_coverage() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_100,
        objects: Arc::from([]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([Coverage {
            root: DiscoveryRoot::Workspace,
            address: 30,
            state: CoverageState::Complete,
            visited: 2,
            maximum_depth: 1,
            captured_at_ms: 999,
            error: None,
        }]),
        unavailable: None,
    };

    assert_eq!(
        snapshot.status(1_100),
        "0 current observed spear models; 0/3 discovery roots complete; owner and effect are unknown"
    );

}

}

}
