use super::*;

use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

const __workspace: usize = 0x10000;
const __wall: usize = 0x20000;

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

        self.bytes
            .lock()
            .unwrap()
            .extend(value.iter().enumerate().map(|(index, byte)| (address + index, *byte)));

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

    fn part(
        &self,
        address: usize,
        parent: usize,
        flags: u32,
        transparency: f32,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
    ) {

        self.node(address, parent, "Part", &[]);
        let primitive = address + 0x3000;
        self.set(address + offsets::base_part::__primitive, primitive);
        self.set(address + offsets::base_part::__transparency, transparency);
        self.set(primitive + offsets::primitive::__flags, flags);
        self.set(primitive + offsets::primitive::__position, position);
        self.set(primitive + offsets::primitive::__rotation, rotation);
        self.set(primitive + offsets::primitive::__size, size);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        if self
            .unreadable
            .lock()
            .unwrap()
            .is_some_and(|blocked| {
                address <= blocked && blocked < address.saturating_add(buffer.len())
            })
        {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        }
        let bytes = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = bytes.get(&(address + index)).copied().unwrap_or(0);
        }
        Ok(())

    }
}

fn identity() -> Mat3 {

    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }

}

fn memory() -> Memory {

    let memory = Memory::default();
    memory.node(__workspace, 0, "Workspace", &[__wall]);
    memory.part(
        __wall,
        __workspace,
        __can_query | offsets::primitive_flags::__can_collide as u32,
        0.0,
        Vec3 { x: 5.0, y: 0.0, z: 0.0 },
        identity(),
        Vec3 { x: 1.0, y: 4.0, z: 4.0 },
    );
    memory

}

fn complete(world: &mut World, memory: &Memory, ignored: &[usize], now: Instant) {

    for _ in 0..2_000 {
        if world.update(memory, __workspace, ignored, now).unwrap() {
            return;
        }
    }
    panic!("bounded aim path scan did not finish");

}

#[test]
fn projectile_arc_hits_an_elevated_obstacle_while_the_chord_is_clear() {

    let memory = Memory::default();
    let obstacle = __wall;
    memory.node(__workspace, 0, "Workspace", &[obstacle]);
    memory.part(
        obstacle,
        __workspace,
        __can_query | offsets::primitive_flags::__can_collide as u32,
        0.0,
        Vec3 { x: 10.0, y: 1.25, z: 0.0 },
        identity(),
        Vec3 { x: 0.75, y: 0.75, z: 0.75 },
    );
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[], now);
    let origin = Vec3::default();
    let end = Vec3 { x: 20.0, y: 0.0, z: 0.0 };

    assert_eq!(world.line(origin, end, now), Ok(true));
    assert_eq!(
        world.clear(
            origin,
            Vec3 {
                x: 0.970_142_5,
                y: 0.242_535_6,
                z: 0.0,
            },
            20.615_528,
            10.0,
            1.0,
            now,
        ),
        Ok(false),
    );

}

#[test]
fn transparent_queryable_parts_block_but_nonqueryable_parts_do_not() {

    let memory = memory();
    memory.set(__wall + offsets::base_part::__transparency, 1.0_f32);
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[], now);
    let end = Vec3 { x: 10.0, y: 0.0, z: 0.0 };

    assert_eq!(world.line(Vec3::default(), end, now), Ok(false));
    memory.set(__wall + 0x3000 + offsets::primitive::__flags, offsets::primitive_flags::__can_collide as u32);
    let refreshed = now + __refresh_interval;
    complete(&mut world, &memory, &[], refreshed);
    assert_eq!(world.line(Vec3::default(), end, refreshed), Ok(true));
    memory.set(__wall + 0x3000 + offsets::primitive::__flags, __can_query);
    let refreshed = refreshed + __refresh_interval;
    complete(&mut world, &memory, &[], refreshed);
    assert_eq!(world.line(Vec3::default(), end, refreshed), Ok(true));

}

#[test]
fn rotated_box_grazing_is_inclusive_without_expanding_the_box() {

    let part = Part {
        address: 1,
        position: Vec3::default(),
        rotation: Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] },
        size: Vec3 { x: 4.0, y: 2.0, z: 2.0 },
    };
    let segment = |y| (Vec3 { x: -4.0, y, z: 0.0 }, Vec3 { x: 4.0, y, z: 0.0 });
    let (start, end) = segment(2.0);
    assert!(segment_intersects(start, end, part));
    let (start, end) = segment(2.001);
    assert!(!segment_intersects(start, end, part));

}

#[test]
fn changed_geometry_replaces_the_complete_snapshot_and_old_snapshots_expire() {

    let memory = memory();
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[], now);
    let parts = world.parts.clone();
    let end = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    assert_eq!(world.line(Vec3::default(), end, now), Ok(false));
    memory.set(__wall + 0x3000 + offsets::primitive::__position, Vec3 { x: 50.0, y: 0.0, z: 0.0 });
    let refreshed = now + __refresh_interval;
    complete(&mut world, &memory, &[], refreshed);
    assert_ne!(world.parts, parts);
    assert_eq!(world.line(Vec3::default(), end, refreshed), Ok(true));
    assert_eq!(
        world.line(
            Vec3::default(),
            end,
            refreshed + Duration::from_secs(2) + Duration::from_nanos(1)
        ),
        Err("VD aim path scene is stale"),
    );

}

#[test]
fn scan_is_bounded_and_resumes_on_the_next_worker_job() {

    let memory = Memory::default();
    let children = (0..300).map(|index| 0x20000 + index * 0x10000).collect::<Vec<_>>();
    memory.node(__workspace, 0, "Workspace", &children);
    for child in &children {
        memory.node(*child, __workspace, "Folder", &[]);
    }
    let now = Instant::now();
    let mut world = World::default();

    assert_eq!(world.update(&memory, __workspace, &[], now), Ok(false));
    assert!(world.scan.is_some());
    complete(&mut world, &memory, &[], now);
    assert!(world.published_at.is_some());

}

#[test]
fn failed_refresh_keeps_the_last_complete_snapshot_until_it_becomes_stale() {

    let memory = memory();
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[], now);
    let parts = world.parts.clone();
    let broken = 0x30000;
    memory.node(broken, __workspace, "Folder", &[]);
    memory.children(__workspace, &[__wall, broken]);
    *memory.unreadable.lock().unwrap() = Some(broken + offsets::instance::__children_start);
    let refreshed = now + __refresh_interval;
    let error = (0..20).find_map(|_| world.update(&memory, __workspace, &[], refreshed).err());

    assert!(error.is_some());
    assert_eq!(world.parts, parts);
    assert_eq!(
        world.line(
            Vec3::default(),
            Vec3 {
                x: 10.0,
                y: 0.0,
                z: 0.0,
            },
            refreshed,
        ),
        Ok(false),
    );

}

#[test]
fn verified_roots_and_camera_subtrees_are_excluded() {

    let memory = Memory::default();
    let character = 0x30000;
    let character_part = 0x40000;
    let camera = 0x50000;
    let view_part = 0x60000;
    memory.node(__workspace, 0, "Workspace", &[character, camera]);
    memory.node(character, __workspace, "Model", &[character_part]);
    memory.node(camera, __workspace, "Camera", &[view_part]);
    for (part, parent) in [(character_part, character), (view_part, camera)] {
        memory.part(
            part,
            parent,
            __can_query,
            0.0,
            Vec3 { x: 5.0, y: 0.0, z: 0.0 },
            identity(),
            Vec3 { x: 2.0, y: 2.0, z: 2.0 },
        );
    }
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[character], now);

    assert_eq!(world.ignored, [character]);
    assert_eq!(
        world.line(
            Vec3::default(),
            Vec3 {
                x: 10.0,
                y: 0.0,
                z: 0.0,
            },
            now,
        ),
        Ok(true),
    );

}

#[test]
fn terrain_presence_is_reported_without_disabling_part_queries() {

    let memory = Memory::default();
    let terrain = 0x20000;
    memory.node(__workspace, 0, "Workspace", &[terrain]);
    memory.node(terrain, __workspace, "Terrain", &[]);
    let now = Instant::now();
    let mut world = World::default();
    complete(&mut world, &memory, &[], now);

    assert!(world.residuals().terrain_present);
    assert_eq!(
        world.line(
            Vec3::default(),
            Vec3 {
                x: 10.0,
                y: 0.0,
                z: 0.0,
            },
            now,
        ),
        Ok(true),
    );

}
