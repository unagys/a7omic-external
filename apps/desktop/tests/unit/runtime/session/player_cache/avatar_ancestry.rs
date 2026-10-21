use super::*;
use bytemuck::{Pod, bytes_of};
use crate::process::{ProcessError, ProcessIo};
use std::sync::Mutex;

const character_address: usize = 0x10000;
const part_address: usize = 0x20000;
const first: usize = 0x30000;
const second: usize = 0x40000;

#[derive(Default)]
struct Memory {
    bytes: HashMap<usize, u8>,
    reads: Mutex<Vec<usize>>,
    fail_at: Option<usize>,
}

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.bytes.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn link(&mut self, address: usize, parent: usize, class: &str) {

        self.set(address + offsets::instance::parent(), parent);
        let descriptor = address + 0x100000;
        let text = descriptor + 0x800;

        self.set(address + offsets::instance::class_descriptor(), descriptor);
        self.set(descriptor + offsets::instance::class_name(), text);
        self.set(text + offsets::misc::string_length(), class.len() as u64);
        self.bytes.extend(class.bytes().enumerate().map(|(index, byte)| (text + index, byte)));

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().unwrap().push(address);
        if self.fail_at == Some(address) {
            return Err(ProcessError::InvalidString);
        }
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = self.bytes.get(&(address + index)).copied().unwrap_or(0);
        }
        Ok(())

    }
}

fn baseline(character: Instance<'_>, part: Instance<'_>, body_parts: &HashSet<usize>) -> Result<bool, String> {

    let mut current = part;
    let mut accessory = false;
    let mut nested_model = false;
    let mut seen = HashSet::new();
    for _ in 0..__mesh_depth_limit {

        let Some(parent) = current.parent().map_err(string_error)? else {
            return Ok(false);
        };
        if !seen.insert(parent.address) {
            return Ok(false);
        }
        if parent.address == character.address {
            return Ok(accessory || !nested_model);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {

            "Tool" => return Ok(false),
            "Accessory" | "Accoutrement" => accessory = true,
            "Model" => nested_model = true,
            _ => {}

        }
        current = parent;

    }
    Ok(false)

}

fn compare(memory: &Memory, body_parts: &[usize]) -> Result<bool, String> {

    let body = body_parts.iter().copied().collect::<HashSet<_>>();
    let character = Instance::new(memory, character_address);
    let part = Instance::new(memory, part_address);

    memory.reads.lock().unwrap().clear();
    let expected = baseline(character, part, &body);
    let expected_reads = memory.reads.lock().unwrap().clone();
    memory.reads.lock().unwrap().clear();
    let actual = is_avatar_mesh(character, part, &body);

    assert_eq!(actual, expected);
    assert_eq!(*memory.reads.lock().unwrap(), expected_reads);
    actual

}

#[test]
fn direct_and_detached_meshes_keep_parent_reads_and_acceptance() {

    let mut memory = Memory::default();

    memory.link(part_address, character_address, "MeshPart");
    assert_eq!(compare(&memory, &[]), Ok(true));
    assert_eq!(*memory.reads.lock().unwrap(), vec![part_address + offsets::instance::parent()]);
    memory.link(part_address, 0, "MeshPart");
    assert_eq!(compare(&memory, &[]), Ok(false));

}

#[test]
fn accessory_model_and_tool_ancestry_keep_original_class_decisions() {

    let mut memory = Memory::default();

    memory.link(part_address, first, "MeshPart");
    memory.link(first, second, "Model");
    for class in ["Accessory", "Accoutrement", "Folder", "Tool"] {

        memory.link(second, character_address, class);
        assert_eq!(compare(&memory, &[]), Ok(matches!(class, "Accessory" | "Accoutrement")));

    }
    memory.link(first, character_address, "Folder");
    assert_eq!(compare(&memory, &[]), Ok(true));
    memory.link(first, character_address, "Model");
    assert_eq!(compare(&memory, &[]), Ok(false));

}

#[test]
fn self_and_multi_node_cycles_stop_before_repeating_class_reads() {

    let mut memory = Memory::default();

    memory.link(part_address, first, "MeshPart");
    memory.link(first, first, "Accessory");
    assert_eq!(compare(&memory, &[]), Ok(false));
    memory.link(first, second, "Accessory");
    memory.link(second, first, "Model");
    assert_eq!(compare(&memory, &[]), Ok(false));
    let reads = memory.reads.lock().unwrap();

    assert_eq!(reads.iter().filter(|address| **address == first + offsets::instance::class_descriptor()).count(), 1);
    assert_eq!(reads.iter().filter(|address| **address == second + offsets::instance::class_descriptor()).count(), 1);

}

#[test]
fn character_acceptance_at_the_last_parent_keeps_the_exact_depth_bound() {

    for length in [__mesh_depth_limit as usize, __mesh_depth_limit as usize + 1] {

        let mut memory = Memory::default();
        let mut current = part_address;
        for index in 0..length {

            let parent = if index + 1 == length {
                character_address
            } else {
                first + index * 0x1000
            };

            memory.link(current, parent, "Folder");
            current = parent;

        }
        assert_eq!(compare(&memory, &[]), Ok(length == __mesh_depth_limit as usize));
        let count = memory
            .reads
            .lock()
            .unwrap()
            .iter()
            .filter(|address| {
                **address == part_address + offsets::instance::parent()
                    || (0..length).any(|index| **address == first + index * 0x1000 + offsets::instance::parent())
            })
            .count();

        assert_eq!(count, __mesh_depth_limit as usize);

    }

}

#[test]
fn known_body_ownership_still_stops_before_optional_class_reads() {

    let mut memory = Memory::default();

    memory.link(part_address, first, "MeshPart");
    memory.link(first, 0, "Tool");
    memory.fail_at = Some(first + offsets::instance::class_descriptor());
    assert_eq!(compare(&memory, &[first]), Ok(true));
    assert_eq!(*memory.reads.lock().unwrap(), vec![part_address + offsets::instance::parent()]);

}

#[test]
fn unreadable_parent_and_class_errors_preserve_the_complete_read_trace() {

    let mut memory = Memory::default();

    memory.link(part_address, first, "MeshPart");
    memory.link(first, character_address, "Accessory");
    for address in [
        part_address + offsets::instance::parent(),
        first + offsets::instance::class_descriptor(),
        first + offsets::instance::parent(),
    ] {

        memory.fail_at = Some(address);
        assert!(compare(&memory, &[]).is_err());

    }

}

#[test]
fn reparenting_and_address_reuse_are_read_fresh_on_every_validation() {

    let mut memory = Memory::default();

    memory.link(part_address, first, "MeshPart");
    memory.link(first, character_address, "Accessory");
    assert_eq!(compare(&memory, &[]), Ok(true));
    memory.link(first, 0, "Accessory");
    assert_eq!(compare(&memory, &[]), Ok(false));
    memory.link(first, character_address, "Tool");
    assert_eq!(compare(&memory, &[]), Ok(false));
    memory.link(first, character_address, "Accoutrement");
    assert_eq!(compare(&memory, &[]), Ok(true));

}
