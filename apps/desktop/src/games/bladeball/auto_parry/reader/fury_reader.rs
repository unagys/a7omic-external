#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::{Condvar, Mutex};

use super::cache::{fury_counter_candidate, fury_counter_progressed, parse_slashes_fury_counter};
use super::*;

type Scope = (usize, usize, usize);
type Label = (usize, usize, Vec<(usize, usize)>);
const result_max_age: Duration = Duration::from_millis(100);

#[derive(Clone, Copy)]
struct Request {
    scope: Scope,
    generation: u64,
    wide: bool,
}

struct Discovery {
    request: Request,
    label: Option<Label>,
    completed: Instant,
}

#[derive(Default)]
struct State {
    request: Option<Request>,
    result: Option<Discovery>,
    stopped: bool,
}

#[derive(Default)]
struct Mailbox {
    state: Mutex<State>,
    ready: Condvar,
    generation: AtomicU64,
}

pub(crate) struct FuryReader {
    mailbox: Arc<Mailbox>,
    thread: Option<JoinHandle<()>>,
}

impl FuryReader {
    pub(crate) fn spawn(process: Box<dyn ProcessIo>) -> Result<Self, String> {

        let mailbox = Arc::new(Mailbox::default());
        let shared = mailbox.clone();
        let thread = thread::Builder::new()
            .name("bladeball-counter".into())
            .spawn(move || {

                let mut previous_scope = None;
                let mut candidates = HashMap::new();
                loop {

                    let request = {

                        let mut state = shared.state.lock();
                        while state.request.is_none() && !state.stopped {
                            shared.ready.wait(&mut state);
                        }
                        if state.stopped {
                            break;
                        }
                        state.request.take().unwrap()

                    };
                    if previous_scope != Some((request.scope, request.generation)) {

                        candidates.clear();
                        previous_scope = Some((request.scope, request.generation));

                    }
                    let current = || shared.generation.load(Ordering::Acquire) == request.generation;
                    if !current() {
                        continue;
                    }
                    let label = discover(process.as_ref(), request, &mut candidates, &current);
                    let mut state = shared.state.lock();
                    if current() && !state.stopped {
                        state.result = Some(Discovery { request, label, completed: Instant::now() });
                    }

                }

            })
            .map_err(|error| format!("counter reader could not start: {error}"))?;
        Ok(Self { mailbox, thread: Some(thread) })

    }

    pub(crate) fn request(&self, scope: Scope, wide: bool) {

        let Some(mut state) = self.mailbox.state.try_lock() else {
            return;
        };
        state.request = Some(Request {
            scope,
            generation: self.mailbox.generation.load(Ordering::Acquire),
            wide,
        });
        self.mailbox.ready.notify_one();

    }

    pub(crate) fn poll(&self, scope: Scope, now: Instant) -> Option<Label> {

        let result = self.mailbox.state.try_lock()?.result.take()?;
        (result.request.scope == scope
            && result.request.generation == self.mailbox.generation.load(Ordering::Acquire)
            && now.saturating_duration_since(result.completed) <= result_max_age)
            .then_some(result.label)
            .flatten()

    }

    pub(crate) fn clear(&self) {

        self.mailbox.generation.fetch_add(1, Ordering::AcqRel);
        if let Some(mut state) = self.mailbox.state.try_lock() {

            state.request = None;
            state.result = None;

        }

    }
}

impl Drop for FuryReader {
    fn drop(&mut self) {

        self.mailbox.generation.fetch_add(1, Ordering::AcqRel);
        {

            let mut state = self.mailbox.state.lock();
            state.stopped = true;
            state.request = None;

        }
        self.mailbox.ready.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }

    }
}

fn discover(
    process: &dyn ProcessIo,
    request: Request,
    candidates: &mut HashMap<usize, u8>,
    current: &impl Fn() -> bool,
) -> Option<Label> {

    let (ball, character, player) = request.scope;
    if let Some(label) = combo_counter(process, ball) {
        return capture_label(process, label, ball);
    }
    if current()
        && let Some(visual) = visual_ball(process, ball)
        && let Some(label) = combo_counter(process, visual)
    {
        return capture_label(process, label, visual);
    }
    let mut selected = None;
    let mut observed = HashMap::new();
    // resolve the expensive gui root only if the ball and character did not match.
    for lane in 0..if request.wide { 3 } else { 2 } {

        if !current() {
            return None;
        }
        let (root, score, budget, max_depth) = match lane {

            0 => (ball, 40, 128, 6),
            1 => (character, 50, 256, 6),
            _ => {

                let gui = Instance::new(process, player).find_child("PlayerGui").ok().flatten();
                (gui.map_or(0, |gui| gui.address), 60, 512, 10)

            }

        };
        if root == 0 {
            continue;
        }
        let mut queue = VecDeque::from([(root, 0)]);
        let mut seen = HashSet::from([root]);
        while let Some((address, depth)) = queue.pop_front() {

            if !current() {
                return None;
            }
            let instance = Instance::new(process, address);
            if depth > 0
                && instance.class().ok().as_deref() == Some("TextLabel")
                && read_value::<u8>(process, address + offsets::gui_object::visible()).ok().is_some_and(|v| v != 0)
                && let Ok(text) = read_string(process, address + offsets::gui_object::text())
                && let Some(candidate) = fury_counter_candidate(instance, root, score, &text)
            {

                observed.insert(address, candidate.value);
                if fury_counter_progressed(candidates.get(&address).copied(), candidate.value, candidate.strong_context)
                {

                    if candidate.decisive {
                        if let Some(label) = capture_label(process, address, root) {

                            *candidates = observed;
                            return Some(label);

                        }
                    }
                    let value = (candidate.score, std::cmp::Reverse(depth), address, root);
                    if selected.is_none_or(|old| value > old) {
                        selected = Some(value);
                    }

                }

            }
            if depth < max_depth && seen.len() < budget {
                for child in children(process, address, budget - seen.len()) {
                    if seen.insert(child) {
                        queue.push_back((child, depth + 1));
                    }
                }
            }

        }

    }
    *candidates = observed;
    selected.and_then(|(_, _, label, root)| capture_label(process, label, root))

}

fn capture_label(process: &dyn ProcessIo, label: usize, root: usize) -> Option<Label> {

    let mut parents = Vec::new();
    let mut address = label;
    for _ in 0..12 {

        let parent = read_value::<usize>(process, address + offsets::instance::parent()).ok()?;
        if parent == 0 || parent == address {
            return None;
        }
        parents.push((address, parent));
        if address == root {
            return Some((label, root, parents));
        }
        address = parent;

    }
    None

}

fn named_child(process: &dyn ProcessIo, root: usize, name: &str) -> Option<usize> {

    children(process, root, 128)
        .into_iter()
        .find(|address| Instance::new(process, *address).name().ok().as_deref() == Some(name))

}

fn combo_counter(process: &dyn ProcessIo, ball: usize) -> Option<usize> {

    let counter = named_child(process, ball, "ComboCounter")?;
    if Instance::new(process, counter).class().ok().as_deref() != Some("BillboardGui") {
        return None;
    }
    let label = named_child(process, counter, "TextLabel")?;
    (Instance::new(process, label).class().ok().as_deref() == Some("TextLabel")
        && read_value::<u8>(process, label + offsets::gui_object::visible()).ok()? != 0
        && parse_slashes_fury_counter(&read_string(process, label + offsets::gui_object::text()).ok()?).is_some())
    .then_some(label)

}

fn visual_ball(process: &dyn ProcessIo, ball: usize) -> Option<usize> {

    let ball = Instance::new(process, ball);
    let folder = ball.parent().ok().flatten()?;
    if folder.name().ok().as_deref() != Some("Balls") {
        return None;
    }
    let name = ball.name().ok().filter(|name| !name.is_empty())?;
    let mut matches = children(process, folder.address, 32).into_iter().filter(|address| {

        let candidate = Instance::new(process, *address);
        *address != ball.address
            && candidate.name().ok().as_deref() == Some(name.as_str())
            && matches!(
                    candidate.class().ok().as_deref(),
                    Some("Part" | "MeshPart" | "UnionOperation")
                )

    });
    let visual = matches.next()?;
    matches.next().is_none().then_some(visual)

}

fn children(process: &dyn ProcessIo, address: usize, limit: usize) -> Vec<usize> {

    let read = || -> Option<Vec<usize>> {

        let list = read_value::<usize>(process, address.checked_add(offsets::instance::children_start())?).ok()?;
        if list == 0 {
            return None;
        }
        let start = read_value::<usize>(process, list).ok()?;
        let end = read_value::<usize>(process, list.checked_add(offsets::instance::children_end())?).ok()?;
        let count = end.checked_sub(start)?.checked_div(0x10)?.min(limit);
        if start == 0 || count == 0 {
            return None;
        }
        let mut entries = vec![[0_usize; 2]; count];
        process.read_bytes(start, bytemuck::cast_slice_mut(&mut entries)).ok()?;
        Some(entries.into_iter().map(|entry| entry[0]).filter(|address| *address != 0).collect())

    };
    read().unwrap_or_default()

}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/reader/fury_reader/inline_tests.rs"]
mod tests;
