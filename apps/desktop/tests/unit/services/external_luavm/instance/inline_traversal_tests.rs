use super::*;
use crate::services::external_luavm::control::RunOutcome;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicUsize;

struct GraphProcess {
    memory: Mutex<BTreeMap<usize, usize>>,
    child_headers: Mutex<HashSet<usize>>,
    child_reads: AtomicUsize,
    current: AtomicBool,
}

impl GraphProcess {
    fn new(graph: &[(usize, Vec<usize>)]) -> Arc<Self> {

        let process = Arc::new(Self {
            memory: Mutex::new(BTreeMap::new()),
            child_headers: Mutex::new(HashSet::new()),
            child_reads: AtomicUsize::new(0),
            current: AtomicBool::new(true),
        });
        process.replace(graph);

        process

    }

    fn replace(&self, graph: &[(usize, Vec<usize>)]) {

        let mut nodes = HashSet::from([1]);
        for (id, children) in graph {

            nodes.insert(*id);
            nodes.extend(children);

        }
        let mut memory = BTreeMap::new();
        let mut headers = HashSet::new();
        for id in nodes {

            let header = address(id) + offsets::instance::children_start();
            headers.insert(header);
            memory.insert(header, 0);

        }
        for (id, children) in graph {

            if children.is_empty() {
                continue;
            }
            let list = 0x1_0000_0000 + id * 0x2_0000;
            let start = list + 0x1_000;
            memory.insert(address(*id) + offsets::instance::children_start(), list);
            memory.insert(list, start);
            memory.insert(list + offsets::instance::children_end(), start + children.len() * 0x10);
            for (index, child) in children.iter().enumerate() {
                memory.insert(start + index * 0x10, address(*child));
            }

        }
        *self.memory.lock() = memory;
        *self.child_headers.lock() = headers;
        self.child_reads.store(0, Ordering::Release);

    }
}

impl ProcessIo for GraphProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if buffer.len() != std::mem::size_of::<usize>() {
            return Err(ProcessError::InvalidString);
        }
        if self.child_headers.lock().contains(&address) {
            self.child_reads.fetch_add(1, Ordering::Relaxed);
        }
        let value = self.memory.lock().get(&address).copied().ok_or(ProcessError::InvalidString)?;
        buffer.copy_from_slice(&value.to_le_bytes());

        Ok(())

    }
}

impl LuaVmProcess for GraphProcess {
    fn require_current(&self) -> Result<(), String> {

        self.current
            .load(Ordering::Acquire)
            .then_some(())
            .ok_or_else(|| "fixture target is stale".to_string())

    }

    fn module_base(&self) -> usize {

        0x1_4000_0000

    }

    fn module_size(&self) -> usize {

        0x1000_0000

    }

    fn client_bounds(&self) -> Option<WindowBounds> {

        None

    }

    fn foreground(&self) -> bool {

        false

    }

    fn target_hwnd(&self) -> usize {

        0

    }

    fn cursor_position(&self) -> Option<Vec2> {

        None

    }

    fn client_version(&self) -> &str {

        "version-fixture"

    }

    fn executable_sha256(&self) -> &str {

        ""

    }

    fn device_id(&self) -> Option<String> {

        None

    }

    fn check_private_data(&self, _address: usize, _count: usize, _writable: bool) -> Result<(), String> {

        Err("fixture has no private write access".to_string())

    }

    fn write_private_data(&self, _address: usize, _bytes: &[u8]) -> Result<(), String> {

        Err("fixture has no private write access".to_string())

    }

    fn write_fastflag(&self, _offset: usize, _bytes: &[u8; 4]) -> Result<(), String> {

        Err("fixture has no private write access".to_string())

    }

    fn can_write(&self) -> bool {

        false

    }
}

fn address(id: usize) -> usize {

    0x1_000 + id * 0x1_0000

}

fn run(process: &Arc<GraphProcess>, source: &str) -> (RunOutcome, Vec<String>) {

    let run_id = format!("traversal-{}", uuid::Uuid::new_v4());
    let target = ExternalLuaVmTarget {
        process: process.clone(),
        input: None,
        app: None,
        addresses: ResolvedAddresses {
            data_model: address(1),
            workspace: address(1),
            ..Default::default()
        },
        user_input_service: Arc::new(std::sync::OnceLock::new()),
        generation: run_id.clone(),
    };
    let lines = Arc::new(Mutex::new(Vec::new()));
    let output = lines.clone();
    let outcome = run_script(
        &run_id,
        "traversal",
        source,
        Some(10_000),
        false,
        false,
        false,
        target,
        std::env::temp_dir().join(&run_id),
        Arc::new(AtomicBool::new(false)),
        Arc::new(move |_, line| output.lock().push(line)),
    );
    let lines = lines.lock().clone();

    (outcome, lines)

}

#[test]
fn wide_descendants_stop_admission_before_the_frontier_exceeds_the_limit() {

    let process = GraphProcess::new(&[(1, vec![2, 3]), (2, (4..2_604).collect()), (3, (2_604..5_204).collect())]);
    let source = format!(
        "local nodes = workspace:GetDescendants()
         assert(#nodes == {})
         assert(nodes[1].Address == {})
         assert(nodes[2].Address == {})
         assert(nodes[#nodes].Address == {})
         print('bounded')",
        __descendant_limit,
        address(2),
        address(3),
        address(__descendant_limit + 1),
    );
    let (outcome, lines) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["bounded"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 3);

}

#[test]
fn cycles_and_duplicate_children_preserve_breadth_first_unique_results() {

    let process = GraphProcess::new(&[(1, vec![2, 2, 3, 1]), (2, vec![1, 4, 4]), (3, vec![4])]);
    let source = format!(
        "local nodes = workspace:GetDescendants()
         assert(#nodes == 3)
         assert(nodes[1].Address == {})
         assert(nodes[2].Address == {})
         assert(nodes[3].Address == {})
         print('unique')",
        address(2),
        address(3),
        address(4),
    );
    let (outcome, lines) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["unique"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 4);

}

#[test]
fn depth_limit_keeps_the_last_level_without_reading_its_children() {

    let graph = (1..=usize::from(__descendant_depth) + 2).map(|id| (id, vec![id + 1])).collect::<Vec<_>>();
    let process = GraphProcess::new(&graph);
    let source = format!(
        "local nodes = workspace:GetDescendants()
         assert(#nodes == {})
         assert(nodes[#nodes].Address == {})
         print('depth')",
        __descendant_depth,
        address(usize::from(__descendant_depth) + 1),
    );
    let (outcome, lines) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["depth"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), usize::from(__descendant_depth));

}

#[test]
fn creating_userdata_does_not_discover_children_and_an_empty_root_reads_once() {

    let process = GraphProcess::new(&[]);
    let (outcome, _) = run(&process, "local node = workspace; assert(node.Address > 0)");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 0);

    let (outcome, lines) = run(&process, "assert(#workspace:GetDescendants() == 0); print('empty')");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["empty"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 1);

}

#[test]
fn repeated_calls_rescan_each_parent_once_and_observe_replaced_children() {

    let process = GraphProcess::new(&[(1, vec![2])]);
    let source = format!(
        "local nodes = workspace:GetDescendants(); assert(#nodes == 1 and nodes[1].Address == {})",
        address(2),
    );
    let (outcome, _) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 2);

    process.replace(&[(1, vec![3])]);
    let source = format!(
        "local first = workspace:GetDescendants()
         local second = workspace:GetDescendants()
         assert(#first == 1 and #second == 1)
         assert(first[1].Address == {} and second[1].Address == {})
         print('fresh')",
        address(3),
        address(3),
    );
    let (outcome, lines) = run(&process, &source);

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Succeeded, "{:?}", outcome.error);
    assert_eq!(lines, ["fresh"]);
    assert_eq!(process.child_reads.load(Ordering::Acquire), 4);

}

#[test]
fn a_stale_target_rejects_discovery_before_reading_any_child_header() {

    let process = GraphProcess::new(&[(1, vec![2])]);
    process.current.store(false, Ordering::Release);
    let (outcome, _) = run(&process, "workspace:GetDescendants()");

    assert_eq!(outcome.status, ExternalLuaVmRunStatus::Failed);
    assert!(outcome.error.as_deref().is_some_and(|error| error.contains("fixture target is stale")));
    assert_eq!(process.child_reads.load(Ordering::Acquire), 0);

}

#[path = "inline_search_tests.rs"]
mod search;
