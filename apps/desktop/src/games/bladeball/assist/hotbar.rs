#![allow(non_upper_case_globals)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};

use super::Scope;

mod worker;

const sample_age: Duration = Duration::from_millis(50);
const discovery_retry: Duration = Duration::from_millis(250);
pub(super) const block_ready: f32 = 0.4;

pub(super) trait HotbarIo {
    fn children(&self, address: usize) -> Option<Vec<(usize, String, String)>>;

    fn parent(&self, address: usize) -> Option<usize>;

    fn gradient(&self, address: usize) -> Option<f32>;

    fn text(&self, address: usize) -> Option<String>;

    fn visible(&self, address: usize) -> Option<bool>;

    fn identity(&self, address: usize) -> Option<(usize, usize)>;
}

pub(super) struct HotbarMemory<'a>(pub(super) &'a dyn ProcessIo);

impl HotbarIo for HotbarMemory<'_> {
    fn identity(&self, address: usize) -> Option<(usize, usize)> {

        let descriptor =
            read_value::<usize>(self.0, address.checked_add(offsets::instance::class_descriptor())?).ok()?;
        let name = read_value::<usize>(self.0, address.checked_add(offsets::instance::name_container())?).ok()?;
        (descriptor != 0 && name != 0).then_some((descriptor, name))

    }

    fn visible(&self, address: usize) -> Option<bool> {

        read_value::<u8>(self.0, address.checked_add(offsets::gui_object::visible())?)
            .ok()
            .filter(|value| *value <= 1)
            .map(|value| value != 0)

    }

    fn children(&self, address: usize) -> Option<Vec<(usize, String, String)>> {

        let children = Instance::new(self.0, address).children_complete(256).ok()?;
        children
            .into_iter()
            .map(|child| Some((child.address, child.name().ok()?, child.class().ok()?)))
            .collect()

    }

    fn parent(&self, address: usize) -> Option<usize> {

        read_value(self.0, address.checked_add(offsets::instance::parent())?).ok()

    }

    fn gradient(&self, address: usize) -> Option<f32> {

        read_value::<f32>(self.0, address.checked_add(offsets::ui_gradient::offset())?.checked_add(4)?)
            .ok()
            .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value))

    }

    fn text(&self, address: usize) -> Option<String> {

        read_string(self.0, address.checked_add(offsets::gui_object::text())?).ok()

    }
}

struct HotbarPaths {
    edges: Vec<(usize, usize)>,
    identities: Vec<(usize, (usize, usize))>,
    block: usize,
    ability: usize,
    label: usize,
    buttons: (usize, usize),
}

impl HotbarPaths {
    fn valid(&self, io: &dyn HotbarIo) -> bool {

        self.edges.iter().all(|(child, parent)| io.parent(*child) == Some(*parent))
            && self.identities.iter().all(|(address, identity)| io.identity(*address) == Some(*identity))

    }
}

fn named(children: &[(usize, String, String)], name: &str) -> Option<usize> {

    children.iter().find(|child| child.1 == name).map(|child| child.0)

}

fn gradient(children: &[(usize, String, String)]) -> Option<usize> {

    children.iter().find(|child| child.2 == "UIGradient").map(|child| child.0)

}

fn discover(io: &dyn HotbarIo, player: usize) -> Option<HotbarPaths> {

    let gui = named(&io.children(player)?, "PlayerGui")?;
    let hotbar = named(&io.children(gui)?, "Hotbar")?;
    let buttons = io.children(hotbar)?;
    let block = named(&buttons, "Block")?;
    let ability = named(&buttons, "Ability")?;
    let block_gradient = gradient(&io.children(block)?)?;
    let ability_children = io.children(ability)?;
    let ability_gradient = gradient(&ability_children)?;
    let hotkey = named(&ability_children, "HotkeyFrame")?;
    // q is the mapped label's name, never the key sent to the game.
    let label = named(&io.children(hotkey)?, "Q")?;
    let edges = vec![
        (gui, player),
        (hotbar, gui),
        (block, hotbar),
        (ability, hotbar),
        (block_gradient, block),
        (ability_gradient, ability),
        (hotkey, ability),
        (label, hotkey),
    ];
    let identities = edges.iter().map(|(child, _)| Some((*child, io.identity(*child)?))).collect::<Option<Vec<_>>>()?;
    let paths = HotbarPaths {
        edges,
        identities,
        block: block_gradient,
        ability: ability_gradient,
        label,
        buttons: (block, ability),
    };
    paths.valid(io).then_some(paths)

}

fn ability_key(text: &str) -> Option<u16> {

    let mut chars = text.trim().chars();
    let key = chars.next()?;
    (chars.next().is_none() && key.is_ascii_alphanumeric()).then_some(key.to_ascii_uppercase() as u16)

}

#[derive(Clone)]
pub(super) struct CooldownSample {
    scope: Scope,
    paths: Arc<HotbarPaths>,
    observed: Instant,
    pub(super) progressing: bool,
    pub(super) ready_at: Option<Instant>,
    pub(super) block_value: f32,
    pub(super) ability_ready: Option<bool>,
    pub(super) key: Option<u16>,
}

impl CooldownSample {
    pub(super) fn parry_ready(&self, io: &dyn HotbarIo, now: Instant) -> bool {

        now.saturating_duration_since(self.observed) <= sample_age
            && self.block_value >= block_ready
            && self.paths.valid(io)
            && io.visible(self.paths.buttons.0) == Some(true)
            && io.gradient(self.paths.block).is_some_and(|value| value >= block_ready)

    }

    pub(super) fn remaining(&self, now: Instant) -> Option<f32> {

        if self.block_value >= block_ready {
            return Some(0.0);
        }
        self.progressing
            .then_some(self.ready_at)?
            .map(|ready| ready.saturating_duration_since(now).as_secs_f32() * 1000.0)

    }

    pub(super) fn revalidate(&self, io: &dyn HotbarIo, now: Instant) -> bool {

        now.saturating_duration_since(self.observed) <= sample_age
            && self.paths.valid(io)
            && io.visible(self.paths.buttons.0) == Some(true)
            && io.visible(self.paths.buttons.1) == Some(true)
            && io.gradient(self.paths.block).is_some_and(|value| value >= self.block_value && value < block_ready)
            && io.gradient(self.paths.ability).is_some_and(|value| value >= 0.5)
            && io.text(self.paths.label).as_deref().and_then(ability_key) == self.key

    }
}

#[derive(Default)]
pub(super) struct HotbarCache {
    scope: Option<Scope>,
    paths: Option<Arc<HotbarPaths>>,
    retry_at: Option<Instant>,
    previous: Option<(f32, Instant)>,
    ramp: Option<(f32, Instant)>,
    progress_at: Option<Instant>,
    ready_at: Option<Instant>,
}

impl HotbarCache {
    pub(super) fn sample(&mut self, io: &dyn HotbarIo, scope: Scope, now: Instant) -> Option<CooldownSample> {

        if self.scope != Some(scope) {
            *self = Self { scope: Some(scope), ..Self::default() };
        }
        if self.paths.as_ref().is_some_and(|paths| !paths.valid(io)) {

            self.paths = None;
            self.previous = None;
            self.ramp = None;
            self.progress_at = None;
            self.ready_at = None;
            self.retry_at = None;

        }
        if self.paths.is_none() && self.retry_at.is_none_or(|retry| now >= retry) {

            self.retry_at = Some(now + discovery_retry);
            self.paths = discover(io, scope.0).map(Arc::new);

        }
        let paths = self.paths.as_ref()?;
        if io.visible(paths.buttons.0) != Some(true) || io.visible(paths.buttons.1) != Some(true) {
            return None;
        }
        let value = io.gradient(paths.block)?;
        let previous = self.previous.filter(|(_, at)| now.saturating_duration_since(*at) <= sample_age);
        if value >= block_ready {

            self.ramp = None;
            self.ready_at = None;
            self.progress_at = None;

        } else if previous.is_some_and(|(old, _)| value > old + 0.00001) {

            self.progress_at = Some(now);
            if let Some((start, at)) = self.ramp {

                let elapsed = now.saturating_duration_since(at);
                if elapsed >= sample_age && value > start {

                    let seconds = (block_ready - value) * elapsed.as_secs_f32() / (value - start);
                    self.ready_at =
                        Duration::try_from_secs_f32(seconds).ok().and_then(|duration| now.checked_add(duration));

                }

            }

        } else if previous.is_none_or(|(old, _)| value < old)
            || self.progress_at.is_none_or(|at| now.saturating_duration_since(at) > sample_age)
        {

            self.ramp = Some((value, now));
            self.progress_at = None;
            self.ready_at = None;

        }
        self.previous = Some((value, now));
        Some(CooldownSample {
            scope,
            paths: paths.clone(),
            observed: now,
            block_value: value,
            progressing: self.progress_at.is_some_and(|at| now.saturating_duration_since(at) <= sample_age),
            ready_at: self.ready_at,
            ability_ready: io.gradient(paths.ability).map(|value| value >= 0.5),
            key: io.text(paths.label).as_deref().and_then(ability_key),
        })

    }
}

#[derive(Default)]
pub(super) struct ReaderState {
    request: Option<(Scope, u64)>,
    pub(super) result: Option<(CooldownSample, u64)>,
    stopped: bool,
}

#[derive(Default)]
pub(super) struct ReaderMailbox {
    pub(super) state: Mutex<ReaderState>,
    ready: Condvar,
    epoch: AtomicU64,
}

pub(super) struct HotbarWorker {
    pub(super) mailbox: Arc<ReaderMailbox>,
    pub(super) thread: Option<JoinHandle<()>>,
    pub(super) scope: Option<Scope>,
}
