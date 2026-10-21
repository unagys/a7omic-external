#![allow(non_upper_case_globals)]
use super::*;
use bytemuck::{Pod, bytes_of};
use crate::process::{ProcessError, ProcessIo};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const root: usize = 0x10000;
const list: usize = 0x20000;
const entries: usize = 0x30000;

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

    fn fixture(names: &[&str]) -> Self {

        let mut memory = Self::default();
        memory.set(root + offsets::instance::children_start(), list);
        memory.set(list, entries);
        memory.set(list + offsets::instance::children_end(), entries + names.len() * 0x10);
        for (index, name) in names.iter().enumerate() {

            let child = 0x40000 + index * 0x1000;
            let container = 0x100000 + index * 0x1000;
            let string = container + offsets::instance::name();
            memory.set(entries + index * 0x10, child);
            memory.set(child + offsets::instance::name_container(), container);
            memory.set(string + offsets::misc::string_length(), name.len() as u64);
            let data = if name.len() >= 16 {

                let data = container + 0x800;
                memory.set(string, data);
                data

            } else {
                string
            };
            memory.bytes.extend(name.bytes().enumerate().map(|(index, byte)| (data + index, byte)));

        }
        memory

    }

    fn count(&self, address: usize) -> usize {

        self.reads.lock().unwrap().iter().filter(|read| **read == address).count()

    }

    fn set_class(&mut self, address: usize, class: &str) {

        let descriptor = address + 0x200000;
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

fn collect(memory: &Memory, cached: bool) -> (HashMap<String, usize>, Result<(), String>) {

    let character = Instance::new(memory, root);
    let mut avatar_cache = AvatarCache::default();
    let (mut parts, mut addresses, mut rotations, mut sizes) =
        (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    let result = if cached {
        character.children().map_err(string_error).and_then(|children| {

            let mut names = vec![None; children.len()];
            read_avatar_parts(
                memory,
                character,
                &children,
                &mut names,
                None,
                &mut parts,
                &mut addresses,
                &mut rotations,
                &mut sizes,
                &mut avatar_cache,
                std::time::Instant::now(),
            )

        })
    } else {
        (|| {

            for name in part_names {
                if let Some(part) = character.find_child(name).map_err(string_error)? {
                    add_avatar_part(
                        part,
                        (*name).to_string(),
                        None,
                        &mut parts,
                        &mut addresses,
                        &mut rotations,
                        &mut sizes,
                    )?;
                }
            }
            // fixtures contain body parts and non-rendered children only.
            character.descendants(usize::MAX, u16::MAX).map_err(string_error)?;
            Ok(())

        })()
    };
    (addresses, result)

}

#[test]
fn direct_children_cache_skips_repeated_entries_and_refreshes_replacement() {

    let mut memory = Memory::fixture(&["Head", "HumanoidRootPart"]);
    let now = Instant::now();
    let mut cache = AvatarCache::default();
    cache.set_scope(1, 2, 3);
    let first = cache.direct_children(&memory, Instance::new(&memory, root), now).unwrap();
    assert_eq!(first[0].address, 0x40000);
    let reads = memory.count(entries);
    let second = cache
        .direct_children(&memory, Instance::new(&memory, root), now + Duration::from_millis(50))
        .unwrap();
    assert_eq!(second[0].address, 0x40000);
    assert_eq!(memory.count(entries), reads);

    memory.set(entries, 0x70000_usize);
    let replaced = cache
        .direct_children(&memory, Instance::new(&memory, root), now + Duration::from_millis(100))
        .unwrap();
    assert_eq!(replaced[0].address, 0x70000);
    assert_eq!(memory.count(entries), reads + 1);

}

#[test]
fn body_discovery_reuses_one_list_and_preserves_first_named_matches() {

    let mut names = part_names.iter().rev().copied().collect::<Vec<_>>();
    names.insert(0, "Accessory");
    names.push("Head");
    let before = Memory::fixture(&names);
    let after = Memory::fixture(&names);
    for _ in 0..3 {

        let expected = collect(&before, false);
        let actual = collect(&after, true);
        assert_eq!(actual, expected);
        assert!(actual.1.is_ok());
        assert_eq!(actual.0.len(), part_names.len());
        assert_eq!(actual.0["Head"], 0x40000 + 21 * 0x1000);

    }

    let header = root + offsets::instance::children_start();
    assert_eq!(before.count(header), 66);
    // the avatar traversal reuses the root list from the same roster pass.
    assert_eq!(after.count(header), 3);
    for index in 0..names.len() {
        assert!(after.count(0x40000 + index * 0x1000 + offsets::instance::name_container()) <= 3);
    }

    let combined = Memory::fixture(&names);
    let character = Instance::new(&combined, root);
    let children = character.children().unwrap();
    let mut child_names = vec![None; children.len()];
    let root_instance = find_child(&children, &mut child_names, "HumanoidRootPart").unwrap().unwrap();
    assert_eq!(root_instance.address, 0x40000 + 20 * 0x1000);

    let (mut parts, mut addresses, mut rotations, mut sizes) =
        (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    read_avatar_parts(
        &combined,
        character,
        &children,
        &mut child_names,
        None,
        &mut parts,
        &mut addresses,
        &mut rotations,
        &mut sizes,
        &mut AvatarCache::default(),
        std::time::Instant::now(),
    )
    .unwrap();
    assert_eq!(addresses.len(), part_names.len());
    assert_eq!(addresses["Head"], 0x40000 + 21 * 0x1000);
    for index in 0..=21 {
        assert_eq!(combined.count(0x40000 + index * 0x1000 + offsets::instance::name_container()), 1);
    }
    assert_eq!(combined.count(0x40000 + 22 * 0x1000 + offsets::instance::name_container()), 0);

}

#[test]
fn body_discovery_preserves_partial_results_on_unreadable_names() {

    let names = ["Head", "Head", "HumanoidRootPart", "Accessory"];
    for index in 0..names.len() {

        let mut before = Memory::fixture(&names);
        let mut after = Memory::fixture(&names);
        before.fail_at = Some(0x40000 + index * 0x1000 + offsets::instance::name_container());
        after.fail_at = before.fail_at;

        let expected = collect(&before, false);
        assert!(expected.1.is_err());
        assert_eq!(collect(&after, true), expected);

    }

}

#[test]
fn body_discovery_handles_missing_lists_and_read_errors() {

    let mut before = Memory::fixture(&[]);
    let mut after = Memory::fixture(&[]);
    assert_eq!(collect(&after, true), collect(&before, false));
    before.fail_at = Some(root + offsets::instance::children_start());
    after.fail_at = before.fail_at;
    let expected = collect(&before, false);
    assert!(expected.1.is_err());
    assert_eq!(collect(&after, true), expected);

}

#[test]
fn body_discovery_does_not_reuse_a_replaced_child_from_an_earlier_pass() {

    let mut memory = Memory::fixture(&["Head"]);
    let first = collect(&memory, true);
    assert!(first.1.is_ok());
    assert_eq!(first.0["Head"], 0x40000);

    memory.set(entries, 0x50000_usize);
    memory.set(0x50000 + offsets::instance::name_container(), 0x100000_usize);
    let replaced = collect(&memory, true);

    assert!(replaced.1.is_ok());
    assert_eq!(replaced.0["Head"], 0x50000);
    assert!(!replaced.0.values().any(|address| *address == 0x40000));

}

#[test]
fn avatar_cache_reuses_discovery_and_refreshes_on_expiry_or_replacement() {

    let mut memory = Memory::fixture(&["Head", "HumanoidRootPart", "Accessory"]);
    let mut cache = AvatarCache::default();
    cache.set_scope(1, 2, 3);
    let now = std::time::Instant::now();
    let scan = |memory: &Memory, cache: &mut AvatarCache, now| {

        let character = Instance::new(memory, root);
        let children = character.children().unwrap();
        let mut names = vec![None; children.len()];
        let (mut parts, mut addresses, mut rotations, mut sizes) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        read_avatar_parts(
            memory,
            character,
            &children,
            &mut names,
            None,
            &mut parts,
            &mut addresses,
            &mut rotations,
            &mut sizes,
            cache,
            now,
        )
        .unwrap();
        addresses

    };

    let accessory = 0x42000;
    scan(&memory, &mut cache, now);
    assert_eq!(memory.count(accessory + offsets::instance::children_start()), 1);
    scan(&memory, &mut cache, now + std::time::Duration::from_millis(50));
    assert_eq!(memory.count(accessory + offsets::instance::children_start()), 1);
    scan(&memory, &mut cache, now + std::time::Duration::from_millis(500));
    assert_eq!(memory.count(accessory + offsets::instance::children_start()), 2);

    memory.set(entries + 2 * 0x10, 0x50000_usize);
    scan(&memory, &mut cache, now + std::time::Duration::from_millis(550));
    assert_eq!(memory.count(0x50000 + offsets::instance::children_start()), 1);

    cache.set_scope(4, 2, 3);
    scan(&memory, &mut cache, now + std::time::Duration::from_millis(600));
    assert_eq!(memory.count(0x50000 + offsets::instance::children_start()), 2);

}

#[test]
fn avatar_cache_drops_a_detached_mesh_before_rediscovery() {

    let mut memory = Memory::fixture(&["Head", "HumanoidRootPart", "Accessory"]);
    let accessory = 0x42000;
    let mesh = 0x60000;
    let child_list = 0x70000;
    let child_entries = 0x71000;
    memory.set(accessory + offsets::instance::children_start(), child_list);
    memory.set(child_list, child_entries);
    memory.set(child_list + offsets::instance::children_end(), child_entries + 0x10);
    memory.set(child_entries, mesh);
    memory.set(accessory + offsets::instance::parent(), root);
    memory.set(mesh + offsets::instance::parent(), accessory);

    for (address, class, descriptor, class_string) in
        [(accessory, "Accessory", 0x80000, 0x90000), (mesh, "MeshPart", 0x81000, 0x91000)]
    {

        memory.set(address + offsets::instance::class_descriptor(), descriptor);
        memory.set(descriptor + offsets::instance::class_name(), class_string);
        memory.set(class_string + offsets::misc::string_length(), class.len() as u64);
        memory.bytes.extend(class.bytes().enumerate().map(|(index, byte)| (class_string + index, byte)));

    }
    let name_container = 0xA0000;
    let name_string = name_container + offsets::instance::name();
    memory.set(mesh + offsets::instance::name_container(), name_container);
    memory.set(name_string + offsets::misc::string_length(), 4_u64);
    memory.bytes.extend("Mesh".bytes().enumerate().map(|(index, byte)| (name_string + index, byte)));

    let mut cache = AvatarCache::default();
    let now = std::time::Instant::now();
    let scan = |memory: &Memory, cache: &mut AvatarCache, now| {

        let character = Instance::new(memory, root);
        let children = character.children().unwrap();
        let mut names = vec![None; children.len()];
        let (mut parts, mut addresses, mut rotations, mut sizes) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        read_avatar_parts(
            memory,
            character,
            &children,
            &mut names,
            None,
            &mut parts,
            &mut addresses,
            &mut rotations,
            &mut sizes,
            cache,
            now,
        )
        .unwrap();
        addresses

    };

    assert_eq!(scan(&memory, &mut cache, now)["@mesh_60000_Mesh"], mesh);
    let reads = memory.count(accessory + offsets::instance::children_start());
    assert_eq!(scan(&memory, &mut cache, now + std::time::Duration::from_millis(50))["@mesh_60000_Mesh"], mesh);
    assert_eq!(memory.count(accessory + offsets::instance::children_start()), reads);

    memory.set(mesh + offsets::instance::parent(), 0_usize);
    let detached = scan(&memory, &mut cache, now + std::time::Duration::from_millis(100));
    assert!(!detached.contains_key("@mesh_60000_Mesh"));
    assert!(memory.count(accessory + offsets::instance::children_start()) > reads);

}

fn mesh_fixture(depth: usize) -> (Memory, Vec<usize>) {

    assert!(depth >= 2);
    let mut memory = Memory::fixture(&["Head", "HumanoidRootPart", "Accessory"]);
    let mut chain = vec![0x42000];
    chain.extend((1..depth).map(|index| 0x60000 + index * 0x1000));
    for (index, address) in chain.iter().copied().enumerate() {

        let parent = if index == 0 { root } else { chain[index - 1] };
        memory.set(address + offsets::instance::parent(), parent);
        let class = if index == 0 {
            "Accessory"
        } else if index + 1 == depth {
            "MeshPart"
        } else {
            "Folder"
        };
        memory.set_class(address, class);
        if let Some(child) = chain.get(index + 1) {

            let child_list = address + 0x300000;
            let child_entries = child_list + 0x800;
            memory.set(address + offsets::instance::children_start(), child_list);
            memory.set(child_list, child_entries);
            memory.set(child_list + offsets::instance::children_end(), child_entries + 0x10);
            memory.set(child_entries, *child);

        }

    }
    let mesh = *chain.last().unwrap();
    let container = mesh + 0x400000;
    let text = container + offsets::instance::name();
    memory.set(mesh + offsets::instance::name_container(), container);
    memory.set(text + offsets::misc::string_length(), 4_u64);
    memory.bytes.extend("Mesh".bytes().enumerate().map(|(index, byte)| (text + index, byte)));

    (memory, chain)

}

fn scan_avatar(memory: &Memory, cache: &mut AvatarCache, now: Instant) -> HashMap<String, usize> {

    let character = Instance::new(memory, root);
    let children = character.children().unwrap();
    let mut names = vec![None; children.len()];
    let (mut parts, mut addresses, mut rotations, mut sizes) =
        (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    read_avatar_parts(
        memory,
        character,
        &children,
        &mut names,
        None,
        &mut parts,
        &mut addresses,
        &mut rotations,
        &mut sizes,
        cache,
        now,
    )
    .unwrap();
    addresses

}

#[test]
fn mesh_at_discovery_depth_limit_remains_valid_and_cached() {

    let (memory, chain) = mesh_fixture(12);
    let mesh = *chain.last().unwrap();
    let name = format!("@mesh_{mesh:x}_Mesh");
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[&name], mesh);
    let child_reads = memory.count(chain[0] + offsets::instance::children_start());
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(50))[&name], mesh);
    assert_eq!(memory.count(chain[0] + offsets::instance::children_start()), child_reads);
    for address in chain {
        assert_eq!(memory.count(address + offsets::instance::parent()), 2);
    }
    assert_eq!(memory.count(root + offsets::instance::parent()), 0);

}

#[test]
fn cached_mesh_moved_past_depth_limit_is_rejected_with_bounded_parent_reads() {

    let (mut memory, chain) = mesh_fixture(2);
    let mesh = *chain.last().unwrap();
    let name = format!("@mesh_{mesh:x}_Mesh");
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[&name], mesh);

    let parents = (0..13).map(|index| 0x80000 + index * 0x1000).collect::<Vec<_>>();
    memory.set(mesh + offsets::instance::parent(), parents[0]);
    for (index, address) in parents.iter().copied().enumerate() {

        memory.set(address + offsets::instance::parent(), parents.get(index + 1).copied().unwrap_or(chain[0]));
        memory.set_class(address, "Folder");

    }
    memory.reads.lock().unwrap().clear();
    assert!(!scan_avatar(&memory, &mut cache, now + Duration::from_millis(50)).contains_key(&name));
    let parent_reads = std::iter::once(mesh)
        .chain(parents.iter().copied())
        .map(|address| memory.count(address + offsets::instance::parent()))
        .sum::<usize>();

    assert!(parent_reads <= 2 * 12);
    assert_eq!(memory.count(parents[11] + offsets::instance::parent()), 0);
    assert_eq!(memory.count(parents[0] + offsets::instance::children_start()), 0);

}

#[test]
fn avatar_parent_cycle_is_rejected_without_unbounded_reads() {

    let (mut memory, chain) = mesh_fixture(2);
    let mesh = *chain.last().unwrap();
    memory.set(chain[0] + offsets::instance::parent(), mesh);
    let mut cache = AvatarCache::default();
    let result = scan_avatar(&memory, &mut cache, Instant::now());

    assert!(!result.contains_key(&format!("@mesh_{mesh:x}_Mesh")));
    assert_eq!(memory.count(mesh + offsets::instance::parent()), 2);
    assert_eq!(memory.count(chain[0] + offsets::instance::parent()), 1);

}

#[path = "roster_special_mesh.rs"]
mod special_mesh;
