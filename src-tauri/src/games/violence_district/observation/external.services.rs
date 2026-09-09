mod __npc {
use std::sync::Arc;

use crate::process::WindowBounds;
use crate::services::world::WorldPartGeometry;
use crate::shared::frame::{DrawCommand, TextFont, TextSegment};
use crate::shared::shared_math::{Mat4, Vec2};

mod read {
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::services::world::WorldPartGeometry;
use crate::shared::shared_math::Vec3;

use super::Actor;

#[derive(Default)]
pub(super) struct Reader {
    workspace: usize,
    candidates: Vec<(usize, String)>,
    generations: HashMap<usize, u64>,
    present: HashSet<usize>,
    generation: u64,
    discovered_at: Option<Instant>,
}

impl Reader {
    pub fn sample(&mut self, process: &dyn ProcessIo, workspace: usize, players: &[usize]) -> Result<Vec<Actor>, String> {

        if self.workspace != workspace {
            *self = Self { workspace, ..Default::default() };
        }
        let root = Instance::new(process, workspace);
        if root.class().map_err(|error| error.to_string())? != "Workspace" {
            return Err("workspace identity changed".into());
        }
        if self.discovered_at.is_none_or(|at| at.elapsed() >= Duration::from_millis(500)) {
            let nodes = root.descendants_complete(65_536, 32).map_err(|error| error.to_string())?;
            let mut candidates = Vec::new();
            for (node, _) in nodes {
                if players.contains(&node.address) {
                    continue;
                }
                let name = node.name().map_err(|error| error.to_string())?;
                if scp_name(&name) && node.class().map_err(|error| error.to_string())? == "Model" {
                    if belongs_any(node, players) { continue; }
                    candidates.push((node.address, name));
                    if candidates.len() > 64 {
                        return Err("SCP model limit exceeded".into());
                    }
                }
            }
            self.candidates = candidates;
            self.discovered_at = Some(Instant::now());
        }
        let mut actors = Vec::new();
        let mut present = HashSet::new();
        for (address, name) in &self.candidates {
            if players.contains(address) || belongs_any(Instance::new(process, *address), players) {
                continue;
            }
            let Some(mut actor) = actor(process, *address, name, workspace) else {
                continue;
            };
            if !self.present.contains(address) {
                self.generation = self.generation.wrapping_add(1).max(1);
                self.generations.insert(*address, self.generation);
            }
            actor.generation = self.generations.get(address).copied().unwrap_or(0);
            present.insert(*address);
            actors.push(actor);
        }
        self.generations.retain(|address, _| present.contains(address));
        self.present = present;
        Ok(actors)

    }
}

fn scp_name(name: &str) -> bool {

    name.to_ascii_lowercase().strip_prefix("scp")
        .map(|value| value.strip_prefix(['-', ' ']).unwrap_or(value))
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse::<u8>().ok())
        .is_some_and(|number| (1..=8).contains(&number))

}

fn belongs(instance: Instance<'_>, ancestor: usize) -> bool {

    belongs_any(instance, &[ancestor])

}

fn belongs_any(instance: Instance<'_>, ancestors: &[usize]) -> bool {

    let mut current = instance;
    for _ in 0..32 {
        let Some(parent) = current.parent().ok().flatten() else { return false };
        if ancestors.contains(&parent.address) { return true; }
        if parent.address == current.address { return false; }
        current = parent;
    }
    false

}

fn actor(process: &dyn ProcessIo, address: usize, name: &str, workspace: usize) -> Option<Actor> {

    let model = Instance::new(process, address);
    if model.class().ok()? != "Model" || model.name().ok()? != name || !belongs(model, workspace) {
        return None;
    }
    let mut geometry = Vec::new();
    for (part, _) in model.descendants_complete(256, 12).ok()? {
        let class = part.class().ok()?;
        if !matches!(class.as_str(), "Part" | "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart") {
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
        let position = part.position().ok()??;
        let rotation = part.rotation().ok()??;
        let size = part.size().ok()??;
        if !finite(position) || !finite(size) || !rotation.data.into_iter().all(f32::is_finite)
            || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0
            || size.x > 100.0 || size.y > 100.0 || size.z > 100.0
            || part.primitive().ok()? != Some(primitive) || !belongs(part, model.address)
        {
            return None;
        }
        geometry.push(WorldPartGeometry {
            address: part.address, position, rotation, size,
            authored_scale: None, mesh_id: None, mesh: None,
        });
        if geometry.len() > 64 { return None; }
    }
    geometry.first()?;
    if model.class().ok()? != "Model" || model.name().ok()? != name || !belongs(model, workspace) {
        return None;
    }
    Some(Actor { address, generation: 0, name: name.to_owned(), geometry: geometry.into() })

}

fn finite(point: Vec3) -> bool {

    [point.x, point.y, point.z].into_iter().all(|value| value.is_finite() && value.abs() < 100_000.0)

}

#[cfg(test)]
mod tests {
use super::scp_name;

#[test]
fn accepts_only_supported_scp_names() {

    for name in ["SCP-1", "scp2", "ScP 8", "SCP-01"] {
        assert!(scp_name(name), "{name}");
    }
    for name in ["SCP", "SCP-0", "SCP-9", "SCP-173", "SCP-1 Room"] {
        assert!(!scp_name(name), "{name}");
    }

}
}
}
mod worker {
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::games::game_runtime::GameModifierHost;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::services::players::PlayerRosterSnapshot;
use crate::shared::latest_slot::LatestSlot;

use super::{Snapshot, read::Reader};

#[derive(Clone)]
struct Request {
    data_model: usize,
    workspace: usize,
    character: usize,
    players: Vec<usize>,
}

#[derive(Default)]
struct Mailbox {
    requests: LatestSlot<Request>,
    result: LatestSlot<(usize, Snapshot)>,
}

pub(crate) struct Observer {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Observer {
    pub fn spawn(process: TargetProcess) -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let pending = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let alive = Arc::clone(&running);
        let worker = thread::Builder::new().name("a7omic-vd-npcs".into()).spawn(move || {
            let mut reader = Reader::default();
            while alive.load(Ordering::Acquire) {
                let Some(request) = pending.requests.wait(Duration::from_millis(100)) else { continue };
                if !alive.load(Ordering::Acquire) { break; }
                let mut snapshot = Snapshot {
                    workspace: request.workspace,
                    character: request.character,
                    ..Default::default()
                };
                let workspace = Instance::new(&process, request.workspace);
                let valid = workspace.parent().ok().flatten().is_some_and(|parent| {
                    parent.address == request.data_model && parent.class().ok().as_deref() == Some("DataModel")
                });
                if valid {
                    match reader.sample(&process, request.workspace, &request.players) {
                        Ok(actors) => snapshot.actors = actors.into(),
                        Err(error) => snapshot.error = Some(error),
                    }
                } else {
                    reader = Reader::default();
                    snapshot.error = Some("workspace identity changed".into());
                }
                snapshot.observed_at_ms = crate::shared::time::unix_ms();
                if alive.load(Ordering::Acquire) {
                    pending.result.publish((request.data_model, snapshot));
                }
            }
        }).map_err(|error| format!("SCP observer could not start: {error}"))?;
        Ok(Self { mailbox, running, worker: Some(worker) })

    }

    pub fn refresh(&self, host: &dyn GameModifierHost, character: usize, roster: &PlayerRosterSnapshot) -> Option<Snapshot> {

        let workspace = host.workspace();
        let data_model = host.data_model();
        if workspace == 0 || data_model == 0 || character == 0 {
            return Some(Snapshot::default());
        }
        let mut players = roster.players.iter().map(|player| player.character_address)
            .filter(|address| *address != 0).collect::<Vec<_>>();
        if !players.contains(&character) { players.push(character); }
        self.mailbox.requests.publish(Request { data_model, workspace, character, players });
        self.mailbox.result.take().filter(|(source, snapshot)| {
            *source == data_model && snapshot.workspace == workspace && snapshot.character == character
        }).map(|(_, snapshot)| snapshot)

    }

    pub fn stopped(&self) -> bool {

        self.worker.as_ref().is_none_or(JoinHandle::is_finished)

    }
}

impl Drop for Observer {
    fn drop(&mut self) {

        self.running.store(false, Ordering::Release);
        self.mailbox.requests.wake();
        drop(self.worker.take());

    }
}
}
pub(super) use worker::Observer;

#[derive(Clone, Debug)]
pub(super) struct Actor {
    pub address: usize,
    pub generation: u64,
    pub name: String,
    pub geometry: Arc<[WorldPartGeometry]>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Snapshot {
    pub workspace: usize,
    pub character: usize,
    pub observed_at_ms: u64,
    pub actors: Arc<[Actor]>,
    pub error: Option<String>,
}

impl Snapshot {
    pub fn current(&self, character: usize, now_ms: u64) -> bool {

        self.workspace != 0 && self.character == character && character != 0
            && self.observed_at_ms != 0 && self.observed_at_ms <= now_ms
            && now_ms - self.observed_at_ms <= 250
            && self.error.is_none()

    }

    pub fn status(&self, now_ms: u64) -> String {

        if let Some(error) = &self.error {
            return format!("SCP observation unavailable: {error}");
        }
        if !self.current(self.character, now_ms) {
            return "Waiting for current SCP models".into();
        }
        format!("{} current SCP models; allegiance is unknown", self.actors.len())

    }
}

pub(super) fn draw(
    commands: &mut Vec<DrawCommand>,
    snapshot: &Snapshot,
    character: usize,
    matrix: Mat4,
    bounds: WindowBounds,
    now_ms: u64,
) {

    if !snapshot.current(character, now_ms) {
        return;
    }
    let color = [225, 133, 220, 235];
    for actor in snapshot.actors.iter() {
        if actor.address == 0 || actor.generation == 0 {
            continue;
        }
        let Some((min, max)) = super::world_overlay::physical_bounds(&actor.geometry, matrix, bounds) else {
            continue;
        };
        if max.x <= 0.0 || max.y <= 0.0 || min.x >= bounds.width as f32 || min.y >= bounds.height as f32 {
            continue;
        }
        commands.push(DrawCommand::Rect { min, max, color, thickness: 1.5 });
        commands.push(DrawCommand::TextLine {
            position: Vec2 { x: (min.x + max.x) * 0.5, y: min.y - 4.0 },
            segments: vec![TextSegment { text: actor.name.clone(), color }],
            size: 13.0,
            font: TextFont::InterMedium,
            centered: true,
            outline: true,
        });
    }

}

}

mod __external_features {
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;

use crate::games::game_runtime::GameModifierHost;
use crate::services::players::{PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{WorldEntityKind, WorldSnapshot};
use crate::shared::frame::DepthMesh;

const __mechanic_max_age_ms: u64 = 100;

mod npc_features {
use super::*;
use super::super::__npc;

impl Features {
    pub(crate) fn npcs(&self) -> &__npc::Snapshot {

        &self.npcs

    }

    pub(super) fn update_npcs(
        &mut self,
        host: &dyn GameModifierHost,
        enabled: bool,
        local: Option<&PlayerSnapshot>,
        roster: &PlayerRosterSnapshot,
    ) {

        let character = local.map_or(0, |local| local.character_address);
        if !enabled || character == 0 {
            self.npc_observer = None;
            self.npcs = Default::default();
            return;
        }
        if self.npc_observer.as_ref().is_some_and(__npc::Observer::stopped) {
            self.npc_observer = None;
        }
        if self.npcs.character != character || self.npcs.workspace != host.workspace() {
            self.npcs = Default::default();
        }
        if self.npc_observer.is_none() {
            match host.clone_reader().and_then(__npc::Observer::spawn) {
                Ok(observer) => self.npc_observer = Some(observer),
                Err(error) => {
                    self.npcs = __npc::Snapshot { error: Some(error), ..Default::default() };
                    return;
                }
            }
        }
        if let Some(snapshot) = self.npc_observer.as_ref().and_then(|observer| observer.refresh(host, character, roster)) {
            self.npcs = snapshot;
        }

    }
}
}

mod cure_features {
use super::*;
use super::super::__cure_predictor::{self as predictor, GeometryInput, GeometryKind, GeometryProvenance};

impl Features {
    pub(crate) fn cure_observed(&self) -> bool {

        self.mechanic.cure.as_ref().is_some_and(|request| request.current(crate::shared::time::unix_ms()))

    }

    pub(super) fn update_cure(
        &mut self,
        enabled: bool,
        local: Option<&PlayerSnapshot>,
        world: Option<&WorldSnapshot>,
        depth: Arc<[DepthMesh]>,
        depth_observed_at: Option<Instant>,
        now: Instant,
        now_ms: u64,
    ) {

        if !enabled {
            self.clear_cure();
            return;
        }
        let Some(local) = local else {
            self.clear_cure();
            return;
        };
        let Some(request) = self.mechanic.cure.as_ref().filter(|request| {
            self.mechanic.source_character == local.character_address
                && self.mechanic.source_data_model != 0
                && request.sample.identity.owner_character == local.character_address
                && request.sample.identity.owner_generation == local.key.generation
                && super::super::player_role::detect_player_role(local)
                    == super::super::player_role::ViolenceDistrictRole::Killer
                && request.current(now_ms)
        }).cloned() else {
            self.clear_cure();
            return;
        };
        let Some((world, observed_at)) = world.zip(depth_observed_at).filter(|(world, at)| {
            world.fresh(now_ms) && super::super::__chase_source::geometry_fresh(*at, now)
        }) else {
            self.clear_cure();
            self.cure_error = Some(predictor::Unavailable::WorldState.message().into());
            return;
        };
        if self.cure_depth.as_ref().is_none_or(|(previous, at, _)| {
            !Arc::ptr_eq(previous, &depth) || *at != observed_at
        }) {
            self.cure_depth_generation = self.cure_depth_generation.wrapping_add(1).max(1);
            let clock = Instant::now();
            let wall_ms = crate::shared::time::unix_ms();
            let captured_at_ms = wall_ms.saturating_sub(
                clock.saturating_duration_since(observed_at).as_millis().min(u64::MAX as u128) as u64,
            );
            self.cure_depth = Some((Arc::clone(&depth), observed_at, captured_at_ms));
        }
        let geometry = GeometryInput {
            depth,
            world: world.clone(),
            provenance: GeometryProvenance {
                kind: GeometryKind::VisualEstimate,
                depth_generation: self.cure_depth_generation,
                depth_captured_at_ms: self.cure_depth.as_ref().expect("cure geometry was observed").2,
                world_sequence: world.sequence,
                world_captured_at_ms: world.updated_at_ms,
            },
        };
        if self.cure_worker.as_ref().is_some_and(predictor::Worker::stopped) {
            self.cure_worker = None;
            self.cure_prediction = None;
        }
        if self.cure_worker.is_none() {
            match predictor::Worker::spawn() {
                Ok(worker) => self.cure_worker = Some(worker),
                Err(error) => {
                    self.cure_error = Some(error);
                    return;
                }
            }
        }
        let worker = self.cure_worker.as_ref().expect("cure worker was initialized");
        if self.cure_source.as_ref().is_none_or(|(previous, previous_geometry)| {
            *previous != request || previous_geometry.provenance != geometry.provenance
        }) {
            worker.submit(request.clone(), geometry.clone(), now_ms);
            self.cure_error = None;
            self.cure_source = Some((request.clone(), geometry.clone()));
        }
        if let Some(result) = worker.take(&request, geometry.provenance, now_ms) {
            match result {
                Ok(prediction) => {
                    self.cure_prediction = Some(prediction);
                    self.cure_error = None;
                }
                Err(error) => {
                    self.cure_prediction = None;
                    self.cure_error = Some(error.message().into());
                }
            }
        }
        if self.cure_prediction.as_ref().is_some_and(|prediction| {
            !prediction.current_for(&request, geometry.provenance, now_ms)
        }) {
            self.cure_prediction = None;
        }

    }

    pub(crate) fn cure(
        &self,
        local: &PlayerSnapshot,
        world: &WorldSnapshot,
        depth: &Arc<[DepthMesh]>,
        now_ms: u64,
    ) -> Option<(&predictor::Prediction, &predictor::PredictionRequest, GeometryProvenance)> {

        let prediction = self.cure_prediction.as_ref()?;
        let (request, geometry) = self.cure_source.as_ref()?;
        (local.character_address == self.mechanic.source_character
            && local.character_address == prediction.identity.owner_character
            && local.key.generation == prediction.identity.owner_generation
            && world.sequence == geometry.provenance.world_sequence
            && world.fresh(now_ms)
            && Arc::ptr_eq(depth, &geometry.depth)
            && prediction.current_for(request, geometry.provenance, now_ms))
        .then_some((prediction, request, geometry.provenance))

    }

    pub(super) fn cure_status(&self) -> String {

        if let Some(error) = self.cure_error.as_ref() {
            return error.clone();
        }
        if let Some((request, geometry)) = self.cure_source.as_ref()
            && request.current(crate::shared::time::unix_ms())
        {
            return if self.cure_prediction.as_ref().is_some_and(|prediction| {
                prediction.current_for(request, geometry.provenance, crate::shared::time::unix_ms())
            }) {
                "Current visual flask impact estimate".into()
            } else {
                "Computing the current observed flask path".into()
            };
        }
        self.killer_status(super::super::__mechanic_observer::Killer::Cure)

    }

    pub(super) fn clear_cure(&mut self) {

        self.cure_worker = None;
        self.cure_source = None;
        self.cure_prediction = None;
        self.cure_error = None;
        self.cure_depth = None;

    }
}

}

mod killer_features {
use super::*;
use super::super::__killer_assists::{self as assists, ControlOutput, ControlState, HiddenOutput, SourceKey, StalkerOutput, Target, Unavailable};
use crate::games::game_runtime::GameFrameSource;

#[derive(Default)]
pub(super) struct Controls {
    stalker: assists::StalkerController,
    hidden: assists::HiddenController,
    stalker_request: Request,
    hidden_request: Request,
    stalker_output: Option<ControlOutput<StalkerOutput>>,
    hidden_output: Option<ControlOutput<HiddenOutput>>,
    stalker_at_ms: u64,
    hidden_at_ms: u64,
}

#[derive(Default)]
struct Request {
    source: Option<(usize, crate::services::players::PlayerKey, usize, u16, bool)>,
    generation: u64,
}

impl Request {
    fn control(
        &mut self,
        data_model: usize,
        local: &PlayerSnapshot,
        key: u16,
        enabled: bool,
        held: bool,
        focused: bool,
    ) -> ControlState {

        let source = (data_model, local.key, local.character_address, key, enabled && held);
        if self.source != Some(source) {
            self.source = Some(source);
            self.generation = self.generation.wrapping_add(1).max(1);
        }
        ControlState {
            request: SourceKey { address: local.character_address, generation: self.generation },
            enabled,
            held,
            focused,
            // no measured camera response or shared input lease is bound yet.
            input_available: false,
        }

    }
}

impl Features {
    pub(crate) fn pause_killers(&mut self) {

        self.controls.stalker_request.source = None;
        self.controls.hidden_request.source = None;
        self.controls.stalker_output = Some(self.controls.stalker.clear(Unavailable::Focus));
        self.controls.hidden_output = Some(self.controls.hidden.clear(Unavailable::Focus));

    }

    pub(crate) fn killer_roster_needed(&self, config: Config) -> bool {

        fresh(self.mechanic.updated_at_ms, crate::shared::time::unix_ms())
            && ((config.stalker && self.mechanic.stalker.identity.is_some())
                || (config.hidden && self.mechanic.hidden.is_some()))

    }

    pub(crate) fn update_killers(
        &mut self,
        host: &mut dyn GameModifierHost,
        config: Config,
        view: Option<&(GameFrameSource, Instant)>,
        focused: bool,
        now_ms: u64,
    ) {

        if !config.stalker && !config.hidden {
            self.controls = Default::default();
            return;
        }
        let Some(local) = host.local_snapshot() else {
            self.controls.stalker_request.source = None;
            self.controls.hidden_request.source = None;
            self.controls.stalker_output = Some(self.controls.stalker.clear(Unavailable::LocalState));
            self.controls.hidden_output = Some(self.controls.hidden.clear(Unavailable::LocalState));
            return;
        };
        let Some((view, _)) = view.filter(|(view, at)| {
            Instant::now().checked_duration_since(*at).is_some_and(|age| age.as_millis() <= 100)
                && view.profile == crate::state::GameProfile::ViolenceDistrict
                && view.local_player.as_ref().is_some_and(|player| {
                    player.key == local.key && player.character_address == local.character_address
                })
        }) else {
            self.controls.stalker_output = Some(self.controls.stalker.clear(Unavailable::View));
            self.controls.hidden_output = Some(self.controls.hidden.clear(Unavailable::View));
            return;
        };
        let local = view.local_player.as_deref().expect("accepted view has a local player");
        let roster = &view.roster;
        let source_current = self.mechanic.source_data_model == host.data_model()
            && self.mechanic.source_character == local.character_address
            && fresh(self.mechanic.updated_at_ms, now_ms);
        let stalker_control = self.controls.stalker_request.control(
            host.data_model(), local, config.stalker_key, config.stalker,
            config.stalker_key != 0 && host.key_pressed(config.stalker_key), focused,
        );
        let hidden_control = self.controls.hidden_request.control(
            host.data_model(), local, config.hidden_key, config.hidden,
            config.hidden_key != 0 && host.key_pressed(config.hidden_key), focused,
        );
        let stalker = self.controls.stalker.update(
            local, roster, stalker_control,
            if source_current { self.mechanic.stalker } else { Default::default() }, now_ms,
        );
        let hidden = self.controls.hidden.update(
            local, roster, hidden_control,
            source_current.then_some(self.mechanic.hidden).flatten(), now_ms,
        );
        self.controls.stalker_output = Some(stalker);
        self.controls.hidden_output = Some(hidden);
        let evidence = self.mechanic.stalker;
        self.controls.stalker_at_ms = oldest([
            evidence.identity.map(|value| value.captured_at_ms),
            evidence.phase.map(|value| value.captured_at_ms),
            evidence.progress.map(|value| value.captured_at_ms),
            evidence.resource.map(|value| value.captured_at_ms),
            evidence.resource_available.map(|value| value.captured_at_ms),
            evidence.view.map(|value| value.captured_at_ms),
        ]).min(self.mechanic.updated_at_ms);
        self.controls.hidden_at_ms = match self.mechanic.hidden {
            Some(assists::HiddenEvidence::Mark(evidence)) => oldest([
                evidence.identity.map(|value| value.captured_at_ms),
                evidence.phase.map(|value| value.captured_at_ms),
                evidence.view.map(|value| value.captured_at_ms),
            ]),
            Some(assists::HiddenEvidence::Leap(evidence)) => oldest([
                evidence.identity.map(|value| value.captured_at_ms),
                evidence.phase.map(|value| value.captured_at_ms),
                evidence.view.map(|value| value.captured_at_ms),
                evidence.landing.map(|value| value.captured_at_ms),
            ]),
            None => 0,
        }.min(self.mechanic.updated_at_ms);

    }

    pub(crate) fn killer_targets(
        &self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        now_ms: u64,
    ) -> (Option<Target>, Option<HiddenOutput>) {

        if self.mechanic.source_character != local.character_address
            || !super::super::__action_types::fresh_state(local.state_updated_at_ms, now_ms)
            || !super::super::player_role::can_act(local)
            || super::super::player_role::detect_player_role(local) != super::super::player_role::ViolenceDistrictRole::Killer
        {
            return (None, None);
        }
        let stalker = self.controls.stalker_output.and_then(|result| match result {
            ControlOutput::Guide { attempt, output } | ControlOutput::Preview { attempt, output }
                if attempt.local == local.key && attempt.data_model == self.mechanic.source_data_model
                    && fresh(self.controls.stalker_at_ms, now_ms) => current_target(output.target, roster, now_ms),
            _ => None,
        });
        let hidden = self.controls.hidden_output.and_then(|result| match result {
            ControlOutput::Guide { attempt, output } | ControlOutput::Preview { attempt, output }
                if attempt.local == local.key && attempt.data_model == self.mechanic.source_data_model
                    && fresh(self.controls.hidden_at_ms, now_ms) => {
                    match output {
                        HiddenOutput::Mark(target) => current_target(target, roster, now_ms).map(HiddenOutput::Mark),
                        HiddenOutput::Leap { captured_at_ms, .. } => fresh(captured_at_ms, now_ms).then_some(output),
                    }
                }
            _ => None,
        });
        (stalker, hidden)

    }

    pub(super) fn stalker_status(&self) -> String {

        match self.controls.stalker_output {
            Some(ControlOutput::Clear { reason, .. }) if reason != Unavailable::Identity => reason.stalker_message().into(),
            Some(ControlOutput::Preview { .. }) if fresh(self.controls.stalker_at_ms, crate::shared::time::unix_ms()) => "Observed Stalker preview; camera response is uncalibrated".into(),
            _ => self.killer_status(super::super::__mechanic_observer::Killer::Stalker),
        }

    }

    pub(super) fn hidden_status(&self) -> String {

        match self.controls.hidden_output {
            Some(ControlOutput::Clear { reason, .. }) if reason != Unavailable::Identity => reason.hidden_message().into(),
            Some(ControlOutput::Preview { output: HiddenOutput::Mark(_), .. }) if fresh(self.controls.hidden_at_ms, crate::shared::time::unix_ms()) => "Observed Hidden Mark preview; camera response is uncalibrated".into(),
            Some(ControlOutput::Preview { output: HiddenOutput::Leap { .. }, .. }) if fresh(self.controls.hidden_at_ms, crate::shared::time::unix_ms()) => "Hidden landing preview; steering is unverified".into(),
            _ => self.killer_status(super::super::__mechanic_observer::Killer::Hidden),
        }

    }
}

fn current_target(mut target: Target, roster: &PlayerRosterSnapshot, now_ms: u64) -> Option<Target> {

    let name = match target.part {
        assists::TargetPart::Head => "Head",
        assists::TargetPart::UpperTorso => "UpperTorso",
        assists::TargetPart::Torso => "Torso",
        assists::TargetPart::HumanoidRootPart => "HumanoidRootPart",
    };
    if !fresh(roster.updated_at_ms, now_ms) {
        return None;
    }
    let player = roster.players.iter().find(|player| {
        player.key == target.key && player.character_address == target.character
            && player.sequence == roster.sequence && fresh(player.updated_at_ms, now_ms)
            && super::super::__action_types::fresh_state(player.state_updated_at_ms, now_ms)
            && super::super::player_role::can_act(player)
            && super::super::player_role::detect_player_role(player) == super::super::player_role::ViolenceDistrictRole::Survivor
            && player.part_visibility.get(name) == Some(&true)
    })?;
    // keep the bound part, but present its newest observed position.
    let point = *player.parts.get(name)?;
    if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {
        return None;
    }
    target.point = point;
    Some(target)

}

fn fresh(at_ms: u64, now_ms: u64) -> bool {

    at_ms != 0 && at_ms <= now_ms && now_ms - at_ms <= 100

}

fn oldest<const N: usize>(times: [Option<u64>; N]) -> u64 {

    times.into_iter().map(|time| time.unwrap_or(0)).min().unwrap_or(0)

}

}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Config {
    pub(crate) round: bool,
    pub(crate) chase: bool,
    pub(crate) stalker: bool,
    pub(crate) stalker_key: u16,
    pub(crate) cure: bool,
    pub(crate) hidden: bool,
    pub(crate) hidden_key: u16,
    pub(crate) ability_hazard: bool,
    pub(crate) npc: bool,
}

impl Config {
    pub(crate) fn any(self) -> bool {
        self.round || self.chase || self.stalker || self.cure || self.hidden || self.ability_hazard || self.npc
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct State {
    pub(crate) round_status: String,
    pub(crate) chase_assist: String,
    pub(crate) stalker_assist: String,
    pub(crate) cure_predictor: String,
    pub(crate) hidden_assist: String,
    pub(crate) ability_hazard_esp: String,
    pub(crate) scp_esp: String,
}

#[derive(Default)]
pub(crate) struct Features {
    controls: killer_features::Controls,
    mechanic_observer: Option<super::__mechanic_observer::Observer>,
    mechanic: super::__mechanic_observer::Snapshot,
    mechanic_error: Option<String>,
    chase_worker: Option<super::__chase_assist::Worker>,
    chase_request: u64,
    chase_source: Option<(usize, u64, u64, u64, usize, u64, Instant)>,
    chase: Option<super::__chase_assist::Recommendation>,
    chase_evidence: Option<super::__chase_assist::Request>,
    chase_unavailable: Option<super::__chase_assist::Unavailable>,
    chase_error: Option<String>,
    cure_worker: Option<super::__cure_predictor::Worker>,
    cure_source: Option<(super::__cure_predictor::PredictionRequest, super::__cure_predictor::GeometryInput)>,
    cure_prediction: Option<super::__cure_predictor::Prediction>,
    cure_error: Option<String>,
    cure_depth: Option<(Arc<[DepthMesh]>, Instant, u64)>,
    cure_depth_generation: u64,
    hazard_observer: Option<super::__ability_hazard::Observer>,
    hazards: super::__ability_hazard::Snapshot,
    npc_observer: Option<super::__npc::Observer>,
    npcs: super::__npc::Snapshot,
}

impl Features {
    pub(crate) fn update(
        &mut self,
        host: &dyn GameModifierHost,
        config: Config,
        local: Option<Arc<PlayerSnapshot>>,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        depth: Arc<[DepthMesh]>,
        depth_observed_at: Option<Instant>,
        now: Instant,
        now_ms: u64,
    ) {
        if !config.any() {
            self.clear();
            return;
        }
        self.update_mechanic(
            host,
            local.as_deref(),
            config.round,
            config.stalker || config.cure || config.hidden,
            config.hidden,
            config.chase,
            now,
        );
        self.update_npcs(host, config.npc, local.as_deref(), roster);
        self.update_hazards(host, config.ability_hazard);
        self.update_cure(
            config.cure, local.as_deref(), world, Arc::clone(&depth), depth_observed_at,
            now, now_ms,
        );
        self.update_chase(
            config.chase,
            local,
            roster,
            world,
            depth,
            depth_observed_at,
            now_ms,
        );
    }

    pub(crate) fn state(&self, config: Config) -> State {
        State {
            round_status: if config.round {
                self.round_label(crate::shared::time::unix_ms()).unwrap_or_else(|| "Waiting for the current visible round HUD".into())
            } else {
                "Off".into()
            },
            scp_esp: if config.npc {
                self.npcs.status(crate::shared::time::unix_ms())
            } else {
                "Off".into()
            },
            chase_assist: if config.chase {
                self.chase_status()
            } else {
                "Off".to_string()
            },
            stalker_assist: if config.stalker {
                self.stalker_status()
            } else {
                "Off".to_string()
            },
            cure_predictor: if config.cure {
                self.cure_status()
            } else {
                "Off".to_string()
            },
            hidden_assist: if config.hidden {
                self.hidden_status()
            } else {
                "Off".to_string()
            },
            ability_hazard_esp: if config.ability_hazard {
                self.hazards.status(crate::shared::time::unix_ms())
            } else {
                "Off".to_string()
            },
        }
    }

    pub(crate) fn mechanic(&self) -> &super::__mechanic_observer::Snapshot {
        &self.mechanic
    }

    pub(crate) fn round_label(&self, now_ms: u64) -> Option<String> {

        if self.mechanic.source_character == 0 || self.mechanic.source_data_model == 0
            || self.mechanic.updated_at_ms == 0 || self.mechanic.updated_at_ms > now_ms
            || now_ms - self.mechanic.updated_at_ms > __mechanic_max_age_ms
        {
            return None;
        }
        self.mechanic.round?.label()

    }

    pub(crate) fn chase(
        &self,
        local: &PlayerSnapshot,
        roster: &PlayerRosterSnapshot,
        world: &WorldSnapshot,
        depth: &Arc<[DepthMesh]>,
        now_ms: u64,
    ) -> Option<super::__chase_assist::Recommendation> {
        let recommendation = self.chase.as_ref()?;
        let source = self.chase_evidence.as_ref()?;
        (self.mechanic.chased == Some(true)
            && source.source_data_model == self.mechanic.source_data_model
            && self.mechanic.source_character == local.character_address
            && self.mechanic.updated_at_ms <= now_ms
            && now_ms - self.mechanic.updated_at_ms <= __mechanic_max_age_ms
            && super::__chase_source::valid(source, local, roster, world, depth, self.mechanic.support, now_ms))
        .then(|| recommendation.clone())
    }

    pub(crate) fn hazards(&self) -> &super::__ability_hazard::Snapshot {
        &self.hazards
    }

    pub(crate) fn set_hazards(&mut self, snapshot: super::__ability_hazard::Snapshot) {
        self.hazards = snapshot;
    }

    pub(crate) fn clear(&mut self) {
        self.controls = Default::default();
        self.mechanic_observer = None;
        self.mechanic = super::__mechanic_observer::Snapshot::default();
        self.mechanic_error = None;
        self.clear_chase();
        self.clear_cure();
        self.hazard_observer = None;
        self.hazards = super::__ability_hazard::Snapshot::default();
        self.npc_observer = None;
        self.npcs = Default::default();
    }

    fn update_mechanic(
        &mut self,
        host: &dyn GameModifierHost,
        local: Option<&PlayerSnapshot>,
        round: bool,
        killers: bool,
        hidden: bool,
        chase: bool,
        now: Instant,
    ) {
        if self
            .mechanic_observer
            .as_ref()
            .is_some_and(super::__mechanic_observer::Observer::stopped)
        {
            self.mechanic_observer = None;
        }
        if self.mechanic_observer.is_none() {
            match host
                .clone_reader()
                .and_then(super::__mechanic_observer::Observer::spawn)
            {
                Ok(observer) => {
                    self.mechanic_observer = Some(observer);
                    self.mechanic_error = None;
                }
                Err(error) => {
                    self.mechanic_error = Some(error);
                    return;
                }
            }
        }
        let character = local.map_or(0, |local| local.character_address);
        if host.data_model() == 0
            || character == 0
            || self.mechanic.source_data_model != host.data_model()
            || self.mechanic.source_character != character
        {
            self.mechanic = super::__mechanic_observer::Snapshot::default();
            self.mechanic_error = None;
        }
        if !hidden {
            self.mechanic.hidden_animations = None;
        }
        if !chase {
            self.mechanic.support = None;
        }
        if !killers {
            self.mechanic.killer_templates = Default::default();
        }
        if let Some(result) = self
            .mechanic_observer
            .as_mut()
            .and_then(|observer| observer.refresh(
                host, character, round, killers, hidden,
                local.filter(|_| chase).map(|local| local.key), now,
            ))
        {
            match result {
                Ok(snapshot) => {
                    self.mechanic = snapshot;
                    self.mechanic_error = None;
                }
                Err(error) => {
                    self.mechanic = super::__mechanic_observer::Snapshot::default();
                    self.mechanic_error = Some(error);
                }
            }
        }
    }

    fn update_hazards(&mut self, host: &dyn GameModifierHost, enabled: bool) {

        if !enabled {
            self.hazard_observer = None;
            self.hazards = Default::default();
            return;
        }
        if (self.hazards.source_data_model != 0
            && self.hazards.source_data_model != host.data_model())
            || (self.hazards.source_workspace != 0
                && self.hazards.source_workspace != host.workspace())
        {
            self.hazards = Default::default();
        }
        if self
            .hazard_observer
            .as_ref()
            .is_some_and(super::__ability_hazard::Observer::stopped)
        {
            self.hazard_observer = None;
            self.hazards = super::__ability_hazard::Snapshot {
                unavailable: Some("Observed hazard worker stopped".into()),
                ..Default::default()
            };
        }
        if self.hazard_observer.is_none() {
            match host
                .clone_reader()
                .and_then(super::__ability_hazard::Observer::spawn)
            {
                Ok(observer) => self.hazard_observer = Some(observer),
                Err(error) => {
                    self.hazards = super::__ability_hazard::Snapshot {
                        unavailable: Some(error.into()),
                        ..Default::default()
                    };
                    return;
                }
            }
        }
        if let Some(snapshot) = self
            .hazard_observer
            .as_ref()
            .and_then(|observer| observer.refresh(host))
        {
            self.hazards = snapshot;
        }

    }

    #[allow(clippy::too_many_arguments)]
    fn update_chase(
        &mut self,
        enabled: bool,
        local: Option<Arc<PlayerSnapshot>>,
        roster: &PlayerRosterSnapshot,
        world: Option<&WorldSnapshot>,
        depth: Arc<[DepthMesh]>,
        depth_observed_at: Option<Instant>,
        now_ms: u64,
    ) {
        if !enabled {
            self.clear_chase();
            return;
        }
        if self
            .chase_worker
            .as_ref()
            .is_some_and(super::__chase_assist::Worker::stopped)
        {
            self.chase_worker = None;
            self.chase_error = Some("Chase route worker stopped".to_string());
        }
        if self.chase_worker.is_none() {
            match super::__chase_assist::Worker::spawn() {
                Ok(worker) => {
                    self.chase_worker = Some(worker);
                    self.chase_error = None;
                }
                Err(error) => {
                    self.chase_error = Some(error);
                    return;
                }
            }
        }
        let Some(local) = local else {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::LocalState);
            return;
        };
        let Some(world) = world else {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::WorldState);
            return;
        };
        let Some(depth_observed_at) = depth_observed_at.filter(|observed_at| {
            super::__chase_source::geometry_fresh(*observed_at, Instant::now())
        }) else {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::RouteGeometry);
            return;
        };
        if self.mechanic.source_character != local.character_address {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::LocalState);
            return;
        }
        if self.mechanic.source_data_model == 0
            || self.mechanic.updated_at_ms == 0
            || self.mechanic.updated_at_ms > now_ms
            || now_ms - self.mechanic.updated_at_ms > __mechanic_max_age_ms
        {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::NotChased);
            return;
        }
        if self.mechanic.chased != Some(true) {
            self.clear_chase();
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::NotChased);
            return;
        }
        let source = (
            self.mechanic.source_data_model,
            local.sequence,
            roster.sequence,
            world.sequence,
            depth.as_ptr() as usize,
            self.mechanic.updated_at_ms,
            depth_observed_at,
        );
        if self.chase_source != Some(source) {
            self.chase_source = Some(source);
            let request = super::__chase_assist::Request {
                source_data_model: self.mechanic.source_data_model,
                local: Arc::clone(&local),
                roster: roster.clone(),
                world: world.clone(),
                depth: Arc::clone(&depth),
                depth_observed_at,
                chased: self.mechanic.chased,
                mechanic_updated_at_ms: self.mechanic.updated_at_ms,
                support: self.mechanic.support,
                now_ms,
            };
            if let Some(worker) = self.chase_worker.as_mut() {
                self.chase_request = worker.submit(request);
            }
        }
        if let Some((_sequence, completion)) = self
            .chase_worker
            .as_ref()
            .and_then(super::__chase_assist::Worker::take)
            && completion.source.source_data_model == self.mechanic.source_data_model
            && super::__chase_source::valid(
                &completion.source,
                &local,
                roster,
                world,
                &depth,
                self.mechanic.support,
                now_ms,
            )
        {
            self.chase_evidence = Some(completion.source);
            match completion.result {
                Ok(recommendation) => {
                    self.chase = Some(recommendation);
                    self.chase_unavailable = None;
                    self.chase_error = None;
                }
                Err(unavailable) => {
                    self.chase = None;
                    self.chase_unavailable = Some(unavailable);
                }
            }
        }
        if self.chase.is_some() && self.chase(&local, roster, world, &depth, now_ms).is_none() {
            self.chase = None;
            self.chase_evidence = None;
            self.chase_unavailable = Some(super::__chase_assist::Unavailable::WorldState);
        }
    }

    fn chase_status(&self) -> String {
        if let Some(error) = self
            .mechanic_error
            .as_deref()
            .or(self.chase_error.as_deref())
        {
            return format!("Observer unavailable: {error}");
        }
        if let Some(recommendation) = self.chase.as_ref().filter(|recommendation| {
            let now_ms = crate::shared::time::unix_ms();
            recommendation.captured_at_ms != 0
                && recommendation.captured_at_ms <= now_ms
                && now_ms - recommendation.captured_at_ms <= __mechanic_max_age_ms
        }) {
            let kind = match recommendation.kind {
                WorldEntityKind::Pallet => "pallet",
                WorldEntityKind::Window => "window",
                _ => "resource",
            };
            return format!(
                "Visual {kind} route estimate with +{:.1}s estimated interception margin",
                recommendation.margin_seconds
            );
        }
        self.chase_unavailable.map_or_else(
            || "Checking observed route geometry".to_string(),
            |unavailable| unavailable.message().to_string(),
        )
    }

    fn killer_status(&self, killer: super::__mechanic_observer::Killer) -> String {
        self.mechanic_error.as_deref().map_or_else(
            || self.mechanic.feature_note(killer).to_string(),
            |error| format!("Observer unavailable: {error}"),
        )
    }

    fn clear_chase(&mut self) {
        if let Some(worker) = self.chase_worker.as_mut() {
            worker.cancel();
        }
        self.chase_request = 0;
        self.chase_source = None;
        self.chase = None;
        self.chase_evidence = None;
        self.chase_unavailable = None;
        self.chase_error = None;
    }
}

#[cfg(test)]
mod tests {
use super::*;

#[test]
fn all_features_are_off_by_default() {
    let features = Features::default();
    let state = features.state(Config::default());

    assert_eq!(state.chase_assist, "Off");
    assert_eq!(state.stalker_assist, "Off");
    assert_eq!(state.cure_predictor, "Off");
    assert_eq!(state.hidden_assist, "Off");
    assert_eq!(state.ability_hazard_esp, "Off");
    assert_eq!(state.round_status, "Off");
}

#[test]
fn round_overlay_rejects_expired_future_or_missing_identity() {

    let mut features = Features::default();
    features.mechanic = super::super::__mechanic_observer::Snapshot {
        source_character: 10,
        source_data_model: 20,
        updated_at_ms: 1_000,
        round: Some(super::super::__action_prompt::round::Round { generators: Some(5), seconds: Some(552) }),
        ..Default::default()
    };
    assert_eq!(features.round_label(1_100).as_deref(), Some("Generators 5 · 09:12"));
    assert_eq!(features.round_label(1_101), None);
    assert_eq!(features.round_label(999), None);
    features.mechanic.source_character = 0;
    assert_eq!(features.round_label(1_000), None);
    features.clear();
    assert_eq!(features.round_label(1_000), None);

}

#[test]
fn identity_without_a_current_source_never_becomes_ability_activation() {
    let features = Features {
        mechanic: super::super::__mechanic_observer::Snapshot {
            killer: Some(super::super::__mechanic_observer::Killer::Stalker),
            ..Default::default()
        },
        ..Default::default()
    };
    let state = features.state(Config {
        stalker: true,
        cure: true,
        ..Default::default()
    });

    assert_eq!(
        state.stalker_assist,
        "Waiting for a current live Killer identity observation"
    );
    assert_eq!(
        state.cure_predictor,
        "Waiting for a current live Killer identity observation"
    );
}

#[test]
fn hazard_esp_reports_the_missing_schema_instead_of_relabeling_names() {
    let features = Features::default();
    let state = features.state(Config {
        ability_hazard: true,
        ..Default::default()
    });

    assert_eq!(
        state.ability_hazard_esp,
        "Waiting for a current observed hazard model"
    );
}

#[test]
fn external_observation_uses_fresh_roster_cadence_without_claiming_input() {
    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.chase_assist = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(demand.full_skeleton);
    assert!(demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);
}

#[test]
fn dormant_external_toggles_do_not_request_full_rate_player_work() {
    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.stalker_assist = true;
    settings.violence_district.external.cure_predictor = true;
    settings.violence_district.external.hidden_assist = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(!demand.full_skeleton);
    assert!(!demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);
}

#[test]
fn observed_hazard_models_request_full_rate_presentation_without_input_or_skeleton_work() {

    let runtime = super::super::Runtime::default();
    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.external.ability_hazard_esp = true;

    let demand = super::super::game_demand(&runtime, &settings);

    assert!(!demand.full_skeleton);
    assert!(demand.full_rate_control);
    assert!(!demand.input_busy);
    assert!(!demand.camera_busy);

}

#[test]
fn clearing_chase_cancels_but_keeps_the_worker_for_reuse() {
    let mut features = Features {
        chase_worker: Some(super::super::__chase_assist::Worker::spawn().expect("chase worker")),
        chase_request: 7,
        chase_source: Some((1, 2, 3, 4, 5, 6, Instant::now())),
        ..Default::default()
    };

    features.clear_chase();

    assert!(features.chase_worker.is_some());
    assert_eq!(features.chase_request, 0);
    assert_eq!(features.chase_source, None);
}

#[test]
fn a_completed_route_reaches_presentation_after_a_new_motion_publication() {
    let source = super::super::__chase_assist::tests::request(false);
    let mut features = Features {
        mechanic: super::super::__mechanic_observer::Snapshot {
            source_data_model: source.source_data_model,
            source_character: source.local.character_address,
            chased: Some(true),
            updated_at_ms: source.now_ms,
            support: source.support,
            ..Default::default()
        },
        chase_worker: Some(super::super::__chase_assist::Worker::completed_for_test(
            source.clone(),
        )),
        ..Default::default()
    };
    let mut current = source.clone();
    current.roster.sequence += 1;
    current.roster.updated_at_ms += 1;
    for player in Arc::make_mut(&mut current.roster.players) {
        player.sequence = current.roster.sequence;
        player.updated_at_ms = current.roster.updated_at_ms;
    }
    Arc::make_mut(&mut current.local).sequence += 1;
    current.world.sequence += 1;
    current.world.updated_at_ms += 1;
    current.world.entities = Arc::from(current.world.entities.to_vec());
    let now_ms = source.now_ms + 1;
    features.update_chase(
        true,
        Some(Arc::clone(&current.local)),
        &current.roster,
        Some(&current.world),
        Arc::clone(&current.depth),
        Some(current.depth_observed_at),
        now_ms,
    );
    let recommendation = features
        .chase(
            &current.local,
            &current.roster,
            &current.world,
            &current.depth,
            now_ms,
        )
        .expect("completed route survived the newer request");
    assert_eq!(recommendation.key.address, 40);
    assert_eq!(recommendation.captured_at_ms, source.now_ms);
    let mut frame = crate::shared::frame::RenderFrame::default();
    super::super::__external_render::chase(
        &mut frame,
        &recommendation,
        &current.local,
        Some(true),
        source.source_data_model,
        crate::shared::shared_math::Mat4 {
            data: [
                0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        },
        crate::process::WindowBounds {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        },
        now_ms,
    );
    assert_eq!(frame.commands.len(), 3);
    assert!(
        features
            .chase(
                &current.local,
                &current.roster,
                &current.world,
                &current.depth,
                source.now_ms + 101
            )
            .is_none()
    );
    features.update_chase(
        false,
        Some(Arc::clone(&current.local)),
        &current.roster,
        Some(&current.world),
        Arc::clone(&current.depth),
        Some(current.depth_observed_at),
        now_ms,
    );
    assert!(features.chase.is_none());
    assert!(features.chase_evidence.is_none());
}

#[test]
fn chase_requires_current_source_geometry_even_when_filtered_meshes_remain_cached() {
    let source = super::super::__chase_assist::tests::request(false);
    let mut features = Features {
        mechanic: super::super::__mechanic_observer::Snapshot {
            source_data_model: source.source_data_model,
            source_character: source.local.character_address,
            chased: Some(true),
            updated_at_ms: source.now_ms,
            support: source.support,
            ..Default::default()
        },
        ..Default::default()
    };
    for observed_at in [
        None,
        Some(Instant::now() - std::time::Duration::from_millis(751)),
    ] {
        features.chase_worker = Some(super::super::__chase_assist::Worker::completed_for_test(
            source.clone(),
        ));
        features.update_chase(
            true,
            Some(Arc::clone(&source.local)),
            &source.roster,
            Some(&source.world),
            Arc::clone(&source.depth),
            observed_at,
            source.now_ms,
        );
        assert!(features.chase.is_none());
        assert_eq!(
            features.chase_unavailable,
            Some(super::super::__chase_assist::Unavailable::RouteGeometry)
        );
        assert!(features.chase_worker.as_ref().unwrap().take().is_none());
    }
}

}

}

mod __external_render {
use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

const __max_age_ms: u64 = 100;
const __area_segments: usize = 32;

pub(crate) fn round(frame: &mut RenderFrame, label: String, bounds: WindowBounds) {

    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 { x: bounds.width as f32 * 0.5, y: 38.0 },
        segments: vec![TextSegment { text: label, color: [235, 235, 235, 255] }],
        size: 13.0,
        font: TextFont::InterMedium,
        centered: true,
        outline: true,
    });

}

pub(crate) fn chase(
    frame: &mut RenderFrame,
    recommendation: &super::__chase_assist::Recommendation,
    local: &PlayerSnapshot,
    chased: Option<bool>,
    source_data_model: usize,
    matrix: Mat4,
    bounds: WindowBounds,
    now_ms: u64,
) {
    if chased != Some(true)
        || source_data_model == 0
        || recommendation.source_data_model != source_data_model
        || recommendation.local != local.key
        || recommendation.character != local.character_address
        || recommendation.captured_at_ms == 0
        || recommendation.captured_at_ms > now_ms
        || now_ms - recommendation.captured_at_ms > __max_age_ms
    {
        return;
    }
    if recommendation.route.len() < 2 {
        return;
    }
    let color = [87, 199, 134, 255];
    for segment in recommendation.route.windows(2) {
        if let Some((start, end)) = clip_segment(segment[0], segment[1], matrix, bounds) {
            frame.commands.push(DrawCommand::Line { start, end, color, thickness: 2.0 });
        }
    }
    let Some(target_point) = recommendation.route.last().and_then(|point| project(*point, matrix, bounds)) else {
        return;
    };
    frame.commands.push(DrawCommand::FilledCircle {
        center: target_point,
        radius: 4.0,
        color,
    });
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 {
            x: target_point.x,
            y: target_point.y - 8.0,
        },
        segments: vec![TextSegment {
            text: format!("VISUAL ROUTE ESTIMATE  +{:.1}s", recommendation.margin_seconds),
            color,
        }],
        size: 13.0,
        font: TextFont::InterMedium,
        centered: true,
        outline: true,
    });
}

pub(crate) fn cure(
    frame: &mut RenderFrame,
    prediction: &super::__cure_predictor::Prediction,
    request: &super::__cure_predictor::PredictionRequest,
    geometry: super::__cure_predictor::GeometryProvenance,
    matrix: Mat4,
    bounds: WindowBounds,
    now_ms: u64,
) {
    if !prediction.current_for(request, geometry, now_ms) {
        return;
    }
    let path_color = [168, 230, 107, 230];
    for pair in prediction.path.windows(2) {
        let (Some(start), Some(end)) = (
            project(pair[0], matrix, bounds),
            project(pair[1], matrix, bounds),
        ) else {
            continue;
        };
        frame.commands.push(DrawCommand::Line {
            start,
            end,
            color: path_color,
            thickness: 1.5,
        });
    }
    let landing = prediction.impact.point;
    if let Some(point) = project(landing, matrix, bounds) {
        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 { x: point.x, y: point.y - 10.0 },
            segments: vec![TextSegment { text: "VISUAL IMPACT ESTIMATE".into(), color: path_color }],
            size: 12.0,
            font: TextFont::InterMedium,
            centered: true,
            outline: true,
        });
    }
    let Some(effect) = prediction.effect else {
        return;
    };
    let normal = prediction.impact.normal;
    let tangent = if normal.y.abs() < 0.9 {
        Vec3 { x: -normal.z, y: 0.0, z: normal.x }
    } else {
        Vec3 { x: 0.0, y: normal.z, z: -normal.y }
    };
    let length = tangent.x.hypot(tangent.y).hypot(tangent.z);
    if !length.is_finite() || length <= f32::EPSILON {
        return;
    }
    let tangent = Vec3 { x: tangent.x / length, y: tangent.y / length, z: tangent.z / length };
    let bitangent = Vec3 {
        x: normal.y * tangent.z - normal.z * tangent.y,
        y: normal.z * tangent.x - normal.x * tangent.z,
        z: normal.x * tangent.y - normal.y * tangent.x,
    };
    let points = (0..__area_segments)
        .filter_map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / __area_segments as f32;
            let cosine = angle.cos() * effect.radius;
            let sine = angle.sin() * effect.radius;
            project(
                Vec3 {
                    x: landing.x + tangent.x * cosine + bitangent.x * sine,
                    y: landing.y + tangent.y * cosine + bitangent.y * sine,
                    z: landing.z + tangent.z * cosine + bitangent.z * sine,
                },
                matrix,
                bounds,
            )
        })
        .collect::<Vec<_>>();
    if points.len() == __area_segments {
        frame.commands.push(DrawCommand::Polygon {
            points,
            color: [168, 230, 107, 190],
            filled: false,
            thickness: 2.0,
        });
    }
}

pub(crate) fn killer_target(
    frame: &mut RenderFrame,
    target: super::__killer_assists::Target,
    matrix: Mat4,
    bounds: WindowBounds,
) {
    let Some(center) = project(target.point, matrix, bounds) else {
        return;
    };
    frame.commands.push(DrawCommand::Circle {
        center,
        radius: 9.0,
        color: [232, 106, 95, 255],
        thickness: 2.0,
    });
}

pub(crate) fn hidden_landing(
    frame: &mut RenderFrame,
    output: super::__killer_assists::HiddenOutput,
    matrix: Mat4,
    bounds: WindowBounds,
    now_ms: u64,
) {
    let super::__killer_assists::HiddenOutput::Leap {
        landing,
        source,
        kind,
        captured_at_ms,
    } = output
    else {
        return;
    };
    if source.address == 0
        || source.generation == 0
        || captured_at_ms == 0
        || captured_at_ms > now_ms
        || now_ms - captured_at_ms > __max_age_ms
    {
        return;
    }
    let Some(center) = project(landing, matrix, bounds) else {
        return;
    };
    let color = [167, 123, 255, 255];
    frame.commands.push(DrawCommand::TextLine {
        position: Vec2 { x: center.x, y: center.y - 15.0 },
        segments: vec![TextSegment {
            text: match kind {
                super::__killer_assists::LandingKind::Observed => "OBSERVED LANDING",
                super::__killer_assists::LandingKind::Derived => "LANDING ESTIMATE",
            }.into(),
            color,
        }],
        size: 12.0,
        font: TextFont::InterMedium,
        centered: true,
        outline: true,
    });
    frame.commands.push(DrawCommand::Circle {
        center,
        radius: 11.0,
        color,
        thickness: 2.0,
    });
    frame.commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - 7.0,
            y: center.y,
        },
        end: Vec2 {
            x: center.x + 7.0,
            y: center.y,
        },
        color,
        thickness: 1.5,
    });
    frame.commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x,
            y: center.y - 7.0,
        },
        end: Vec2 {
            x: center.x,
            y: center.y + 7.0,
        },
        color,
        thickness: 1.5,
    });
}

fn project(point: Vec3, matrix: Mat4, bounds: WindowBounds) -> Option<Vec2> {
    world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32).filter(|point| {
        point.x >= 0.0
            && point.y >= 0.0
            && point.x <= bounds.width as f32
            && point.y <= bounds.height as f32
    })
}

fn clip_segment(start: Vec3, end: Vec3, matrix: Mat4, bounds: WindowBounds) -> Option<(Vec2, Vec2)> {

    let clip = |point: Vec3| [
        point.x * matrix.data[0] + point.y * matrix.data[1] + point.z * matrix.data[2] + matrix.data[3],
        point.x * matrix.data[4] + point.y * matrix.data[5] + point.z * matrix.data[6] + matrix.data[7],
        point.x * matrix.data[12] + point.y * matrix.data[13] + point.z * matrix.data[14] + matrix.data[15],
    ];
    let mut a = clip(start);
    let mut b = clip(end);
    if bounds.width == 0 || bounds.height == 0 || !a.iter().chain(b.iter()).all(|value| value.is_finite())
        || (a[2] < 0.1 && b[2] < 0.1)
    {
        return None;
    }
    if a[2] < 0.1 || b[2] < 0.1 {
        let amount = (0.1 - a[2]) / (b[2] - a[2]);
        let intersection = [a[0] + (b[0] - a[0]) * amount, a[1] + (b[1] - a[1]) * amount, 0.1];
        if a[2] < 0.1 { a = intersection; } else { b = intersection; }
    }
    let screen = |point: [f32; 3]| Vec2 {
        x: (point[0] / point[2] + 1.0) * bounds.width as f32 * 0.5,
        y: (1.0 - point[1] / point[2]) * bounds.height as f32 * 0.5,
    };
    let a = screen(a);
    let b = screen(b);
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    if ![a.x, a.y, dx, dy].iter().all(|value| value.is_finite()) { return None; }
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for (p, q) in [(-dx, a.x), (dx, bounds.width as f32 - a.x), (-dy, a.y), (dy, bounds.height as f32 - a.y)] {
        if p == 0.0 { if q < 0.0 { return None; } continue; }
        let amount = q / p;
        if p < 0.0 { low = low.max(amount); } else { high = high.min(amount); }
        if low > high { return None; }
    }
    Some((Vec2 { x: a.x + dx * low, y: a.y + dy * low }, Vec2 { x: a.x + dx * high, y: a.y + dy * high }))

}

#[cfg(test)]
mod tests {
use super::*;
use std::sync::Arc;

use crate::services::players::PlayerKey;
use crate::services::world::{WorldEntityKey, WorldEntityKind};

fn matrix() -> Mat4 {
    Mat4 {
        data: [
            0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn bounds() -> WindowBounds {
    WindowBounds {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
    }
}

#[test]
fn chase_receipt_must_match_current_character() {
    let local = PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
        position: Some(Vec3::default()),
        character_address: 5,
        ..Default::default()
    };
    let recommendation = super::super::__chase_assist::Recommendation {
        source_data_model: 0x1000,
        local: local.key,
        character: local.character_address,
        key: WorldEntityKey {
            address: 2,
            generation: 1,
        },
        kind: WorldEntityKind::Window,
        position: Vec3 {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        },
        local_seconds: 0.5,
        killer_seconds: 1.0,
        margin_seconds: 0.5,
        roster_sequence: 3,
        world_sequence: 4,
        captured_at_ms: 1_000,
        route: Arc::from([Vec3::default(), Vec3 { x: 2.0, y: 0.0, z: 0.0 }]),
        route_kind: super::super::__chase_assist::RouteKind::Direct,
        geometry_evidence: super::super::__chase_assist::RouteGeometryEvidence::VisualMesh,
    };
    let mut frame = RenderFrame::default();

    chase(
        &mut frame,
        &recommendation,
        &local,
        Some(true),
        0x1000,
        matrix(),
        bounds(),
        1_050,
    );
    assert_eq!(frame.commands.len(), 3);

    frame.commands.clear();
    let mut local = local;
    local.character_address = 6;
    chase(
        &mut frame,
        &recommendation,
        &local,
        Some(true),
        0x1000,
        matrix(),
        bounds(),
        1_050,
    );
    assert!(frame.commands.is_empty());
}

#[test]
fn cure_preview_uses_the_measured_path_and_radius() {
    use super::super::__cure_predictor::{EffectArea, GeometryKind, GeometryProvenance, Impact, Phase, PredictionRequest, Sample};

    let geometry = GeometryProvenance {
        kind: GeometryKind::VisualEstimate,
        depth_generation: 1,
        depth_captured_at_ms: 1_000,
        world_sequence: 1,
        world_captured_at_ms: 1_000,
    };
    let effect = Some(EffectArea { radius: 2.0, source: 8, captured_at_ms: 1_000 });
    let identity = super::super::__cure_predictor::Identity {
            phase: Phase::Flight { projectile: 1, generation: 1, lifecycle_source: 5 },
            owner_character: 2,
            owner_generation: 1,
            mode_source: 3,
            mode_value: 4,
    };
    let request = PredictionRequest {
        sample: Sample {
            identity,
            subtype: super::super::__mechanic_observer::Killer::Cure,
            subtype_source: 10,
            subtype_captured_at_ms: 1_000,
            phase_captured_at_ms: 1_000,
            owner_captured_at_ms: 1_000,
            mode_captured_at_ms: 1_000,
            origin: Vec3 { x: -1.0, y: 1.0, z: 0.0 },
            origin_source: 6,
            velocity: Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            velocity_source: 6,
            acceleration: Vec3::default(),
            model_source: 7,
            flight_limit_seconds: 1.0,
            flight_limit_source: 9,
            captured_at_ms: 1_000,
        },
        effect,
    };
    let prediction = super::super::__cure_predictor::Prediction {
        identity,
        request_source: request.clone(),
        impact: Impact {
            point: Vec3::default(),
            normal: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
            seconds: 1.0,
            geometry_kind: GeometryKind::VisualEstimate,
        },
        effect,
        path: Arc::from([
            Vec3 {
                x: -1.0,
                y: 1.0,
                z: 0.0,
            },
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        ]),
        state_captured_at_ms: 1_000,
        predicted_at_ms: 1_000,
        model_source: 7,
        geometry,
    };
    let mut frame = RenderFrame::default();

    cure(&mut frame, &prediction, &request, geometry, matrix(), bounds(), 1_050);

    assert_eq!(frame.commands.len(), 3);

    frame.commands.clear();
    let mut without_area = prediction.clone();
    without_area.effect = None;
    let mut request_without_area = request.clone();
    request_without_area.effect = None;
    without_area.request_source = request_without_area.clone();
    cure(&mut frame, &without_area, &request_without_area, geometry, matrix(), bounds(), 1_050);
    assert_eq!(frame.commands.len(), 2);

    frame.commands.clear();
    cure(&mut frame, &prediction, &request, geometry, matrix(), bounds(), 1_101);
    assert!(frame.commands.is_empty());
}

}

}

mod __mechanic_observer {
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::process::{ProcessIo, TargetProcess};
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::shared::latest_slot::LatestSlot;

mod support {
use std::sync::OnceLock;

use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::shared::shared_math::Vec3;

use super::super::__chase_assist::SupportObservation;

const __r6: &[&str] = &[

    "Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg",

];
const __r15: &[&str] = &[

    "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftLowerArm", "LeftHand",
    "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg",
    "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot",

];

/**BEGIN read */
pub(super) fn read(
    process: &dyn ProcessIo,
    data_model: usize,
    local: PlayerKey,
    character: Instance<'_>,
    observed_at_ms: u64,
) -> Option<SupportObservation> {

    if local.player_address == 0 || local.generation == 0 || data_model == 0 {
        return None;
    }
    let player = Instance::new(process, local.player_address);
    if player.model().ok()??.address != character.address {
        return None;
    }
    let children = character.children_complete(128).ok()?;
    let mut named = std::collections::HashMap::new();
    let mut humanoid = None;
    for child in &children {
        if child.parent().ok()??.address != character.address {
            return None;
        }
        if child.class().ok()? == "Humanoid" && humanoid.replace(*child).is_some() {
            return None;
        }
        let name = child.name().ok()?;
        if (name == "HumanoidRootPart" || __r6.contains(&name.as_str()) || __r15.contains(&name.as_str()))
            && named.insert(name, *child).is_some()
        {
            return None;
        }
    }
    let humanoid = humanoid?;
    let root = *named.get("HumanoidRootPart")?;
    let rig: i32 = field(process, humanoid.address, "RigType")?;
    let hip: f32 = field(process, humanoid.address, "HipHeight")?;
    let slope: f32 = field(process, humanoid.address, "MaxSlopeAngle")?;
    let floor: i32 = field(process, humanoid.address, "FloorMaterial")?;
    let root_address: usize = field(process, humanoid.address, "HumanoidRootPart")?;
    if root_address != root.address || !hip.is_finite() || !slope.is_finite()
        || !(0.0..90.0).contains(&slope)
    {
        return None;
    }
    let grounded = match floor {
        1792 => false,
        256 | 272 | 288 | 512 | 528 | 784 | 788 | 800 | 804 | 816 | 820 | 832
        | 836 | 848 | 864 | 880 | 896 | 912 | 1040 | 1056 | 1072 | 1088 | 1280
        | 1284 | 1296 | 1312 | 1328 | 1344 | 1360 | 1376 | 1392 | 1536 | 1552
        | 1568 | 1584 | 2304..=2311 => true,
        _ => return None,
    };
    let root_position = root.position().ok()??;
    let root_size = root.size().ok()??;
    if !finite(root_position) || !positive(root_size) {
        return None;
    }
    let (parts, leg_height) = match rig {
        0 => {
            let leg = named.get("Left Leg")?.size().ok()??;
            if !positive(leg) {
                return None;
            }
            (__r6, leg.y)
        }
        1 => (__r15, 0.0),
        _ => return None,
    };
    let root_clearance = root_size.y * 0.5 + hip + leg_height;
    if !root_clearance.is_finite() || root_clearance <= 0.0 {
        return None;
    }
    let mut minimum = Vec3 { x: f32::INFINITY, y: f32::INFINITY, z: f32::INFINITY };
    let mut maximum = Vec3 { x: f32::NEG_INFINITY, y: f32::NEG_INFINITY, z: f32::NEG_INFINITY };
    // this bounds the observed rig, not the engine's collision body.
    for name in parts.iter().copied().chain(std::iter::once("HumanoidRootPart")) {
        let part = named.get(name)?;
        let position = part.position().ok()??;
        let size = part.size().ok()??;
        let rotation = part.rotation().ok()??.data;
        if !finite(position) || !positive(size) || !rotation.iter().all(|v| v.is_finite()) {
            return None;
        }
        for row in 0..3 {
            let axis = &rotation[row * 3..row * 3 + 3];
            if (axis.iter().map(|value| value * value).sum::<f32>() - 1.0).abs() > 0.001 {
                return None;
            }
            for other in row + 1..3 {
                if (0..3).map(|index| rotation[row * 3 + index] * rotation[other * 3 + index])
                    .sum::<f32>().abs() > 0.001
                {
                    return None;
                }
            }
        }
        let half = Vec3 {
            x: (rotation[0].abs() * size.x + rotation[1].abs() * size.y + rotation[2].abs() * size.z) * 0.5,
            y: (rotation[3].abs() * size.x + rotation[4].abs() * size.y + rotation[5].abs() * size.z) * 0.5,
            z: (rotation[6].abs() * size.x + rotation[7].abs() * size.y + rotation[8].abs() * size.z) * 0.5,
        };
        if !positive(half) {
            return None;
        }
        minimum.x = minimum.x.min(position.x - half.x);
        minimum.y = minimum.y.min(position.y - half.y);
        minimum.z = minimum.z.min(position.z - half.z);
        maximum.x = maximum.x.max(position.x + half.x);
        maximum.y = maximum.y.max(position.y + half.y);
        maximum.z = maximum.z.max(position.z + half.z);
    }
    if player.model().ok()??.address != character.address
        || humanoid.parent().ok()??.address != character.address
        || field::<usize>(process, humanoid.address, "HumanoidRootPart")? != root_address
        || character.children_complete(128).ok()?.iter().map(|child| child.address)
            .ne(children.iter().map(|child| child.address))
    {
        return None;
    }
    let radius = (minimum.x - root_position.x).abs()
        .max((maximum.x - root_position.x).abs())
        .hypot((minimum.z - root_position.z).abs().max((maximum.z - root_position.z).abs()));
    Some(SupportObservation {
        source_data_model: data_model,
        local,
        character: character.address,
        humanoid: humanoid.address,
        root: root.address,
        root_position,
        root_clearance,
        body_center_from_root: Vec3 {
            x: 0.0,
            y: (minimum.y + maximum.y) * 0.5 - root_position.y,
            z: 0.0,
        },
        body_half_extents: Vec3 {
            x: radius,
            y: (maximum.y - minimum.y) * 0.5,
            z: radius,
        },
        max_slope_degrees: slope,
        grounded,
        observed_at_ms,
    })

}

fn field<T: bytemuck::Pod>(process: &dyn ProcessIo, address: usize, key: &str) -> Option<T> {

    static __offsets: OnceLock<serde_json::Value> = OnceLock::new();
    let offsets = __offsets.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../offsets/__offsets.json"))
            .unwrap_or_default()
    });
    let offset = offsets.get("Offsets")?.get("Humanoid")?.get(key)?.as_u64()?;
    let offset = usize::try_from(offset).ok().filter(|offset| *offset != 0)?;
    read_value(process, address.checked_add(offset)?).ok()

}

fn finite(point: Vec3) -> bool {

    point.x.is_finite() && point.y.is_finite() && point.z.is_finite()

}

fn positive(point: Vec3) -> bool {

    finite(point) && point.x > 0.0 && point.y > 0.0 && point.z > 0.0

}
}

const __scan_interval: Duration = Duration::from_millis(50);
const __snapshot_max_age_ms: u64 = 100;
const __max_killer_templates: usize = 128;
const __max_template_children: usize = 128;

const __hidden_m2: u64 = 98163597193511;
const __hidden_lunge_hold: u64 = 113255068724446;
const __hidden_attack: u64 = 74968262036854;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Killer {
    Stalker,
    Hidden,
    Cure,
}

impl Killer {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Stalker => "Stalker",
            Self::Hidden => "Hidden",
            Self::Cure => "Cure",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TemplateCoverage {
    #[default]
    Unavailable,
    Incomplete,
    Complete,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum TemplateSource {
    Root,
    Model,
    Preview,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TemplateMatch {
    pub(crate) name: String,
    pub(crate) killer: Option<Killer>,
    pub(crate) root: usize,
    pub(crate) source: usize,
    pub(crate) source_kind: TemplateSource,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct TemplateIdentity {
    pub(crate) coverage: TemplateCoverage,
    pub(crate) matches: Vec<TemplateMatch>,
}

impl TemplateIdentity {
    fn has(&self, killer: Killer) -> bool {

        self.matches
            .iter()
            .any(|candidate| candidate.killer == Some(killer))

    }

    fn candidate_count(&self) -> usize {

        let mut roots = self
            .matches
            .iter()
            .map(|candidate| candidate.root)
            .collect::<Vec<_>>();
        roots.sort_unstable();
        roots.dedup();
        roots.len()

    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum HiddenAsset {
    HiddenM2,
    HiddenLungeHold,
    HiddenAttack,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HiddenAnimation {
    pub(crate) source_character: usize,
    pub(crate) observed_at_ms: u64,
    pub(crate) track: usize,
    pub(crate) node: usize,
    pub(crate) animation: usize,
    pub(crate) id: u64,
    pub(crate) asset: HiddenAsset,
    pub(crate) time_position: f32,
    pub(crate) speed: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Snapshot {
    pub(crate) source_character: usize,
    pub(crate) source_data_model: usize,
    pub(crate) updated_at_ms: u64,
    pub(crate) chased: Option<bool>,
    pub(crate) killer: Option<Killer>,
    pub(crate) killer_identity_source: Option<usize>,
    pub(crate) killer_templates: TemplateIdentity,
    pub(crate) hidden_animations: Option<Vec<HiddenAnimation>>,
    pub(crate) support: Option<super::__chase_assist::SupportObservation>,
    pub(crate) cure: Option<super::__cure_predictor::PredictionRequest>,
    pub(crate) stalker: super::__killer_assists::StalkerEvidence,
    pub(crate) hidden: Option<super::__killer_assists::HiddenEvidence>,
    pub(crate) round: Option<super::__action_prompt::round::Round>,
}

impl Snapshot {
    pub(crate) fn feature_note(&self, killer: Killer) -> &'static str {

        self.feature_note_at(killer, crate::shared::time::unix_ms())

    }

    fn feature_note_at(&self, killer: Killer, now_ms: u64) -> &'static str {

        if self.source_character == 0
            || self.source_data_model == 0
            || self.updated_at_ms == 0
            || self.updated_at_ms > now_ms
            || now_ms - self.updated_at_ms > __snapshot_max_age_ms
        {
            return "Waiting for a current live Killer identity observation";
        }
        if killer == Killer::Hidden
            && let Some(animation) = self.hidden_animations.as_ref().and_then(|animations| {
                animations.iter().find(|animation| {
                    animation.source_character == self.source_character
                        && animation.observed_at_ms == self.updated_at_ms
                })
            })
        {
            return match animation.asset {
                HiddenAsset::HiddenM2 => {
                    "Observed Hiddenm2 on the local character; Mark/Leap phase and Killer identity remain unverified"
                }
                HiddenAsset::HiddenLungeHold => {
                    "Observed Hiddenlungehold on the local character; Mark/Leap phase and Killer identity remain unverified"
                }
                HiddenAsset::HiddenAttack => {
                    "Observed HiddenAttack on the local character; Mark/Leap phase and Killer identity remain unverified"
                }
            };
        }
        if self.killer_templates.has(killer) {
            return match self.killer_templates.coverage {
                TemplateCoverage::Incomplete => {
                    "Template music may match this Killer, but template coverage and live identity are incomplete"
                }
                TemplateCoverage::Complete if self.killer_templates.candidate_count() == 1 => {
                    "Template music matches this Killer, but it is not bound to the live character identity"
                }
                _ => {
                    "Template music matches multiple Killer candidates; live identity remains unverified"
                }
            };
        }
        match self.killer_templates.coverage {
            TemplateCoverage::Incomplete => {
                "Killer template observation is incomplete; live identity remains unverified"
            }
            TemplateCoverage::Complete if self.killer_templates.matches.is_empty() => {
                "No matching Killer template music; waiting for a verified live identity"
            }
            _ => "Waiting for the matching verified live Killer identity",
        }

    }
}

#[derive(Clone, Copy, Debug)]
struct Request {
    data_model: usize,
    character: usize,
    round: bool,
    killers: bool,
    hidden: bool,
    support: Option<PlayerKey>,
}

#[derive(Debug, Default)]
struct Mailbox {
    request: LatestSlot<Request>,
    result: LatestSlot<(Request, Result<Snapshot, String>)>,
}

pub(crate) struct Observer {
    mailbox: Arc<Mailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    source: Option<Request>,
    last_request: Option<Instant>,
}

impl Observer {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-mechanics".to_string())
            .spawn(move || {
                let mut animation_reader = super::__animations::AnimationReader::default();
                while worker_running.load(Ordering::Acquire) {
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(50))
                    else {
                        continue;
                    };
                    if !worker_running.load(Ordering::Acquire) {
                        break;
                    }
                    let result = scan(
                        &process,
                        request.data_model,
                        request.character,
                        request.round,
                        request.killers,
                        request.hidden,
                        request.support,
                        &mut animation_reader,
                    );
                    if worker_running.load(Ordering::Acquire) {
                        worker_mailbox.result.publish((request, result));
                    }
                }
            })
            .map_err(|error| {
                format!("violence district mechanic observer could not start: {error}")
            })?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            source: None,
            last_request: None,
        })
    }

    pub(crate) fn refresh(
        &mut self,
        host: &dyn GameModifierHost,
        character: usize,
        round: bool,
        killers: bool,
        hidden: bool,
        support: Option<PlayerKey>,
        now: Instant,
    ) -> Option<Result<Snapshot, String>> {
        let request = Request {
            data_model: host.data_model(),
            character,
            round,
            killers,
            hidden,
            support,
        };
        if request.data_model == 0 || request.character == 0 {
            self.source = None;
            self.last_request = None;
            return None;
        }
        let changed = self.source.is_none_or(|source| {
            source.data_model != request.data_model
                || source.character != request.character
                || source.round != request.round
                || source.killers != request.killers
                || source.hidden != request.hidden
                || source.support != request.support
        });
        if changed
            || self
                .last_request
                .is_none_or(|last| now.saturating_duration_since(last) >= __scan_interval)
        {
            self.source = Some(request);
            self.last_request = Some(now);
            self.mailbox.request.publish(request);
        }

        self.mailbox
            .result
            .take()
            .filter(|(source, _)| {
                source.data_model == request.data_model
                    && source.character == request.character
                    && source.round == request.round
                    && source.killers == request.killers
                    && source.hidden == request.hidden
                    && source.support == request.support
            })
            .map(|(_, result)| result)
    }

    pub(crate) fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        drop(self.thread.take());
    }
}

fn scan(
    process: &dyn ProcessIo,
    data_model_address: usize,
    character_address: usize,
    read_round: bool,
    read_killers: bool,
    read_hidden: bool,
    support_local: Option<PlayerKey>,
    animation_reader: &mut super::__animations::AnimationReader,
) -> Result<Snapshot, String> {
    let updated_at_ms = crate::shared::time::unix_ms();
    let data_model = Instance::new(process, data_model_address);
    let character = Instance::new(process, character_address);
    if data_model.class().map_err(|error| error.to_string())? != "DataModel"
        || character.class().map_err(|error| error.to_string())? != "Model"
    {
        return Err("mechanic observer source identity changed".to_string());
    }
    let attributes = character.typed_attributes().ok().flatten();
    let chased = attributes
        .as_ref()
        .and_then(|attributes| attributes.boolean("IsChased"));
    let round = read_round
        .then(|| {
            super::__action_prompt::round::read(process, data_model_address, character_address)
        })
        .flatten();
    let killer_templates = if !read_killers {
        TemplateIdentity::default()
    } else {
        match attributes.as_ref() {
            Some(attributes) => match compare_music(
                attributes.get("Chasemusic").is_some(),
                attributes.number("Chasemusic"),
                None,
            ) {
                Ok(Some(local_music)) => identify_killer(data_model, local_music),
                Ok(None) => TemplateIdentity::default(),
                Err(()) => TemplateIdentity {
                    coverage: TemplateCoverage::Incomplete,
                    matches: Vec::new(),
                },
            },
            None => TemplateIdentity {
                coverage: TemplateCoverage::Incomplete,
                matches: Vec::new(),
            },
        }
    };
    let hidden_animations = if read_hidden {
        animation_reader
            .read(process, character_address)
            .map(|tracks| observe_hidden(&tracks, character_address, updated_at_ms))
    } else {
        None
    };
    let support = support_local.and_then(|local| {
        support::read(process, data_model_address, local, character, updated_at_ms)
    });
    if data_model.class().map_err(|error| error.to_string())? != "DataModel"
        || character.class().map_err(|error| error.to_string())? != "Model"
    {
        return Err("mechanic observer source changed during observation".to_string());
    }

    Ok(Snapshot {
        source_character: character_address,
        source_data_model: data_model_address,
        updated_at_ms,
        chased,
        // template music is discovery evidence, not a live subtype identity.
        killer: None,
        killer_identity_source: None,
        killer_templates,
        hidden_animations,
        support,
        cure: None,
        stalker: Default::default(),
        hidden: None,
        round,
    })
}

fn identify_killer(data_model: Instance<'_>, local_music: f64) -> TemplateIdentity {
    let storage = match data_model.find_child("ReplicatedStorage") {
        Ok(Some(storage)) => storage,
        Ok(None) => return TemplateIdentity::default(),
        Err(_) => {
            return TemplateIdentity {
                coverage: TemplateCoverage::Incomplete,
                matches: Vec::new(),
            };
        }
    };
    let killers = match storage.find_child("Killers") {
        Ok(Some(killers)) => killers,
        Ok(None) => return TemplateIdentity::default(),
        Err(_) => {
            return TemplateIdentity {
                coverage: TemplateCoverage::Incomplete,
                matches: Vec::new(),
            };
        }
    };
    let Ok(roots) = killers.children_complete(__max_killer_templates) else {
        return TemplateIdentity {
            coverage: TemplateCoverage::Incomplete,
            matches: Vec::new(),
        };
    };
    let mut complete = true;
    let mut matches = Vec::new();
    for root in roots {
        let Ok(name) = root.name() else {
            complete = false;
            continue;
        };
        let killer = known_killer(&name);
        let mut sources = vec![(root, TemplateSource::Root)];
        match root.children_complete(__max_template_children) {
            Ok(children) => {
                for child in children {
                    match child.name() {
                        Ok(child_name) if child_name == "Model" => {
                            sources.push((child, TemplateSource::Model));
                        }
                        Ok(child_name) if child_name == "Preview" => {
                            sources.push((child, TemplateSource::Preview));
                        }
                        Ok(_) => {}
                        Err(_) => complete = false,
                    }
                }
            }
            Err(_) => complete = false,
        }
        for (source, source_kind) in sources {
            match source.typed_attributes() {
                Ok(Some(attributes)) => match compare_music(
                    attributes.get("Chasemusic").is_some(),
                    attributes.number("Chasemusic"),
                    Some(local_music),
                ) {
                    Ok(Some(_)) => matches.push(TemplateMatch {
                        name: name.clone(),
                        killer,
                        root: root.address,
                        source: source.address,
                        source_kind,
                    }),
                    Ok(None) => {}
                    Err(()) => complete = false,
                }
                Ok(None) => complete = false,
                Err(_) => complete = false,
            }
        }
    }
    classify_template_matches(
        if complete {
            TemplateCoverage::Complete
        } else {
            TemplateCoverage::Incomplete
        },
        matches,
    )
}

fn classify_template_matches(
    coverage: TemplateCoverage,
    mut matches: Vec<TemplateMatch>,
) -> TemplateIdentity {

    matches.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.root.cmp(&right.root))
            .then_with(|| left.source_kind.cmp(&right.source_kind))
            .then_with(|| left.source.cmp(&right.source))
    });
    matches.dedup_by(|left, right| {
        left.root == right.root
            && left.source == right.source
            && left.source_kind == right.source_kind
    });
    TemplateIdentity { coverage, matches }

}

fn compare_music(present: bool, music: Option<f64>, expected: Option<f64>) -> Result<Option<f64>, ()> {

    match (present, music, expected) {
        (false, None, _) => Ok(None),
        (true, Some(music), None) if music.is_finite() => Ok(Some(music)),
        (true, Some(music), Some(expected)) if music.is_finite() && music == expected => {
            Ok(Some(music))
        }
        (true, Some(music), Some(_)) if music.is_finite() => Ok(None),
        _ => Err(()),
    }

}

fn known_killer(name: &str) -> Option<Killer> {

    match name {
        "Stalker" => Some(Killer::Stalker),
        "Hidden" => Some(Killer::Hidden),
        "Cure" => Some(Killer::Cure),
        _ => None,
    }

}

fn observe_hidden(
    tracks: &[super::__animations::AnimationSample],
    character: usize,
    observed_at_ms: u64,
) -> Vec<HiddenAnimation> {

    let mut observations = tracks
        .iter()
        .filter(|track| track.playing)
        .filter_map(|track| {
            let asset = match track.id {
                __hidden_m2 => HiddenAsset::HiddenM2,
                __hidden_lunge_hold => HiddenAsset::HiddenLungeHold,
                __hidden_attack => HiddenAsset::HiddenAttack,
                _ => return None,
            };
            Some(HiddenAnimation {
                source_character: character,
                observed_at_ms,
                track: track.address,
                node: track.node,
                animation: track.animation,
                id: track.id,
                asset,
                time_position: track.time_position,
                speed: track.speed,
            })
        })
        .collect::<Vec<_>>();
    observations.sort_by_key(|observation| (observation.asset, observation.track));
    observations
        .dedup_by_key(|observation| (observation.track, observation.animation, observation.id));

    observations

}

#[cfg(test)]
mod tests {
use super::*;

const __now_ms: u64 = 10_000;

fn candidate(
    name: &str,
    killer: Option<Killer>,
    root: usize,
    source: usize,
    source_kind: TemplateSource,
) -> TemplateMatch {

    TemplateMatch {
        name: name.to_string(),
        killer,
        root,
        source,
        source_kind,
    }

}

fn snapshot(killer_templates: TemplateIdentity) -> Snapshot {

    Snapshot {
        source_character: 0x1000,
        source_data_model: 0x2000,
        updated_at_ms: __now_ms,
        killer_templates,
        ..Default::default()
    }

}

fn track(id: u64, playing: bool) -> super::super::__animations::AnimationSample {

    super::super::__animations::AnimationSample {
        address: 0x3000 + id as usize % 0x1000,
        node: 0x4000,
        animation: 0x5000,
        id,
        playing,
        looped: false,
        time_position: 0.25,
        speed: 1.0,
        named_attack: false,
    }

}

#[test]
fn unclassified_identity_fields_never_say_verified() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.killer = Some(Killer::Stalker);

    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

    snapshot.killer_identity_source = Some(0x6000);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

}

#[test]
fn chase_state_is_separate_from_killer_identity() {

    let snapshot = Snapshot {
        chased: Some(true),
        killer: None,
        ..Default::default()
    };

    assert_eq!(snapshot.chased, Some(true));
    assert_eq!(snapshot.killer, None);

}

#[test]
fn stalker_and_cure_shared_music_stays_ambiguous() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Stalker",
                Some(Killer::Stalker),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate(
                "Cure",
                Some(Killer::Cure),
                0x2000,
                0x2000,
                TemplateSource::Root,
            ),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(snapshot.killer_identity_source, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );
    assert_eq!(
        snapshot.feature_note_at(Killer::Cure, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );

}

#[test]
fn an_outside_killer_collision_blocks_selected_subtype_uniqueness() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Stalker",
                Some(Killer::Stalker),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate("Abysswalker", None, 0x2000, 0x2000, TemplateSource::Root),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(snapshot.killer_templates.candidate_count(), 2);
    assert_eq!(
        snapshot.feature_note_at(Killer::Stalker, __now_ms),
        "Template music matches multiple Killer candidates; live identity remains unverified"
    );

}

#[test]
fn incomplete_coverage_never_promotes_a_single_readable_match() {

    let identity = classify_template_matches(
        TemplateCoverage::Incomplete,
        vec![candidate(
            "Hidden",
            Some(Killer::Hidden),
            0x1000,
            0x1000,
            TemplateSource::Root,
        )],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Template music may match this Killer, but template coverage and live identity are incomplete"
    );

}

#[test]
fn root_and_model_matches_are_one_template_candidate() {

    let identity = classify_template_matches(
        TemplateCoverage::Complete,
        vec![
            candidate(
                "Hidden",
                Some(Killer::Hidden),
                0x1000,
                0x1000,
                TemplateSource::Root,
            ),
            candidate(
                "Hidden",
                Some(Killer::Hidden),
                0x1000,
                0x1100,
                TemplateSource::Model,
            ),
        ],
    );
    let snapshot = snapshot(identity);

    assert_eq!(snapshot.killer_templates.matches.len(), 2);
    assert_eq!(snapshot.killer_templates.candidate_count(), 1);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Template music matches this Killer, but it is not bound to the live character identity"
    );

}

#[test]
fn a_valid_nonmatching_template_music_keeps_coverage_complete() {

    assert_eq!(compare_music(true, Some(200.0), Some(100.0)), Ok(None));

    let identity = classify_template_matches(TemplateCoverage::Complete, Vec::new());
    assert_eq!(identity.coverage, TemplateCoverage::Complete);
    assert!(identity.matches.is_empty());

}

#[test]
fn a_respawn_cannot_turn_reused_template_music_into_live_identity() {

    let templates = classify_template_matches(
        TemplateCoverage::Complete,
        vec![candidate(
            "Stalker",
            Some(Killer::Stalker),
            0x1000,
            0x1000,
            TemplateSource::Root,
        )],
    );
    let before = snapshot(templates.clone());
    let after = Snapshot {
        source_character: 0x7000,
        ..snapshot(templates)
    };

    assert_eq!(before.killer, None);
    assert_eq!(after.killer, None);
    assert_eq!(before.killer_identity_source, None);
    assert_eq!(after.killer_identity_source, None);

}

#[test]
fn hidden_animation_observation_keeps_only_current_playing_literal_assets() {

    let tracks = [
        track(__hidden_m2, true),
        track(__hidden_lunge_hold, false),
        track(__hidden_attack, true),
        track(123, true),
    ];
    let observations = observe_hidden(&tracks, 0x1000, __now_ms);

    assert_eq!(observations.len(), 2);
    assert_eq!(observations[0].asset, HiddenAsset::HiddenM2);
    assert_eq!(observations[0].source_character, 0x1000);
    assert_eq!(observations[0].observed_at_ms, __now_ms);
    assert_eq!(observations[1].asset, HiddenAsset::HiddenAttack);

}

#[test]
fn hidden_asset_status_never_claims_a_phase_or_subtype() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.hidden_animations = Some(observe_hidden(
        &[track(__hidden_lunge_hold, true)],
        snapshot.source_character,
        __now_ms,
    ));

    assert_eq!(snapshot.killer, None);
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Observed Hiddenlungehold on the local character; Mark/Leap phase and Killer identity remain unverified"
    );

}

#[test]
fn stale_future_or_previous_character_animation_is_not_reported_as_current() {

    let mut snapshot = snapshot(TemplateIdentity::default());
    snapshot.hidden_animations = Some(observe_hidden(
        &[track(__hidden_attack, true)],
        0x9000,
        __now_ms,
    ));
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms),
        "Waiting for the matching verified live Killer identity"
    );

    snapshot.hidden_animations = Some(observe_hidden(
        &[track(__hidden_attack, true)],
        snapshot.source_character,
        __now_ms,
    ));
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms + __snapshot_max_age_ms + 1),
        "Waiting for a current live Killer identity observation"
    );
    assert_eq!(
        snapshot.feature_note_at(Killer::Hidden, __now_ms - 1),
        "Waiting for a current live Killer identity observation"
    );

}

}

}
