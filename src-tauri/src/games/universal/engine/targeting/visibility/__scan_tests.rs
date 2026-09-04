use super::*;
use bytemuck::{Pod, bytes_of};
use std::sync::Mutex;
use crate::process::ProcessError;

const __ROOT: usize = 0x10000;
const __WALL: usize = 0x20000;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    unreadable: Mutex<Option<usize>>,
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {

        self.set_bytes(address, bytes_of(&value));

    }

    fn set_bytes(&self, address: usize, value: &[u8]) {

        let mut memory = self.bytes.lock().unwrap();
        memory.extend(value.iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn children(&self, address: usize, children: &[usize]) {

        let header = address + 0x2000;
        let entries = address + 0x2100;
        self.set(address + offsets::instance::CHILDREN_START, header);
        self.set(header, entries);
        self.set(header + offsets::instance::CHILDREN_END, entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }

    }

    fn node(&self, address: usize, parent: usize, class: &str, children: &[usize]) {

        assert!(class.len() < 16);
        let descriptor = address + 0x1000;
        let name = address + 0x1100;
        self.set(address + offsets::instance::PARENT, parent);
        self.set(address + offsets::instance::CLASS_DESCRIPTOR, descriptor);
        self.set(descriptor + offsets::instance::CLASS_NAME, name);
        self.set_bytes(name, class.as_bytes());
        self.set(name + offsets::misc::STRING_LENGTH, class.len() as u64);
        self.children(address, children);

    }

    fn wall(&self, address: usize, parent: usize, x: f32) {

        self.node(address, parent, "Part", &[]);
        let primitive = address + 0x3000;
        self.set(address + offsets::base_part::PRIMITIVE, primitive);
        self.set(address + offsets::base_part::TRANSPARENCY, 0.0_f32);
        self.set(address + offsets::base_part::SHAPE, 1_u8);
        self.set(primitive + offsets::primitive::FLAGS, 34_u32);
        self.set(primitive + offsets::primitive::POSITION, Vec3 { x, y: 0.0, z: 0.0 });
        self.set(primitive + offsets::primitive::ROTATION,
            Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] });
        self.set(primitive + offsets::primitive::SIZE, Vec3 { x: 8.0, y: 6.0, z: 1.0 });

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if self.unreadable.lock().unwrap().is_some_and(|blocked| (address..address.saturating_add(buffer.len())).contains(&blocked)) {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        }
        let memory = self.bytes.lock().unwrap();
        for (offset, byte) in buffer.iter_mut().enumerate() {
            *byte = memory.get(&(address + offset)).copied().unwrap_or(0);
        }
        Ok(())

    }
}

fn memory() -> Memory {

    let memory = Memory::default();
    memory.node(__ROOT, 0, "Workspace", &[__WALL]);
    memory.wall(__WALL, __ROOT, 0.0);
    memory

}

#[test]
fn world_parts_keep_native_shapes_instead_of_box_proxies() {

    use crate::games::universal::engine::scene::assets::NativeShape;
    let memory = memory();
    for (class, shape, expected) in [
        ("Part", 0, NativeShape::Ball),
        ("Part", 1, NativeShape::Block),
        ("Part", 2, NativeShape::Cylinder),
        ("Part", 3, NativeShape::Wedge),
        ("Part", 4, NativeShape::CornerWedge),
        ("WedgePart", 1, NativeShape::Wedge),
        ("CornerWedgePart", 1, NativeShape::CornerWedge),
    ] {
        memory.node(__WALL, __ROOT, class, &[]);
        memory.set(__WALL + offsets::base_part::SHAPE, shape as u8);
        let part = read_obb(&memory, __WALL, __WALL + 0x3000).unwrap();
        assert_eq!(part.native_shape(), Some(expected), "{class} shape {shape}");
        assert_eq!(part.box_depth_proxy(), expected == NativeShape::Block);
    }

}

#[test]
fn unsupported_shapes_and_mesh_modifiers_never_become_solid_blocks() {

    let memory = memory();
    for class in ["UnionOperation", "TrussPart", "MeshPart"] {
        memory.node(__WALL, __ROOT, class, &[]);
        let part = read_obb(&memory, __WALL, __WALL + 0x3000).unwrap();
        assert!(!part.box_depth_proxy(), "{class}");
        assert!(part.native_shape().is_none(), "{class}");
    }
    memory.node(__WALL, __ROOT, "Part", &[]);
    memory.set(__WALL + offsets::base_part::SHAPE, 7_u8);
    assert!(!read_obb(&memory, __WALL, __WALL + 0x3000).unwrap().box_depth_proxy());
    memory.set(__WALL + offsets::base_part::SHAPE, 1_u8);
    let modifier = 0x50000;
    for class in ["SpecialMesh", "BlockMesh", "CylinderMesh"] {
        memory.node(modifier, __WALL, class, &[]);
        memory.children(__WALL, &[modifier]);
        let part = read_obb(&memory, __WALL, __WALL + 0x3000).unwrap();
        assert!(!part.box_depth_proxy(), "{class}");
        assert!(part.native_shape().is_none(), "{class}");
    }

}

fn scan(cache: &mut VisibilityCache, memory: &Memory, local_root: usize, players: &[PlayerData]) {

    for _ in 0..2000 {
        let status = cache.update_world_geometry(memory, __ROOT, local_root, players, Instant::now());
        if cache.scan.is_none() && status.capability == VisibilityCapability::Ready {
            return;
        }
    }
    panic!("the bounded fixture scan did not finish");

}

#[test]
fn anchored_world_parts_are_reread_after_the_first_scan() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let generation = cache.generation;
    assert!(cache.snapshot[0].anchored());
    memory.set(__WALL + 0x3000 + offsets::primitive::POSITION,
        Vec3 { x: 15.0, y: 0.0, z: 0.0 });
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot[0].position.x, 15.0);
    assert_eq!(cache.generation, generation + 1);

}

#[test]
fn a_new_pass_discovers_new_walls_and_retires_removed_ones() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let replacement = 0x30000;
    memory.wall(replacement, __ROOT, 5.0);
    memory.children(__ROOT, &[replacement]);
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot.len(), 1);
    assert_eq!(cache.snapshot[0].address(), replacement);
    assert_eq!(cache.snapshot[0].position.x, 5.0);

}

#[test]
fn retained_child_entries_do_not_keep_detached_walls() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    memory.set(__WALL + offsets::instance::PARENT, 0_usize);
    scan(&mut cache, &memory, 0, &[]);
    assert!(cache.snapshot.is_empty());

}

#[test]
fn changed_primitive_identity_is_not_read_from_the_old_pointer() {

    let memory = memory();
    let old_primitive = __WALL + 0x3000;
    memory.set(__WALL + offsets::base_part::PRIMITIVE, old_primitive + 0x1000);
    assert!(read_obb(&memory, __WALL, old_primitive).is_none());
    let mut cache = VisibilityCache::default();
    attempt(&mut cache, &memory);
    assert!(cache.snapshot.is_empty());
    assert!(cache.geometry_published_at().is_none());

}

#[test]
fn changed_transparency_and_missing_primitives_retire_cached_walls() {

    for change in 0..2 {
        let memory = memory();
        let mut cache = VisibilityCache::default();
        scan(&mut cache, &memory, 0, &[]);
        match change {
            0 => memory.set(__WALL + offsets::base_part::TRANSPARENCY, 1.0_f32),
            _ => memory.set(__WALL + offsets::base_part::PRIMITIVE, 0_usize),
        }
        scan(&mut cache, &memory, 0, &[]);
        assert!(cache.snapshot.is_empty());
    }

}

#[test]
fn visible_non_query_parts_occlude_without_changing_targeting_query_policy() {

    let memory = memory();
    memory.set(__WALL + 0x3000 + offsets::primitive::FLAGS, 0_u32);
    assert!(read_obb(&memory, __WALL, __WALL + 0x3000).is_none());
    assert!(read_depth_part(&memory, __WALL).unwrap().is_some());
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot.len(), 1);
    assert!(!cache.snapshot[0].anchored());

}

#[test]
fn unreadable_hierarchy_does_not_publish_a_fresh_partial_world() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let generation = cache.generation;
    let published_at = cache.geometry_published_at();
    *memory.unreadable.lock().unwrap() = Some(__ROOT + offsets::instance::CHILDREN_START);
    cache.update_world_geometry(&memory, __ROOT, 0, &[], Instant::now());
    assert!(!cache.scan_pending());
    assert_eq!(cache.generation, generation);
    assert_eq!(cache.geometry_published_at(), published_at);
    assert_eq!(cache.snapshot.len(), 1);
    *memory.unreadable.lock().unwrap() = None;
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot.len(), 1);

}

#[test]
fn unreadable_native_shape_does_not_invent_block_geometry() {

    let memory = memory();
    *memory.unreadable.lock().unwrap() = Some(__WALL + offsets::base_part::SHAPE);
    assert!(read_depth_part(&memory, __WALL).is_err());

}

fn attempt(cache: &mut VisibilityCache, memory: &Memory) {

    cache.start_scan(memory, __ROOT, 0, &[], Instant::now(), false);
    for _ in 0..2000 {
        cache.scan_step(memory, Instant::now());
        if !cache.scan_pending() { return; }
    }
    panic!("the bounded fixture scan did not finish");

}

#[test]
fn unreadable_part_fields_do_not_replace_the_last_complete_depth_snapshot() {

    for address in [
        __WALL + offsets::instance::PARENT,
        __WALL + offsets::instance::CLASS_DESCRIPTOR,
        __WALL + offsets::base_part::PRIMITIVE,
        __WALL + offsets::base_part::TRANSPARENCY,
        __WALL + offsets::base_part::SHAPE,
        __WALL + 0x3000 + offsets::primitive::FLAGS,
        __WALL + 0x3000 + offsets::primitive::POSITION,
        __WALL + 0x3000 + offsets::primitive::ROTATION,
        __WALL + 0x3000 + offsets::primitive::SIZE,
    ] {
        let memory = memory();
        let mut cache = VisibilityCache::default();
        scan(&mut cache, &memory, 0, &[]);
        let snapshot = cache.snapshot.clone();
        let generation = cache.generation;
        let published_at = cache.geometry_published_at();
        *memory.unreadable.lock().unwrap() = Some(address);
        attempt(&mut cache, &memory);
        assert_eq!(cache.snapshot, snapshot, "failed read at {address:x}");
        assert_eq!(cache.generation, generation, "failed read at {address:x}");
        assert_eq!(cache.geometry_published_at(), published_at, "failed read at {address:x}");
    }

}

#[test]
fn invalid_part_values_do_not_publish_a_fresh_partial_world() {

    for (address, value) in [
        (__WALL + offsets::base_part::TRANSPARENCY, f32::NAN),
        (__WALL + offsets::base_part::TRANSPARENCY, -1.0),
        (__WALL + 0x3000 + offsets::primitive::SIZE, 0.0),
        (__WALL + 0x3000 + offsets::primitive::ROTATION, f32::NAN),
    ] {
        let memory = memory();
        let mut cache = VisibilityCache::default();
        scan(&mut cache, &memory, 0, &[]);
        let published_at = cache.geometry_published_at();
        memory.set(address, value);
        attempt(&mut cache, &memory);
        assert_eq!(cache.snapshot.len(), 1);
        assert_eq!(cache.geometry_published_at(), published_at);
    }

}

#[test]
fn non_parts_are_not_read_as_primitive_geometry() {

    let memory = memory();
    *memory.unreadable.lock().unwrap() = Some(__ROOT + offsets::base_part::PRIMITIVE);
    assert!(read_depth_part(&memory, __ROOT).unwrap().is_none());

}

#[test]
fn unchanged_geometry_keeps_its_generation_without_waiting_for_a_refresh_timer() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let generation = cache.generation;
    cache.next_update_at = Some(Instant::now() + Duration::from_secs(3600));
    for _ in 0..4 {
        scan(&mut cache, &memory, 0, &[]);
        assert_eq!(cache.generation, generation);
    }

}

#[test]
fn repeated_scans_ignore_remote_and_local_character_subtrees() {

    let memory = memory();
    let remote_character = 0x30000;
    let remote_part = 0x40000;
    let local_character = 0x50000;
    let local_part = 0x60000;
    memory.node(remote_character, __ROOT, "Model", &[remote_part]);
    memory.wall(remote_part, remote_character, 0.0);
    memory.node(local_character, __ROOT, "Model", &[local_part]);
    memory.wall(local_part, local_character, 0.0);
    memory.children(__ROOT, &[__WALL, remote_character, local_character]);
    let mut player = PlayerData::default();
    player.character_address = remote_character;
    let mut cache = VisibilityCache::default();
    for _ in 0..3 {
        scan(&mut cache, &memory, local_part, std::slice::from_ref(&player));
        assert_eq!(cache.snapshot.len(), 1);
        assert_eq!(cache.snapshot[0].address(), __WALL);
    }

}

#[test]
fn starting_a_pass_keeps_the_last_completed_geometry_and_its_timestamp() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let published_at = cache.geometry_published_at();
    let generation = cache.generation;
    cache.start_scan(&memory, __ROOT, 0, &[], Instant::now(), false);
    assert!(cache.scan_pending());
    assert_eq!(cache.snapshot[0].address(), __WALL);
    assert_eq!(cache.geometry_published_at(), published_at);
    assert_eq!(cache.generation, generation);

}

#[test]
fn a_completed_pass_keeps_the_start_of_its_read_span() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    let began_at = Instant::now() - Duration::from_millis(20);
    cache.start_scan(&memory, __ROOT, 0, &[], began_at, false);
    for _ in 0..2000 {
        cache.scan_step(&memory, Instant::now());
        if !cache.scan_pending() { break; }
    }
    assert!(!cache.scan_pending());
    assert_eq!(cache.geometry_published_at(), Some(began_at));

}

#[test]
fn a_missing_workspace_clears_the_previous_depth_snapshot() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let status = cache.update_world_geometry(&memory, 0, 0, &[], Instant::now());
    assert_eq!(status.capability, VisibilityCapability::Unsupported);
    assert!(cache.snapshot.is_empty());
    assert!(cache.geometry_published_at().is_none());

}
