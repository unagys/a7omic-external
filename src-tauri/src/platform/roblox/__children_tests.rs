use super::*;
use bytemuck::{Pod, bytes_of};
use std::collections::HashMap;
use std::sync::Mutex;

const __root: usize = 0x1000;
const __list: usize = 0x2000;
const __entries: usize = 0x3000;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    change_after_read: Mutex<Option<(usize, usize, usize)>>,
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {
        let mut bytes = self.bytes.lock().unwrap();
        bytes.extend(
            bytes_of(&value)
                .iter()
                .enumerate()
                .map(|(index, byte)| (address + index, *byte)),
        );
    }

    fn children(&self, root: usize, list: usize, entries: usize, children: &[usize]) {
        self.set(root + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(
            list + offsets::instance::__children_end,
            entries + children.len() * 0x10,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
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
        memory.set(__list + offsets::instance::__children_end, end);
        assert!(
            Instance::new(&memory, __root)
                .children_complete(16)
                .is_err()
        );
    }
    let memory = memory();
    *memory.change_after_read.lock().unwrap() = Some((
        __entries,
        __list + offsets::instance::__children_end,
        __entries + 0x10,
    ));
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
