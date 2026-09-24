use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::{Condvar, Mutex};

use super::cache::{fury_counter_candidate, fury_counter_progressed, parse_slashes_fury_counter};
use super::*;

type Scope = (usize, usize, usize);
type Label = (usize, usize);
const __RESULT_MAX_AGE: Duration = Duration::from_millis(100);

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
                    let current =
                        || shared.generation.load(Ordering::Acquire) == request.generation;
                    if !current() {
                        continue;
                    }
                    let label = discover(process.as_ref(), request, &mut candidates, &current);
                    let mut state = shared.state.lock();
                    if current() && !state.stopped {
                        state.result = Some(Discovery {
                            request,
                            label,
                            completed: Instant::now(),
                        });
                    }
                }
            })
            .map_err(|error| format!("counter reader could not start: {error}"))?;
        Ok(Self {
            mailbox,
            thread: Some(thread),
        })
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
            && now.saturating_duration_since(result.completed) <= __RESULT_MAX_AGE)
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
        return Some((label, ball));
    }
    if current()
        && let Some(visual) = visual_ball(process, ball)
        && let Some(label) = combo_counter(process, visual)
    {
        return Some((label, visual));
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
                let gui = Instance::new(process, player)
                    .find_child("PlayerGui")
                    .ok()
                    .flatten();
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
                && read_value::<u8>(process, address + offsets::gui_object::visible())
                    .ok()
                    .is_some_and(|v| v != 0)
                && let Ok(text) = read_string(process, address + offsets::gui_object::text())
                && let Some(candidate) = fury_counter_candidate(instance, root, score, &text)
            {
                observed.insert(address, candidate.value);
                if fury_counter_progressed(
                    candidates.get(&address).copied(),
                    candidate.value,
                    candidate.strong_context,
                ) {
                    if candidate.decisive {
                        *candidates = observed;
                        return Some((address, root));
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
    selected.map(|(_, _, label, root)| (label, root))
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
        && parse_slashes_fury_counter(
            &read_string(process, label + offsets::gui_object::text()).ok()?,
        )
        .is_some())
    .then_some(label)
}

fn visual_ball(process: &dyn ProcessIo, ball: usize) -> Option<usize> {
    let ball = Instance::new(process, ball);
    let folder = ball.parent().ok().flatten()?;
    if folder.name().ok().as_deref() != Some("Balls") {
        return None;
    }
    let name = ball.name().ok().filter(|name| !name.is_empty())?;
    let mut matches = children(process, folder.address, 32)
        .into_iter()
        .filter(|address| {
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
        let list = read_value::<usize>(
            process,
            address.checked_add(offsets::instance::children_start())?,
        )
        .ok()?;
        if list == 0 {
            return None;
        }
        let start = read_value::<usize>(process, list).ok()?;
        let end = read_value::<usize>(process, list.checked_add(offsets::instance::children_end())?)
            .ok()?;
        let count = end.checked_sub(start)?.checked_div(0x10)?.min(limit);
        if start == 0 || count == 0 {
            return None;
        }
        let mut entries = vec![[0_usize; 2]; count];
        process
            .read_bytes(start, bytemuck::cast_slice_mut(&mut entries))
            .ok()?;
        Some(
            entries
                .into_iter()
                .map(|entry| entry[0])
                .filter(|address| *address != 0)
                .collect(),
        )
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::ProcessError;
    use std::sync::mpsc;

    struct Memory {
        bytes: Mutex<HashMap<usize, u8>>,
        reads: Mutex<Vec<usize>>,
    }
    impl Memory {
        fn put<T: bytemuck::Pod>(&self, address: usize, value: T) {
            let mut bytes = self.bytes.lock();
            for (offset, byte) in bytemuck::bytes_of(&value).iter().enumerate() {
                bytes.insert(address + offset, *byte);
            }
        }
    }
    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.reads.lock().push(address);
            let bytes = self.bytes.lock();
            for (offset, byte) in buffer.iter_mut().enumerate() {
                *byte = bytes.get(&(address + offset)).copied().unwrap_or(0);
            }
            Ok(())
        }
    }

    fn idle_reader() -> FuryReader {
        FuryReader {
            mailbox: Arc::new(Mailbox::default()),
            thread: None,
        }
    }

    #[test]
    fn pending_discovery_is_replaced_and_never_queued() {
        let reader = idle_reader();
        reader.request((1, 2, 3), false);
        reader.request((4, 5, 6), true);
        let mut state = reader.mailbox.state.lock();
        assert_eq!(state.request.take().unwrap().scope, (4, 5, 6));
        assert!(state.request.is_none());
    }

    #[test]
    fn stale_discovery_cannot_survive_reset_respawn_or_age() {
        let reader = idle_reader();
        let now = Instant::now();
        let scope = (1, 2, 3);
        for (result_scope, generation, completed) in [
            ((1, 9, 3), 0, now),
            (scope, 0, now - Duration::from_secs(1)),
            (scope, 1, now),
        ] {
            reader.mailbox.state.lock().result = Some(Discovery {
                request: Request {
                    scope: result_scope,
                    generation,
                    wide: true,
                },
                label: Some((10, 1)),
                completed,
            });
            assert_eq!(reader.poll(scope, now), None);
        }
        reader.clear();
        reader.mailbox.state.lock().result = Some(Discovery {
            request: Request {
                scope,
                generation: 0,
                wide: true,
            },
            label: Some((10, 1)),
            completed: now,
        });
        assert_eq!(reader.poll(scope, now), None);
    }

    #[test]
    fn busy_mailbox_never_blocks_control() {
        let reader = idle_reader();
        let _held = reader.mailbox.state.lock();
        reader.request((1, 2, 3), true);
        assert_eq!(reader.poll((1, 2, 3), Instant::now()), None);
        reader.clear();
    }

    #[test]
    fn blocked_remote_discovery_does_not_block_control_reads() {
        struct SlowProcess {
            entered: mpsc::Sender<()>,
            release: Mutex<Option<mpsc::Receiver<()>>>,
        }
        impl ProcessIo for SlowProcess {
            fn read_bytes(&self, _: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
                if let Some(release) = self.release.lock().take() {
                    self.entered.send(()).unwrap();
                    release.recv_timeout(Duration::from_secs(3)).unwrap();
                }
                buffer.fill(0);
                Ok(())
            }
        }
        struct ControlProcess;
        impl ProcessIo for ControlProcess {
            fn read_bytes(&self, _: usize, _: &mut [u8]) -> Result<(), ProcessError> {
                panic!("discovery read escaped onto the control thread")
            }
        }
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let reader = FuryReader::spawn(Box::new(SlowProcess {
            entered: entered_tx,
            release: Mutex::new(Some(release_rx)),
        }))
        .unwrap();
        let mut cache = ReadCache {
            slashes_fury_reader: Some(reader),
            ..Default::default()
        };
        let now = Instant::now();
        assert_eq!(
            cache.read_slashes_fury_counter(&ControlProcess, 0x1000, 0x2000, 0x3000, true, now),
            None
        );
        entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let result = cache.read_slashes_fury_counter(
            &ControlProcess,
            0x1000,
            0x2000,
            0x3000,
            true,
            now + Duration::from_millis(50),
        );
        cache.clear_slashes_fury_counter();
        release_tx.send(()).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn visual_ball_combo_counter_is_found_at_zero_and_other_balls_are_excluded() {
        let process = Memory {
            bytes: Mutex::new(HashMap::new()),
            reads: Mutex::new(Vec::new()),
        };
        fn node(
            process: &Memory,
            address: usize,
            name: &[u8],
            class: &[u8],
            parent: usize,
            child_list: &[usize],
        ) {
            let data = address + 0x400;
            process.put(address + offsets::instance::name_container(), data);
            for (i, byte) in name.iter().enumerate() {
                process.put(data + offsets::instance::name() + i, *byte);
            }
            process.put(
                data + offsets::instance::name() + offsets::misc::string_length(),
                name.len() as u64,
            );
            process.put(address + offsets::instance::class_descriptor(), data + 0x100);
            process.put(data + 0x100 + offsets::instance::class_name(), data + 0x180);
            for (i, byte) in class.iter().enumerate() {
                process.put(data + 0x180 + i, *byte);
            }
            process.put(
                data + 0x180 + offsets::misc::string_length(),
                class.len() as u64,
            );
            process.put(address + offsets::instance::parent(), parent);
            process.put(address + offsets::instance::children_start(), data + 0x200);
            process.put(data + 0x200, data + 0x280);
            process.put(
                data + 0x200 + offsets::instance::children_end(),
                data + 0x280 + child_list.len() * 16,
            );
            for (i, child) in child_list.iter().enumerate() {
                process.put(data + 0x280 + i * 16, [*child, 0_usize]);
            }
        }
        let folder = 0x10000;
        let ball = 0x20000;
        let visual = 0x30000;
        let counter = 0x40000;
        let label = 0x50000;
        node(&process, folder, b"Balls", b"Folder", 0, &[ball, visual]);
        node(&process, ball, b"248", b"Part", folder, &[]);
        node(&process, visual, b"248", b"Part", folder, &[counter]);
        node(
            &process,
            counter,
            b"ComboCounter",
            b"BillboardGui",
            visual,
            &[label],
        );
        node(&process, label, b"TextLabel", b"TextLabel", counter, &[]);
        process.put(label + offsets::gui_object::visible(), 1_u8);
        process.put(label + offsets::gui_object::text(), b'0');
        process.put(
            label + offsets::gui_object::text() + offsets::misc::string_length(),
            1_u64,
        );
        let request = Request {
            scope: (ball, 0, 0),
            generation: 0,
            wide: false,
        };
        assert_eq!(
            discover(&process, request, &mut HashMap::new(), &|| true),
            Some((label, visual))
        );
        node(&process, visual, b"249", b"Part", folder, &[counter]);
        assert_eq!(
            discover(&process, request, &mut HashMap::new(), &|| true),
            None
        );
    }

    #[test]
    fn exact_ball_counter_skips_unrelated_roots_and_reads_current_text() {
        let process = Memory {
            bytes: Mutex::new(HashMap::new()),
            reads: Mutex::new(Vec::new()),
        };
        let ball = 0x1000_usize;
        let label = 0x2000_usize;
        let character = 0x9000_usize;
        let player = 0xa000_usize;
        process.put(ball + offsets::instance::children_start(), 0x3000_usize);
        process.put(0x3000, 0x4000_usize);
        process.put(0x3000 + offsets::instance::children_end(), 0x4010_usize);
        process.put(0x4000, [label, 0_usize]);
        process.put(label + offsets::instance::class_descriptor(), 0x5000_usize);
        process.put(0x5000 + offsets::instance::class_name(), 0x6000_usize);
        process.put(0x6000, *b"TextLabel");
        process.put(0x6000 + offsets::misc::string_length(), 9_u64);
        process.put(label + offsets::gui_object::visible(), 1_u8);
        process.put(label + offsets::gui_object::text(), *b"32/35");
        process.put(
            label + offsets::gui_object::text() + offsets::misc::string_length(),
            5_u64,
        );
        let scope = (ball, character, player);
        let found = discover(
            &process,
            Request {
                scope,
                generation: 0,
                wide: true,
            },
            &mut HashMap::new(),
            &|| true,
        );
        assert_eq!(found, Some((label, ball)));
        assert!(
            !process
                .reads
                .lock()
                .contains(&(character + offsets::instance::children_start()))
        );
        assert!(
            !process
                .reads
                .lock()
                .contains(&(player + offsets::instance::children_start()))
        );

        process.put(label + offsets::gui_object::text(), *b"35/35");
        process.reads.lock().clear();
        let mut cache = ReadCache {
            slashes_fury_scope: scope,
            slashes_fury_label: Some(label),
            slashes_fury_counter_value: Some(32),
            ..Default::default()
        };
        assert_eq!(
            cache.read_slashes_fury_counter(
                &process,
                ball,
                character,
                player,
                true,
                Instant::now()
            ),
            Some(35)
        );
        assert!(
            !process
                .reads
                .lock()
                .contains(&(ball + offsets::instance::children_start()))
        );
    }
}
