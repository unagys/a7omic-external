use super::*;
use bytemuck::{Pod, bytes_of};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const __root: usize = 0x1000;
const __list: usize = 0x2000;
const __entries: usize = 0x3000;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    change_after_read: Mutex<Option<(usize, usize, usize)>>,
    reads: AtomicUsize,
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {

        let mut bytes = self.bytes.lock().unwrap();
        bytes.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn children(&self, root: usize, list: usize, entries: usize, children: &[usize]) {

        self.set(root + offsets::instance::children_start(), list);
        self.set(list, entries);
        self.set(list + offsets::instance::children_end(), entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        {

            let bytes = self.bytes.lock().unwrap();
            for (index, byte) in buffer.iter_mut().enumerate() {
                *byte = bytes.get(&(address + index)).copied().unwrap_or(0);
            }

        }
        let mut pending = self.change_after_read.lock().unwrap();
        if let Some((trigger, target, value)) = *pending
            && address == trigger
        {

            self.set(target, value);
            *pending = None;

        }
        Ok(())

    }
}

fn memory() -> Memory {

    let memory = Memory::default();
    memory.children(__root, __list, __entries, &[0x4000, 0x5000]);
    memory

}

#[test]
fn bounded_descendants_stop_before_extra_reads() {

    let memory = memory();
    let root = Instance::new(&memory, __root);

    assert!(root.descendants(0, 10).unwrap().is_empty());
    assert_eq!(memory.reads.load(Ordering::Relaxed), 0);

    let found = root.descendants(2, 10).unwrap();
    assert_eq!(found.iter().map(|(instance, _)| instance.address).collect::<Vec<_>>(), vec![__root, 0x4000]);
    assert_eq!(memory.reads.load(Ordering::Relaxed), 5);

}

#[test]
fn complete_children_preserve_the_whole_list_and_reject_truncation() {

    let memory = memory();
    let root = Instance::new(&memory, __root);
    let children = root.children_complete(2).unwrap();
    assert_eq!(
        children
            .iter()
            .map(|child| child.address)
            .collect::<Vec<_>>(),
        vec![0x4000, 0x5000]
    );
    assert!(root.children_complete(1).is_err());

}

#[test]
fn malformed_or_changing_child_headers_are_not_empty_successes() {

    for end in [__entries - 1, __entries + 1, 0] {

        let memory = memory();
        memory.set(__list + offsets::instance::children_end(), end);
        assert!(
            Instance::new(&memory, __root)
                .children_complete(16)
                .is_err()
        );

    }
    let memory = memory();
    *memory.change_after_read.lock().unwrap() =
        Some((__entries, __list + offsets::instance::children_end(), __entries + 0x10));
    assert!(
        Instance::new(&memory, __root)
            .children_complete(16)
            .is_err()
    );

}

#[test]
fn incomplete_child_entries_are_not_silently_dropped() {

    for address in [0, 1, usize::MAX] {

        let memory = memory();
        memory.set(__entries, address);
        assert!(
            Instance::new(&memory, __root)
                .children_complete(16)
                .is_err()
        );

    }

}

#[test]
fn complete_descendants_reject_node_depth_and_cycle_limits() {

    let memory = memory();
    let root = Instance::new(&memory, __root);
    assert!(root.descendants_complete(3, 1).is_ok());
    assert!(root.descendants_complete(2, 1).is_err());
    assert!(root.descendants_complete(3, 0).is_err());
    memory.children(0x4000, 0x6000, 0x7000, &[__root]);
    assert!(root.descendants_complete(10, 10).is_err());

}

struct ObservedMemory {
    memory: Memory,
    trace: Mutex<Vec<usize>>,
    failure: Option<usize>,
}

impl ProcessIo for ObservedMemory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.trace.lock().unwrap().push(address);
        if self.failure == Some(address) {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        }
        self.memory.read_bytes(address, buffer)

    }
}

#[test]
fn wide_descendants_keep_the_bfs_prefix_with_bounded_admission() {

    let memory = memory();
    let first = (0..2600).map(|index| 0x200000 + index * 0x100).collect::<Vec<_>>();
    let second = (0..2600).map(|index| 0x400000 + index * 0x100).collect::<Vec<_>>();
    memory.children(0x4000, 0x8000, 0x100000, &first);
    memory.children(0x5000, 0x9000, 0x120000, &second);
    let expected = [(__root, 0), (0x4000, 1), (0x5000, 1)]
        .into_iter()
        .chain(first.iter().chain(&second).map(|address| (*address, 2)))
        .take(4096)
        .collect::<Vec<_>>();
    let found = Instance::new(&memory, __root).descendants(4096, 12).unwrap();
    assert_eq!(found.iter().map(|(node, depth)| (node.address, *depth)).collect::<Vec<_>>(), expected);
    assert_eq!(memory.reads.load(Ordering::Relaxed), 9303);

}

#[test]
fn cached_descendants_preserve_limits_duplicates_and_root_read_ownership() {

    let memory = memory();
    memory.children(0x4000, 0x8000, 0xa000, &[0x5000, 0x6000, __root]);
    memory.children(0x5000, 0x9000, 0xb000, &[0x6000, 0x7000]);
    memory.children(0x6000, 0xc000, 0xd000, &[__root]);
    let observed = ObservedMemory { memory, trace: Mutex::new(Vec::new()), failure: None };
    let root = Instance::new(&observed, __root);
    let children = [0x4000, 0x4000, __root, 0x5000].map(|address| Instance::new(&observed, address));
    assert!(root.descendants_from_children(&children, 0, 10).unwrap().is_empty());
    for (limit, depth) in [(1, 10), (10, 0)] {

        let found = root.descendants_from_children(&children, limit, depth).unwrap();
        assert_eq!(found.iter().map(|(node, depth)| (node.address, *depth)).collect::<Vec<_>>(), vec![(__root, 0)]);

    }
    assert!(observed.trace.lock().unwrap().is_empty());
    let found = root.descendants_from_children(&children, 5, 2).unwrap();
    assert_eq!(
        found.iter().map(|(node, depth)| (node.address, *depth)).collect::<Vec<_>>(),
        vec![(__root, 0), (0x4000, 1), (0x5000, 1), (0x6000, 2), (0x7000, 2)]
    );
    assert_eq!(observed.memory.reads.load(Ordering::Relaxed), 11);
    assert!(!observed.trace.lock().unwrap().contains(&(__root + offsets::instance::children_start())));

    observed.memory.children(__root, __list, __entries, &[0x7000]);
    let fresh = root.descendants(2, 2).unwrap();
    assert_eq!(fresh.iter().map(|(node, depth)| (node.address, *depth)).collect::<Vec<_>>(), vec![(__root, 0), (0x7000, 1)]);
    let cached = root.descendants_from_children(&children, 2, 2).unwrap();
    assert_eq!(cached.iter().map(|(node, depth)| (node.address, *depth)).collect::<Vec<_>>(), vec![(__root, 0), (0x4000, 1)]);

}

#[test]
fn full_admission_keeps_errors_from_expandable_prefix_nodes() {

    let memory = memory();
    memory.children(0x4000, 0x8000, 0xa000, &[0x6000]);
    let failure = 0x5000 + offsets::instance::children_start();
    let observed = ObservedMemory {
        memory,
        trace: Mutex::new(Vec::new()),
        failure: Some(failure),
    };
    assert!(matches!(
        Instance::new(&observed, __root).descendants(4, 2),
        Err(ProcessError::PartialTransfer { address, .. }) if address == failure
    ));
    assert_eq!(observed.trace.lock().unwrap().last(), Some(&failure));
    assert_eq!(observed.trace.lock().unwrap().len(), 10);

}
