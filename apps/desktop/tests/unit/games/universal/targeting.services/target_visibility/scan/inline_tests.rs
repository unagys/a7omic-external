use super::*;
use crate::process::ProcessError;
use bytemuck::{Pod, bytes_of};
use std::sync::Mutex;

const __root: usize = 0x10000;
const __wall: usize = 0x20000;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    unreadable: Mutex<Option<usize>>,
    failures: Mutex<HashMap<usize, usize>>,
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
        self.set(address + offsets::instance::__children_start, header);
        self.set(header, entries);
        self.set(header + offsets::instance::__children_end, entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }

    }

    fn node(&self, address: usize, parent: usize, class: &str, children: &[usize]) {

        assert!(class.len() < 16);
        let descriptor = address + 0x1000;
        let name = address + 0x1100;
        self.set(address + offsets::instance::__parent, parent);
        self.set(address + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, name);
        self.set_bytes(name, class.as_bytes());
        self.set(name + offsets::misc::__string_length, class.len() as u64);
        self.children(address, children);

    }

    fn wall(&self, address: usize, parent: usize, x: f32) {

        self.node(address, parent, "Part", &[]);
        let primitive = address + 0x3000;
        self.set(address + offsets::base_part::__primitive, primitive);
        self.set(address + offsets::base_part::__transparency, 0.0_f32);
        self.set(address + offsets::base_part::__shape, 1_u8);
        self.set(primitive + offsets::primitive::__flags, 34_u32);
        self.set(primitive + offsets::primitive::__position, Vec3 { x, y: 0.0, z: 0.0 });
        self.set(
            primitive + offsets::primitive::__rotation,
            Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        );
        self.set(primitive + offsets::primitive::__size, Vec3 { x: 8.0, y: 6.0, z: 1.0 });

    }

    fn fail_once(&self, address: usize) {

        self.failures.lock().unwrap().insert(address, 1);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if let Some(remaining) = self.failures.lock().unwrap().get_mut(&address)
            && *remaining > 0
        {

            *remaining -= 1;
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });

        }
        if self
            .unreadable
            .lock()
            .unwrap()
            .is_some_and(|blocked| {
                (address..address.saturating_add(buffer.len())).contains(&blocked)
            })
        {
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
    memory.node(__root, 0, "Workspace", &[__wall]);
    memory.wall(__wall, __root, 0.0);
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

        memory.node(__wall, __root, class, &[]);
        memory.set(__wall + offsets::base_part::__shape, shape as u8);
        let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
        assert_eq!(part.native_shape(), Some(expected), "{class} shape {shape}");
        assert_eq!(part.box_depth_proxy(), expected == NativeShape::Block);

    }

}

#[test]
fn unsupported_shapes_and_mesh_modifiers_never_become_solid_blocks() {

    let memory = memory();
    for class in ["UnionOperation", "TrussPart", "MeshPart"] {

        memory.node(__wall, __root, class, &[]);
        let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
        assert!(!part.box_depth_proxy(), "{class}");
        assert!(part.native_shape().is_none(), "{class}");

    }
    memory.node(__wall, __root, "Part", &[]);
    memory.set(__wall + offsets::base_part::__shape, 7_u8);
    assert!(
        !read_obb(&memory, __wall, __wall + 0x3000)
            .unwrap()
            .box_depth_proxy()
    );
    memory.set(__wall + offsets::base_part::__shape, 1_u8);
    let modifier = 0x50000;
    for class in ["SpecialMesh", "BlockMesh", "CylinderMesh"] {

        memory.node(modifier, __wall, class, &[]);
        memory.children(__wall, &[modifier]);
        let part = read_obb(&memory, __wall, __wall + 0x3000).unwrap();
        assert!(!part.box_depth_proxy(), "{class}");
        assert!(part.native_shape().is_none(), "{class}");

    }

}

fn scan(cache: &mut VisibilityCache, memory: &Memory, local_root: usize, players: &[PlayerData]) {

    let now = Instant::now();
    cache.next_update_at = Some(now);
    cache.next_full_scan_at = Some(now);
    for _ in 0..2000 {

        let status = cache.update_world_geometry(memory, __root, local_root, players, Instant::now());
        if cache.scan.is_none() && status.capability == VisibilityCapability::Ready {
            return;
        }

    }
    panic!("the bounded fixture scan did not finish");

}

#[test]
fn fresh_player_rays_do_not_expire_with_the_world_geometry() {

    let memory = memory();
    let now = Instant::now();
    let mut cache = VisibilityCache::default();
    let player = PlayerData {
        key: PlayerKey { player_address: 0x50000, generation: 1 },
        parts: HashMap::from([("Head".into(), Vec3 { x: 10.0, y: 2.0, z: -10.0 })]),
        ..Default::default()
    };
    cache.published_at = Some(now - Duration::from_millis(80));
    cache.next_update_at = Some(now + Duration::from_millis(100));
    cache.generation = 7;
    cache.capability = VisibilityCapability::Ready;
    let (players, status) = cache.update(
        &memory,
        __root,
        0,
        std::slice::from_ref(&player),
        Some(Vec3::default()),
        Some(player.key),
        Duration::from_millis(8),
        now,
    );
    assert_eq!(players[0].part_visibility.get("Head"), Some(&true));
    assert_eq!(status.age_ms, Some(80));
    assert_eq!(status.sampled_at, Some(now));
    assert_ne!(status.sample_generation, 0);
    let (stale, stale_status) = cache.update(
        &memory,
        __root,
        0,
        std::slice::from_ref(&player),
        Some(Vec3::default()),
        None,
        Duration::from_secs(1),
        now + Duration::from_millis(60),
    );
    assert_eq!(stale[0].visible, None);
    assert!(stale[0].part_visibility.is_empty());
    assert_eq!(stale_status.sampled_at, Some(now));
    assert_eq!(stale_status.sample_generation, status.sample_generation);
    let (_, refreshed) = cache.update(
        &memory,
        __root,
        0,
        std::slice::from_ref(&player),
        Some(Vec3::default()),
        Some(player.key),
        Duration::from_secs(1),
        now + Duration::from_millis(61),
    );
    assert_eq!(refreshed.sampled_at, Some(now + Duration::from_millis(61)));
    assert!(refreshed.sample_generation > status.sample_generation);
    assert_eq!(refreshed.generation, status.generation);

}

#[test]
fn full_visibility_scan_discovers_moved_and_replaced_walls() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    let sample = |cache: &mut VisibilityCache| {
        scan(cache, &memory, 0, &[]);
    };
    sample(&mut cache);
    memory.set(__wall + 0x3000 + offsets::primitive::__position, Vec3 { x: 15.0, y: 0.0, z: 0.0 });
    sample(&mut cache);
    assert_eq!(cache.snapshot[0].position.x, 15.0);
    let replacement = 0x70000;
    memory.wall(replacement, __root, -3.0);
    memory.children(__root, &[replacement]);
    memory.set(__wall + offsets::instance::__parent, 0_usize);
    sample(&mut cache);
    assert_eq!(cache.snapshot.len(), 1);
    assert_eq!(cache.snapshot[0].address(), replacement);
    assert_eq!(cache.snapshot[0].position.x, -3.0);

}

#[test]
fn anchored_world_parts_are_reread_after_the_first_scan() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let generation = cache.generation;
    assert!(cache.snapshot[0].anchored());
    memory.set(__wall + 0x3000 + offsets::primitive::__position, Vec3 { x: 15.0, y: 0.0, z: 0.0 });
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot[0].position.x, 15.0);
    assert_eq!(cache.generation, generation + 1);

}

#[test]
fn camera_viewmodel_parts_never_become_world_occluders() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    for camera in [0x50000, 0x90000] {

        let model = camera + 0x10000;
        let helper = camera + 0x20000;
        memory.children(__root, &[__wall, camera]);
        memory.set(__root + offsets::workspace::__current_camera, camera);
        memory.node(camera, __root, "Camera", &[model]);
        memory.node(model, camera, "Model", &[helper]);
        memory.wall(helper, model, 0.0);
        memory.set(helper + offsets::base_part::__transparency, 0.55_f32);
        memory.set(helper + 0x3000 + offsets::primitive::__flags, 0_u32);
        for x in [0.0, 0.0, 3.0, 3.0] {

            memory.set(helper + 0x3000 + offsets::primitive::__position, Vec3 { x, y: 0.0, z: 0.0 });
            scan(&mut cache, &memory, 0, &[]);
            let addresses = cache.snapshot.iter().map(|part| part.address()).collect::<Vec<_>>();
            assert_eq!(
                addresses,
                [__wall],
                "camera descendants must not hide outlines while the camera is still or moving"
            );

        }

    }

}

#[test]
fn a_new_pass_discovers_new_walls_and_retires_removed_ones() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let replacement = 0x30000;
    memory.wall(replacement, __root, 5.0);
    memory.children(__root, &[replacement]);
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
    memory.set(__wall + offsets::instance::__parent, 0_usize);
    scan(&mut cache, &memory, 0, &[]);
    assert!(cache.snapshot.is_empty());

}

#[test]
fn changed_primitive_identity_is_not_read_from_the_old_pointer() {

    let memory = memory();
    let old_primitive = __wall + 0x3000;
    memory.set(__wall + offsets::base_part::__primitive, old_primitive + 0x1000);
    assert!(read_obb(&memory, __wall, old_primitive).is_none());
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

            0 => memory.set(__wall + offsets::base_part::__transparency, 1.0_f32),
            _ => memory.set(__wall + offsets::base_part::__primitive, 0_usize),

        }
        scan(&mut cache, &memory, 0, &[]);
        assert!(cache.snapshot.is_empty());

    }

}

#[test]
fn visible_non_query_parts_occlude_without_changing_targeting_query_policy() {

    let memory = memory();
    memory.set(__wall + 0x3000 + offsets::primitive::__flags, 0_u32);
    assert!(read_obb(&memory, __wall, __wall + 0x3000).is_none());
    assert!(read_depth_part(&memory, __wall).unwrap().is_some());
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
    *memory.unreadable.lock().unwrap() = Some(__root + offsets::instance::__children_start);
    cache.update_world_geometry(&memory, __root, 0, &[], Instant::now());
    assert!(!cache.scan_pending());
    assert_eq!(cache.generation, generation);
    assert_eq!(cache.geometry_published_at(), published_at);
    assert_eq!(cache.snapshot.len(), 1);
    *memory.unreadable.lock().unwrap() = None;
    scan(&mut cache, &memory, 0, &[]);
    assert_eq!(cache.snapshot.len(), 1);

}

#[test]
fn transient_node_reads_do_not_restart_the_entire_pass() {

    for address in [
        __root + offsets::instance::__children_start,
        __wall + offsets::base_part::__transparency,
    ] {

        let memory = memory();
        memory.fail_once(address);
        let mut cache = VisibilityCache::default();
        attempt(&mut cache, &memory);
        assert_eq!(cache.capability, VisibilityCapability::Ready);
        assert_eq!(cache.snapshot.len(), 1);

    }

}

#[test]
fn unreadable_native_shape_does_not_invent_block_geometry() {

    let memory = memory();
    *memory.unreadable.lock().unwrap() = Some(__wall + offsets::base_part::__shape);
    assert!(read_depth_part(&memory, __wall).is_err());

}

fn attempt(cache: &mut VisibilityCache, memory: &Memory) {

    cache.start_scan(memory, __root, 0, &[], Instant::now(), false);
    for _ in 0..2000 {

        cache.scan_step(memory, Instant::now());
        if !cache.scan_pending() {
            return;
        }

    }
    panic!("the bounded fixture scan did not finish");

}

#[test]
fn unreadable_part_fields_do_not_replace_the_last_complete_depth_snapshot() {

    for address in [
        __wall + offsets::instance::__parent,
        __wall + offsets::instance::__class_descriptor,
        __wall + offsets::base_part::__primitive,
        __wall + offsets::base_part::__transparency,
        __wall + offsets::base_part::__shape,
        __wall + 0x3000 + offsets::primitive::__flags,
        __wall + 0x3000 + offsets::primitive::__position,
        __wall + 0x3000 + offsets::primitive::__rotation,
        __wall + 0x3000 + offsets::primitive::__size,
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
        assert_eq!(
            cache.geometry_published_at(),
            published_at,
            "failed read at {address:x}"
        );

    }

}

#[test]
fn invalid_part_values_do_not_publish_a_fresh_partial_world() {

    for (address, value) in [
        (__wall + offsets::base_part::__transparency, f32::NAN),
        (__wall + offsets::base_part::__transparency, -1.0),
        (__wall + 0x3000 + offsets::primitive::__size, 0.0),
        (__wall + 0x3000 + offsets::primitive::__rotation, f32::NAN),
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
    *memory.unreadable.lock().unwrap() = Some(__root + offsets::base_part::__primitive);
    assert!(read_depth_part(&memory, __root).unwrap().is_none());

}

#[test]
fn repeated_due_scans_keep_the_generation_for_unchanged_geometry() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let generation = cache.generation;
    for _ in 0..4 {

        scan(&mut cache, &memory, 0, &[]);
        assert_eq!(cache.generation, generation);

    }

}

#[test]
fn world_geometry_waits_for_its_refresh_deadline() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let published_at = cache.geometry_published_at().unwrap();
    let generation = cache.generation;
    let due = published_at + Duration::from_secs(1);
    cache.next_update_at = Some(due);
    cache.next_full_scan_at = Some(due + Duration::from_secs(1));

    cache.update_world_geometry(&memory, __root, 0, &[], due - Duration::from_millis(1));

    assert!(!cache.scan_pending());
    assert_eq!(cache.geometry_published_at(), Some(published_at));
    assert_eq!(cache.generation, generation);

    cache.update_world_geometry(&memory, __root, 0, &[], due);

    assert_eq!(cache.geometry_published_at(), Some(due));
    assert_eq!(cache.generation, generation);

}

#[test]
fn moving_parts_refresh_between_full_topology_scans() {

    let memory = memory();
    memory.set(__wall + 0x3000 + offsets::primitive::__flags, 32_u32);
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let due = Instant::now();
    cache.next_update_at = Some(due);
    cache.next_full_scan_at = Some(due + Duration::from_secs(1));
    memory.set(__wall + 0x3000 + offsets::primitive::__position, Vec3 { x: 12.0, y: 0.0, z: 0.0 });

    cache.update_world_geometry(&memory, __root, 0, &[], due);

    assert_eq!(cache.snapshot[0].position.x, 12.0);
    assert_eq!(cache.geometry_published_at(), Some(due));
    assert_eq!(cache.generation, 2);

}

#[test]
fn transient_moving_part_reads_keep_the_last_complete_geometry() {

    let memory = memory();
    memory.set(__wall + 0x3000 + offsets::primitive::__flags, 32_u32);
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let due = Instant::now();
    cache.next_update_at = Some(due);
    cache.next_full_scan_at = Some(due + Duration::from_secs(1));
    *memory.unreadable.lock().unwrap() = Some(__wall + 0x3000 + offsets::primitive::__position);

    cache.update_world_geometry(&memory, __root, 0, &[], due);

    assert_eq!(cache.snapshot.len(), 1);
    assert_eq!(cache.snapshot[0].position.x, 0.0);
    assert_eq!(cache.geometry_published_at(), Some(due));
    assert_eq!(cache.generation, 1);

}

#[test]
fn new_parts_wait_for_the_full_topology_deadline() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let refresh_due = Instant::now();
    let topology_due = refresh_due + Duration::from_secs(1);
    cache.next_update_at = Some(refresh_due);
    cache.next_full_scan_at = Some(topology_due);
    let replacement = 0x50000;
    memory.wall(replacement, __root, 10.0);
    memory.children(__root, &[__wall, replacement]);

    cache.update_world_geometry(&memory, __root, 0, &[], refresh_due);

    assert_eq!(cache.snapshot.len(), 1);

    cache.update_world_geometry(&memory, __root, 0, &[], topology_due);

    assert_eq!(cache.snapshot.len(), 2);
    assert_eq!(cache.geometry_published_at(), Some(topology_due));

}

#[test]
fn repeated_scans_ignore_remote_and_local_character_subtrees() {

    let memory = memory();
    let remote_character = 0x30000;
    let remote_part = 0x40000;
    let local_character = 0x50000;
    let local_part = 0x60000;
    memory.node(remote_character, __root, "Model", &[remote_part]);
    memory.wall(remote_part, remote_character, 0.0);
    memory.node(local_character, __root, "Model", &[local_part]);
    memory.wall(local_part, local_character, 0.0);
    memory.children(__root, &[__wall, remote_character, local_character]);
    let mut player = PlayerData::default();
    player.character_address = remote_character;
    let mut cache = VisibilityCache::default();
    for _ in 0..3 {

        scan(&mut cache, &memory, local_part, std::slice::from_ref(&player));
        assert_eq!(cache.snapshot.len(), 1);
        assert_eq!(cache.snapshot[0].address(), __wall);

    }

}

#[test]
fn starting_a_pass_keeps_the_last_completed_geometry_and_its_timestamp() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    scan(&mut cache, &memory, 0, &[]);
    let published_at = cache.geometry_published_at();
    let generation = cache.generation;
    cache.start_scan(&memory, __root, 0, &[], Instant::now(), false);
    assert!(cache.scan_pending());
    assert_eq!(cache.snapshot[0].address(), __wall);
    assert_eq!(cache.geometry_published_at(), published_at);
    assert_eq!(cache.generation, generation);

}

#[test]
fn a_completed_pass_keeps_the_start_of_its_read_span() {

    let memory = memory();
    let mut cache = VisibilityCache::default();
    let began_at = Instant::now() - Duration::from_millis(20);
    cache.start_scan(&memory, __root, 0, &[], began_at, false);
    for _ in 0..2000 {

        cache.scan_step(&memory, Instant::now());
        if !cache.scan_pending() {
            break;
        }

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
