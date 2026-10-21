#![allow(non_upper_case_globals)]

use parking_lot::{Condvar, Mutex};
use crate::services::players::{PlayerKey, PlayerSnapshot};

use super::*;

mod signals;
mod target;
mod worker;
mod balls;
mod fracture;
pub(crate) use fracture::{FractureSample, FractureScope};
use signals::{Attribute, Frozen, Telekinesis, caster_current};
use target::TargetCollider;
pub(crate) use target::TargetShape;

const sample_max_age: Duration = Duration::from_millis(50);
const missing_retry: Duration = Duration::from_millis(250);

const attribute_value: usize = 0x18;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParrySample {
    pub(crate) model: usize,
    pub(crate) started: Instant,
    pub(crate) observed: Instant,
    pub(crate) parrying: Option<bool>,
}

#[derive(Clone)]
struct Request {
    model: usize,
    generation: u64,
    fracture_scope: Option<FractureScope>,
    fracture_generation: u64,
    target_model: usize,
    target_generation: u64,

    frozen_scope: Option<(usize, usize, usize, usize)>,
    frozen_generation: u64,

    casters: Option<(usize, usize, Arc<[PlayerSnapshot]>)>,
    caster_generation: u64,
    local_caster: Option<Arc<PlayerSnapshot>>,

    effects: Option<EffectRequest>,
    effect_generation: u64,
    ball_scope: Option<(usize, usize)>,
    ball_generation: u64,
    ball_signals: Option<(usize, bool, bool, bool)>,
}

#[derive(Default)]
struct State {
    model: usize,
    humanoid: Option<usize>,
    generation: u64,
    request: Option<Request>,
    sample: Option<ParrySample>,
    fracture_scope: Option<FractureScope>,
    fracture_generation: u64,
    fracture_sample: Option<FractureSample>,

    target_model: usize,
    target_generation: u64,
    target_shape: Option<TargetShape>,

    frozen_scope: Option<(usize, usize, usize, usize)>,
    frozen_generation: u64,
    frozen: Option<(Instant, bool)>,

    casters: Option<(usize, usize, Arc<[PlayerSnapshot]>)>,
    caster_generation: u64,
    local_caster: Option<Arc<PlayerSnapshot>>,
    telekinesis: Option<(Instant, PlayerKey, usize)>,

    effects: Option<EffectRequest>,
    effect_generation: u64,
    effect_sample: Option<(Instant, bool, bool)>,
    ball_scope: Option<(usize, usize)>,
    ball_generation: u64,
    ball_revision: u64,
    balls: Option<(usize, Arc<[CachedBall]>)>,
    ball_signals: Option<(usize, bool, bool, bool)>,
    ball_signal_sample: Arc<[balls::BallSignals]>,

    stopped: bool,
}

#[derive(Default)]
struct Mailbox {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EffectRequest {
    pub(crate) workspace: usize,
    pub(crate) alive: usize,
    pub(crate) model: usize,
    pub(crate) ball: usize,
    pub(crate) folder: usize,
    pub(crate) primitive: usize,
    pub(crate) bounty: bool,
    pub(crate) martyrdom: bool,
}

#[derive(Clone, Copy)]
struct EffectLink {
    address: usize,
    parent: usize,
    name: &'static str,
    class: &'static str,
}

impl EffectLink {
    fn attached(self, process: &dyn ProcessIo) -> bool {

        let instance = Instance::new(process, self.address);
        read_value::<usize>(process, self.address + offsets::instance::parent())
            .is_ok_and(|parent| parent == self.parent)
            && instance.name().ok().as_deref() == Some(self.name)
            && instance.class().ok().as_deref() == Some(self.class)

    }
}

#[derive(Default)]
struct EffectPath {
    links: Vec<EffectLink>,
    retry_at: Option<Instant>,
}

impl EffectPath {
    fn resolve(
        &mut self,
        process: &dyn ProcessIo,
        now: Instant,
        discover: impl FnOnce() -> Option<Vec<EffectLink>>,
    ) -> bool {

        if !self.links.is_empty() && !self.links.iter().all(|link| link.attached(process)) {

            self.links.clear();
            self.retry_at = Some(now + missing_retry);

        }
        if self.links.is_empty() && self.retry_at.is_none_or(|retry| now >= retry) {

            self.retry_at = Some(now + missing_retry);
            self.links = discover().unwrap_or_default();

        }
        !self.links.is_empty() && self.links.iter().all(|link| link.attached(process))

    }
}

#[derive(Default)]
struct Effects {
    scope: Option<(EffectRequest, u64)>,
    bounty: EffectPath,
    martyrdom: EffectPath,
    runtime: EffectPath,
}

impl Effects {
    fn read(
        &mut self,
        process: &dyn ProcessIo,
        request: Option<EffectRequest>,
        generation: u64,
        local: Option<&PlayerSnapshot>,
    ) -> (bool, bool) {

        let Some(request) = request else {

            *self = Self::default();
            return (false, false);

        };
        if self.scope != Some((request, generation)) {

            *self = Self::default();
            self.scope = Some((request, generation));

        }
        let attached = || {
            request.workspace != 0
                && request.alive != 0
                && request.model != 0
                && request.ball != 0
                && request.folder != 0
                && request.primitive != 0
                && [
                    (request.alive, request.workspace),
                    (request.model, request.alive),
                    (request.folder, request.workspace),
                    (request.ball, request.folder),
                ]
                .into_iter()
                .all(|(address, parent)| {
                    read_value::<usize>(process, address + offsets::instance::parent())
                        .is_ok_and(|current| current == parent)
                })
                && Instance::new(process, request.ball).primitive().ok().flatten() == Some(request.primitive)
        };
        if !attached() {

            *self = Self::default();
            return (false, false);

        }
        let now = Instant::now();
        let bounty = request.bounty
            && self.bounty.resolve(process, now, || {
            bounty_path(process, request.model, local)
        })
            && self.bounty.links.iter().find(|link| link.name == "Icon").is_some_and(|icon| {
                read_value::<u8>(process, icon.address + offsets::gui_object::visible())
                    .is_ok_and(|visible| visible == 1)
            })
            && self.bounty.links.last().is_some_and(|label| {
                read_value::<u8>(process, label.address + offsets::gui_object::visible())
                    .is_ok_and(|visible| visible == 1)
                    && crate::sdk::read_string(process, label.address + offsets::gui_object::text())
                        .is_ok_and(|text| text.trim().eq_ignore_ascii_case("bounty"))
            });
        let runtime = (request.martyrdom
            && self.runtime.resolve(process, now, || {

                let children = Instance::new(process, request.workspace).children_complete(256).ok()?;
                Some(vec![effect_child(process, &children, request.workspace, "Runtime", "Folder")?])

            }))
        .then(|| self.runtime.links[0].address);
        let martyrdom = request.martyrdom
            && self.martyrdom.resolve(process, now, || {
            martyrdom_path(process, runtime?, request.workspace)
        });
        if attached() {
            (bounty, martyrdom)
        } else {

            *self = Self::default();
            (false, false)

        }

    }
}

fn effect_child(
    process: &dyn ProcessIo,
    children: &[Instance<'_>],
    parent: usize,
    name: &'static str,
    class: &'static str,
) -> Option<EffectLink> {

    let mut found = None;
    for child in children {

        if child.name().ok().as_deref() != Some(name) {
            continue;
        }
        if found.is_some()
            || child.class().ok().as_deref() != Some(class)
            || !read_value::<usize>(process, child.address + offsets::instance::parent())
                .is_ok_and(|current| current == parent)
        {
            return None;
        }
        found = Some(EffectLink { address: child.address, parent, name, class });

    }
    found

}

fn bounty_path(process: &dyn ProcessIo, model: usize, local: Option<&PlayerSnapshot>) -> Option<Vec<EffectLink>> {

    let model_children = Instance::new(process, model).children_complete(64).ok()?;
    let mut parents = vec![(model, None)];
    for name in ["HumanoidRootPart", "Head"] {

        let address = local
            .filter(|player| player.character_address == model && caster_current(player, unix_ms()))
            .and_then(|player| player.part_addresses.get(name).copied())
            .or_else(|| model_children.iter().find(|child| {
                child.name().ok().as_deref() == Some(name)
            }).map(|child| child.address));
        let Some(address) = address else {
            continue;
        };
        let class = match Instance::new(process, address).class().ok()?.as_str() {

            "Part" => "Part",
            "MeshPart" => "MeshPart",
            _ => continue,

        };
        let link = EffectLink { address, parent: model, name, class };
        if link.attached(process) {
            parents.push((address, Some(link)));
        }

    }
    for (parent, part) in parents {

        let part_children;
        let children = if parent == model {
            &model_children
        } else {

            part_children = match Instance::new(process, parent).children_complete(32) {

                Ok(children) => children,
                Err(_) => continue,

            };
            &part_children

        };
        let Some(ui) = effect_child(process, children, parent, "Ui", "BillboardGui") else {
            continue;
        };
        let children = Instance::new(process, ui.address).children_complete(8).ok()?;
        let Some(icon) = effect_child(process, &children, ui.address, "Icon", "ImageLabel") else {
            continue;
        };
        let Some(label) = effect_child(process, &children, ui.address, "Claimer", "TextLabel") else {
            continue;
        };
        let children = Instance::new(process, icon.address).children_complete(8).ok()?;
        let Some(scale) = effect_child(process, &children, icon.address, "Scale", "UIScale") else {
            continue;
        };
        let mut links = Vec::with_capacity(5);
        links.extend(part);
        links.extend([ui, icon, scale, label]);
        return Some(links);

    }
    None

}

fn martyrdom_path(process: &dyn ProcessIo, runtime: usize, workspace: usize) -> Option<Vec<EffectLink>> {

    let runtime = EffectLink {
        address: runtime,
        parent: workspace,
        name: "Runtime",
        class: "Folder",
    };
    if !runtime.attached(process) {
        return None;
    }
    let children = Instance::new(process, runtime.address).children_complete(128).ok()?;
    let ball = effect_child(process, &children, runtime.address, "BallPrototype", "Part")?;
    let children = Instance::new(process, ball.address).children_complete(32).ok()?;
    let mut links = vec![runtime, ball];
    for (name, class) in [
        ("at1", "Attachment"),
        ("at2", "Attachment"),
        ("emit", "Attachment"),
        ("LightningConnection", "Attachment"),
        ("Trail", "Trail"),
    ] {
        links.push(effect_child(process, &children, ball.address, name, class)?);
    }
    Some(links)

}

pub(crate) struct ParryReader {
    mailbox: Arc<Mailbox>,
    thread: Option<JoinHandle<()>>,
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/reader/parry_reader/inline_tests.rs"]
mod tests;
