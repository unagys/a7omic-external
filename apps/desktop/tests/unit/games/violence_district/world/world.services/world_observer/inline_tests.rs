use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::process::ProcessError;

use super::*;

#[derive(Default)]
struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    fn set<T: Pod>(&self, address: usize, value: T) {

        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }

    }

    fn set_bytes(&self, address: usize, value: &[u8]) {

        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in value.iter().enumerate() {
            memory.insert(address + index, *byte);
        }

    }

    fn set_name(&self, instance: usize, container: usize, name: &str) {

        let string = container + offsets::instance::__name;
        self.set(instance + offsets::instance::__name_container, container);
        if name.len() >= 16 {

            let data = container + 0x200;
            self.set(string, data);
            self.set_bytes(data, name.as_bytes());

        } else {
            self.set_bytes(string, name.as_bytes());
        }
        self.set(string + offsets::misc::__string_length, name.len() as u64);

    }

    fn set_string(&self, address: usize, storage: usize, value: &str) {

        if value.len() >= 16 {

            self.set(address, storage);
            self.set_bytes(storage, value.as_bytes());

        } else {
            self.set_bytes(address, value.as_bytes());
        }
        self.set(address + offsets::misc::__string_length, value.len() as u64);

    }

    fn set_class(&self, instance: usize, descriptor: usize, name: usize, class: &str) {

        self.set(instance + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, name);
        if class.len() >= 16 {

            let data = name + 0x200;
            self.set(name, data);
            self.set_bytes(data, class.as_bytes());

        } else {
            self.set_bytes(name, class.as_bytes());
        }
        self.set(name + offsets::misc::__string_length, class.len() as u64);

    }

    fn set_child(&self, parent: usize, listing: usize, child: usize) {

        self.set(parent + offsets::instance::__children_start, listing);
        self.set(listing, listing + 0x100);
        self.set(listing + offsets::instance::__children_end, listing + 0x110);
        self.set(listing + 0x100, child);

    }

    fn set_children(&self, parent: usize, listing: usize, children: &[usize]) {

        let entries = listing + 0x100;
        self.set(parent + offsets::instance::__children_start, listing);
        self.set(listing, entries);
        self.set(listing + offsets::instance::__children_end, entries + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 0x10, *child);
        }

    }

    fn set_number_attribute(
        &self,
        instance: usize,
        component: usize,
        entry: usize,
        listing: usize,
        key: usize,
        name: &str,
        value: f64,
    ) {

        self.set(instance + 0x38, component);
        self.set(component, component + 0x100);
        self.set(component + 0x8, component + 0x110);
        self.set(component + 0x100, entry);
        self.set(component + 0x108, 10_usize);
        self.set(entry, 0_u64);
        self.set(entry + 0x8, listing);
        self.set(entry + 0x10, (1_u64 << 32) | 1);
        self.set(listing, key);
        self.set(listing + 0x8, key + 0x200);
        self.set(key + 0x208, key + 0x300);
        self.set_bytes(key + 0x300, b"double");
        self.set(key + 0x300 + offsets::misc::__string_length, 6_u64);
        self.set_bytes(key + 0x8, name.as_bytes());
        self.set(key + 0x8 + offsets::misc::__string_length, name.len() as u64);
        self.set(listing + 0x18, value);

    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())

    }
}

#[test]
fn classifies_all_violence_district_world_entities_from_names() {

    assert_eq!(
        classify_world_entity("Generator_01"),
        Some(WorldEntityKind::Generator)
    );
    assert_eq!(classify_world_entity("GeneratorPoint2"), None);
    assert_eq!(classify_world_entity("GeneratorBody"), None);
    assert_eq!(
        classify_world_entity("Palletwrong"),
        Some(WorldEntityKind::Pallet)
    );
    assert_eq!(
        classify_world_entity("PalletModel"),
        Some(WorldEntityKind::Pallet)
    );
    assert_eq!(classify_world_entity("PalletCrateV1(Y)"), None);
    assert_eq!(classify_world_entity("PalletCrateV2(B)"), None);
    assert_eq!(classify_world_entity("PalletCrateV4(R)"), None);
    assert_eq!(
        classify_world_entity("WindowFrame"),
        Some(WorldEntityKind::Window)
    );
    assert_eq!(
        classify_world_entity("Exit_Gate_A"),
        Some(WorldEntityKind::ExitGate)
    );
    assert_eq!(
        classify_world_entity("Gate"),
        Some(WorldEntityKind::ExitGate)
    );
    assert_eq!(classify_world_entity("FinishLine"), None);
    assert_eq!(classify_world_entity("FininshLine"), None);
    assert_eq!(classify_world_entity("Hook"), Some(WorldEntityKind::Hook));
    assert_eq!(classify_world_entity("HooksMeat"), None);
    assert_eq!(classify_world_entity("HookDecoration"), None);
    assert_eq!(classify_world_entity("Hatch"), Some(WorldEntityKind::Hatch));
    for decoy in [
        "Generator.Point.2",
        "Generator__01",
        "Generator_01_",
        "Exit/Gate/A",
        "Exit__Gate_A",
        " Hook",
        "Hook!",
    ] {
        assert_eq!(classify_world_entity(decoy), None, "accepted {decoy}");
    }

}

#[test]
fn world_discovery_keeps_outer_canonical_roots_and_omits_detached_decoys() {

    let process = FakeProcess::default();
    let map = 0x10_000;
    let generator = 0x20_000;
    let holder = 0x30_000;
    let live_hook = 0x40_000;
    let nested_hook = 0x50_000;
    let nested_pallet = 0x60_000;
    let detached_hook = 0x70_000;

    process.set_children(map, 0x80_000, &[generator, holder, detached_hook]);
    process.set_children(generator, 0x81_000, &[nested_hook, nested_pallet]);
    process.set_child(holder, 0x82_000, live_hook);
    for (child, parent) in [
        (generator, map),
        (holder, map),
        (live_hook, holder),
        (nested_hook, generator),
        (nested_pallet, generator),
    ] {
        process.set(child + offsets::instance::__parent, parent);
    }
    process.set(detached_hook + offsets::instance::__parent, 0xdead);
    for (index, (address, class, name)) in [
        (generator, "Model", "Generator_01"),
        (holder, "Folder", "Hooks"),
        (live_hook, "Model", "Hook"),
        (nested_hook, "Model", "Hook"),
        (nested_pallet, "MeshPart", "PalletModel"),
        (detached_hook, "Model", "Hook"),
    ]
    .into_iter()
    .enumerate()
    {

        process.set_class(address, 0x90_000 + index * 0x1000, 0x90_100 + index * 0x1000, class);
        process.set_name(address, 0xa0_000 + index * 0x1000, name);

    }
    let mut observation = WorldObservation::default();
    let nodes = world_nodes(Instance::new(&process, map), &mut observation).unwrap();
    let addresses = nodes.into_iter().map(|(instance, _)| instance.address).collect::<Vec<_>>();

    assert_eq!(addresses, vec![generator, live_hook]);
    assert!(
        observation
            .issues
            .iter()
            .any(|issue| issue.contains("detached child omitted"))
    );

}

#[test]
fn exit_gate_geometry_keeps_only_the_canonical_box_and_lever_main() {

    let process = FakeProcess::default();
    let gate = 0x10_000;
    let wall = 0x20_000;
    let box_part = 0x30_000;
    let lever = 0x40_000;
    let main = 0x50_000;
    process.set_children(gate, 0x60_000, &[wall, box_part, lever]);
    process.set_child(lever, 0x61_000, main);
    for (child, parent) in [(wall, gate), (box_part, gate), (lever, gate), (main, lever)] {
        process.set(child + offsets::instance::__parent, parent);
    }
    process.set_class(gate, 0x70_000, 0x71_000, "Model");
    process.set_class(wall, 0x72_000, 0x73_000, "Part");
    process.set_class(box_part, 0x74_000, 0x75_000, "Part");
    process.set_class(lever, 0x76_000, 0x77_000, "Model");
    process.set_class(main, 0x78_000, 0x79_000, "Part");
    process.set_name(wall, 0x80_000, "Wall");
    process.set_name(box_part, 0x81_000, "Box");
    process.set_name(lever, 0x82_000, "ExitLever");
    process.set_name(main, 0x83_000, "Main");
    for (index, part) in [wall, box_part, main].into_iter().enumerate() {

        let primitive = 0x90_000 + index * 0x1_000;
        process.set(part + offsets::base_part::__primitive, primitive);
        process.set(part + offsets::base_part::__transparency, 0.0_f32);
        process.set(primitive + offsets::primitive::__position, Vec3 { x: index as f32, y: 0.0, z: 0.0 });
        process.set(
            primitive + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        );
        process.set(primitive + offsets::primitive::__size, Vec3 { x: 1.0, y: 1.0, z: 1.0 });
        process.set(part + offsets::base_part::__shape, 1_u8);

    }

    let (geometry, occlusion) = gate_geometry(&process, Instance::new(&process, gate)).unwrap();
    let addresses = geometry.iter().map(|part| part.address).collect::<Vec<_>>();

    assert_eq!(addresses, vec![box_part, main]);
    assert_eq!(occlusion, vec![box_part, main]);
    assert_eq!(gate_position(Instance::new(&process, gate)).unwrap().x, 2.0);

}

#[test]
fn exit_gate_geometry_rejects_duplicate_canonical_parts() {

    let process = FakeProcess::default();
    let gate = 0x10_000;
    let first = 0x20_000;
    let second = 0x30_000;
    process.set_children(gate, 0x40_000, &[first, second]);
    for (index, part) in [first, second].into_iter().enumerate() {

        process.set(part + offsets::instance::__parent, gate);
        process.set_class(part, 0x50_000 + index * 0x1000, 0x50_100 + index * 0x1000, "Part");
        process.set_name(part, 0x60_000 + index * 0x1000, "Box");

    }

    assert_eq!(
        gate_geometry(&process, Instance::new(&process, gate)).unwrap_err(),
        "exit gate has duplicate canonical Box parts"
    );
    assert!(gate_position(Instance::new(&process, gate)).is_none());

}

#[test]
fn ignores_names_without_a_world_kind() {

    assert_eq!(classify_world_entity("Map"), None);
    assert_eq!(classify_world_entity("FinishPlatform"), None);

}

#[test]
fn accepts_world_models_and_the_pallet_mesh_schema_only() {

    for kind in [
        WorldEntityKind::Generator,
        WorldEntityKind::Pallet,
        WorldEntityKind::Window,
        WorldEntityKind::ExitGate,
        WorldEntityKind::Hook,
        WorldEntityKind::Hatch,
    ] {

        assert!(is_world_entity_class(kind, "Model"));
        assert_eq!(
            is_world_entity_class(kind, "MeshPart"),
            kind == WorldEntityKind::Pallet
        );
        for class in ["Part", "Motor6D", "StringValue"] {
            assert!(!is_world_entity_class(kind, class));
        }

    }

}

#[test]
fn resolves_only_live_pallet_states_from_the_gameplay_folder() {

    let process = FakeProcess::default();
    let pallets = 0x1000;
    let active = 0x2000;
    let active_root = 0x3000;
    let map = 0x4000;
    let decorative = 0x5000;
    let decorative_root = 0x6000;
    let consumed = 0x7000;
    let dropped = 0x8000;
    let dropped_root = 0x9000;
    let active_primitive = 0xa000;
    let dropped_primitive = 0xb000;

    process.set_name(pallets, 0x10000, "Pallets");
    process.set(pallets + offsets::instance::__parent, map);
    process.set_name(active_root, 0x11000, "HumanoidRootPart");
    process.set_name(map, 0x12000, "Map");
    process.set_name(decorative_root, 0x13000, "HumanoidRootPart");
    process.set_name(dropped_root, 0x14000, "HumanoidRootPart");
    for (index, address) in [active, decorative, consumed, dropped].into_iter().enumerate() {

        process.set_name(address, 0x30000 + index * 0x1000, "Palletwrong");
        process.set_class(address, 0x40000 + index * 0x1000, 0x40100 + index * 0x1000, "Model");

    }
    for (index, (root, parent)) in [(active_root, active), (decorative_root, decorative), (dropped_root, dropped)]
        .into_iter()
        .enumerate()
    {

        process.set_class(root, 0x50000 + index * 0x1000, 0x50100 + index * 0x1000, "Part");
        process.set(root + offsets::instance::__parent, parent);

    }
    process.set(active + offsets::instance::__parent, pallets);
    process.set(consumed + offsets::instance::__parent, pallets);
    process.set(decorative + offsets::instance::__parent, map);
    process.set(dropped + offsets::instance::__parent, pallets);
    process.set_child(active, 0x20000, active_root);
    process.set_child(decorative, 0x21000, decorative_root);
    process.set_child(dropped, 0x22000, dropped_root);
    process.set(active_root + offsets::base_part::__primitive, active_primitive);
    process.set(dropped_root + offsets::base_part::__primitive, dropped_primitive);
    process.set(
        active_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
    );
    process.set(
        dropped_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0] },
    );

    assert_eq!(
        read_pallet_state(Instance::new(&process, active), map),
        Some(PalletState::Available)
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, dropped), map),
        Some(PalletState::Dropped)
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, consumed), map),
        None
    );
    assert_eq!(
        read_pallet_state(Instance::new(&process, decorative), map),
        None
    );

}

#[test]
fn resolves_a_finite_descendant_when_the_entity_position_is_invalid() {

    let process = FakeProcess::default();
    let entity = 0x1000;
    let model = 0x2000;
    let part = 0x3000;
    let invalid_primitive = 0x4000;
    let part_primitive = 0x5000;
    let expected = crate::shared::shared_math::Vec3 { x: 12.0, y: 8.0, z: -4.0 };
    process.set(entity + offsets::base_part::__primitive, invalid_primitive);
    process.set(
        invalid_primitive + offsets::primitive::__position,
        crate::shared::shared_math::Vec3 { x: f32::NAN, y: f32::INFINITY, z: 0.0 },
    );
    process.set_child(entity, 0x6000, model);
    process.set_child(model, 0x7000, part);
    process.set_class(entity, 0x8000, 0x9000, "Folder");
    process.set_class(model, 0xa000, 0xb000, "Model");
    process.set_class(part, 0xc000, 0xd000, "Part");
    process.set(part + offsets::base_part::__primitive, part_primitive);
    process.set(part_primitive + offsets::primitive::__position, expected);

    assert_eq!(
        entity_position(Instance::new(&process, entity)),
        Some(expected)
    );

}

#[test]
fn reads_live_visual_part_geometry_for_world_outlines() {

    let process = FakeProcess::default();
    let entity = 0x1000;
    let part = 0x2000;
    let primitive = 0x3000;
    let position = crate::shared::shared_math::Vec3 { x: 12.0, y: 8.0, z: -4.0 };
    let rotation = crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
    let size = crate::shared::shared_math::Vec3 { x: 4.0, y: 5.0, z: 6.0 };

    process.set_child(entity, 0x4000, part);
    process.set(part + offsets::instance::__parent, entity);
    process.set_class(entity, 0x8000, 0x8100, "Model");
    process.set_class(part, 0x5000, 0x6000, "MeshPart");
    process.set_name(part, 0x7000, "GeneratorBody");
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(primitive + offsets::primitive::__position, position);
    process.set(primitive + offsets::primitive::__rotation, rotation);
    process.set(primitive + offsets::primitive::__size, size);

    assert_eq!(
        entity_geometry(&process, Instance::new(&process, entity)).unwrap(),
        (
            vec![WorldPartGeometry {
                address: part,
                position,
                rotation,
                size,
                authored_scale: None,
                mesh_id: None,
                mesh: None,
            }],
            vec![part],
        )
    );

}

#[test]
fn generator_geometry_keeps_structural_meshes_and_ignores_support_parts() {

    let process = FakeProcess::default();
    let generator = 0x1000;
    let cable = 0x7000;
    let parts = [
        (0x2000, "RootPart", "Part"),
        (0x3000, "Machines", "MeshPart"),
        (0x4000, "CrankShaft.001", "MeshPart"),
        (0x5000, "PistonOutside", "MeshPart"),
        (0x6000, "Lamp1", "MeshPart"),
        (cable, "Cables", "MeshPart"),
        (0x8000, "GeneratorBody", "MeshPart"),
        (0x9000, "GeneratorPoint2", "Part"),
        (0xa000, "Gen Invis", "Part"),
        (0xb000, "HitBox", "Part"),
        (0xc000, "DefaultMaterialCable", "MeshPart"),
    ];
    let children = 0xd000;
    let cable_segment = 0x4_0000;
    let cable_children = 0x4_1000;

    process.set_children(generator, children, &parts.iter().map(|(part, _, _)| *part).collect::<Vec<_>>());
    process.set_children(cable, cable_children, &[cable_segment]);
    process.set_class(generator, 0xe000, 0xe100, "Model");
    for (index, (part, name, class)) in parts.into_iter().enumerate() {

        process.set(part + offsets::instance::__parent, generator);
        process.set_class(part, 0x5_0000 + index * 0x1000, 0x5_0100 + index * 0x1000, class);
        process.set_name(part, 0x6_0000 + index * 0x1000, name);
        if matches!(
            name,
            "Machines" | "CrankShaft.001" | "PistonOutside" | "Lamp1" | "GeneratorBody"
        ) {

            let primitive = 0x7_0000 + index * 0x1000;
            process.set(part + offsets::base_part::__primitive, primitive);
            process.set(primitive + offsets::primitive::__position, Vec3 { x: index as f32, y: 3.0, z: 4.0 });
            process.set(
                primitive + offsets::primitive::__rotation,
                crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            );
            process.set(primitive + offsets::primitive::__size, Vec3 { x: 4.0, y: 5.0, z: 6.0 });

        }

    }
    process.set(cable_segment + offsets::instance::__parent, cable);
    process.set_class(cable_segment, 0x4_2000, 0x4_3000, "Part");
    process.set_name(cable_segment, 0x4_4000, "Segment");
    let segment_primitive = 0x4_5000;
    process.set(cable_segment + offsets::base_part::__primitive, segment_primitive);
    process.set(segment_primitive + offsets::primitive::__position, Vec3 { x: 8.0, y: 5.0, z: 4.0 });
    process.set(
        segment_primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
    );
    process.set(segment_primitive + offsets::primitive::__size, Vec3 { x: 2.0, y: 2.0, z: 2.0 });

    let (geometry, ignored) = generator_geometry(&process, Instance::new(&process, generator)).unwrap();

    assert_eq!(
        geometry.iter().map(|part| part.address).collect::<Vec<_>>(),
        [0x3000, 0x4000, 0x5000, 0x6000, 0x8000]
    );
    assert_eq!(
        ignored,
        [
            0x2000, 0x3000, 0x4000, 0x5000, 0x6000, 0x7000, 0x8000, 0x9000, 0xa000, 0xb000, 0xc000,
            0x4_0000,
        ]
    );

}

#[test]
fn standalone_mesh_part_keeps_its_own_exact_geometry() {

    let process = FakeProcess::default();
    let part = 0x2000;
    let primitive = 0x3000;
    let position = Vec3 { x: 4.0, y: 2.0, z: 8.0 };
    let rotation = crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
    let size = Vec3 { x: 6.0, y: 1.0, z: 3.0 };

    process.set_class(part, 0x5000, 0x6000, "MeshPart");
    process.set_name(part, 0x7000, "PalletModel");
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(part + offsets::base_part::__transparency, 0.0_f32);
    process.set(primitive + offsets::primitive::__position, position);
    process.set(primitive + offsets::primitive::__rotation, rotation);
    process.set(primitive + offsets::primitive::__size, size);

    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, part)).unwrap();

    assert_eq!(geometry.len(), 1);
    assert_eq!(geometry[0].address, part);
    assert_eq!(geometry[0].position, position);
    assert_eq!(geometry[0].size, size);
    assert_eq!(ignored, vec![part]);

}

#[test]
fn special_mesh_keeps_its_authored_scale_and_never_becomes_a_part_box() {

    let process = FakeProcess::default();
    let part = 0x20_000;
    let primitive = 0x30_000;
    let mesh = 0x40_000;
    let scale = Vec3 { x: 2.0, y: 3.0, z: 4.0 };

    process.set_class(part, 0x50_000, 0x51_000, "Part");
    process.set_class(mesh, 0x52_000, 0x53_000, "SpecialMesh");
    process.set_child(part, 0x60_000, mesh);
    process.set(part + offsets::base_part::__primitive, primitive);
    process.set(primitive + offsets::primitive::__position, Vec3::default());
    process.set(
        primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
    );
    process.set(primitive + offsets::primitive::__size, Vec3 { x: 20.0, y: 20.0, z: 20.0 });
    process.set(part + offsets::base_part::__shape, 1_u8);
    process.set(mesh + offsets::special_mesh::__scale, scale);
    process.set_string(mesh + offsets::special_mesh::__mesh_id, 0x70_000, "rbxassetid://12345");

    let geometry = read_part_geometry(&process, Instance::new(&process, part), "Part").unwrap();

    assert_eq!(geometry.mesh_id, Some(12_345));
    assert_eq!(geometry.authored_scale, Some(scale));
    assert!(geometry.mesh.is_none());

    process.set(mesh + offsets::special_mesh::__mesh_id + offsets::misc::__string_length, 0_u64);
    let unresolved = read_part_geometry(&process, Instance::new(&process, part), "Part").unwrap();

    assert_eq!(unresolved.mesh_id, None);
    assert_eq!(unresolved.authored_scale, None);
    assert!(unresolved.mesh.is_none());

}

#[test]
fn mixed_models_keep_visible_native_parts_and_exact_mesh_parts() {

    let process = FakeProcess::default();
    let entity = 0x10000;
    let native = 0x20000;
    let mesh = 0x30000;
    let hidden = 0x40000;
    let listing = 0x50000;
    process.set_class(entity, entity + 0x1000, entity + 0x1100, "Model");
    process.set(entity + offsets::instance::__children_start, listing);
    process.set(listing, listing + 0x100);
    process.set(listing + offsets::instance::__children_end, listing + 0x130);
    for (index, (address, class)) in [(native, "Part"), (mesh, "MeshPart"), (hidden, "Part")].into_iter().enumerate() {

        process.set(listing + 0x100 + index * 0x10, address);
        process.set(address + offsets::instance::__parent, entity);
        process.set_class(address, address + 0x1000, address + 0x1100, class);
        process.set_name(address, address + 0x2000, "Body");
        process.set(address + offsets::base_part::__primitive, address + 0x3000);
        process.set(address + offsets::base_part::__transparency, if address == hidden { 1.0_f32 } else { 0.0 });
        process.set(address + offsets::base_part::__shape, 2_u8);
        process.set(address + 0x3000 + offsets::primitive::__position, Vec3::default());
        process.set(
            address + 0x3000 + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        );
        process.set(address + 0x3000 + offsets::primitive::__size, Vec3 { x: 4.0, y: 2.0, z: 2.0 });

    }
    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, entity)).unwrap();
    assert_eq!(geometry.len(), 2);
    let cylinder = geometry.iter().find(|part| part.address == native).unwrap();
    assert!(cylinder.mesh_id.is_none());
    assert!(cylinder.mesh.as_ref().unwrap().render_vertices.len() > 8);
    assert!(geometry.iter().any(|part| part.address == mesh));
    assert_eq!(ignored, vec![native, mesh, hidden]);

}

#[test]
fn geometry_omits_helper_transparent_and_detached_parts_from_the_outline() {

    let process = FakeProcess::default();
    let entity = 0x10000;
    let visible = 0x20000;
    let helper = 0x30000;
    let transparent = 0x40000;
    let detached = 0x50000;
    process.set_children(entity, 0x60000, &[visible, helper, transparent, detached]);
    process.set_class(entity, 0x70000, 0x70100, "Model");
    for (index, (part, class, name, parent, alpha)) in [
        (visible, "Part", "Body", entity, 0.0_f32),
        (helper, "MeshPart", "InteractionHitbox", entity, 0.0_f32),
        (transparent, "Part", "GlassHelper", entity, 0.9995_f32),
        (detached, "Part", "Body", 0xdead, 0.0_f32),
    ]
    .into_iter()
    .enumerate()
    {

        process.set_class(part, 0x71000 + index * 0x1000, 0x71100 + index * 0x1000, class);
        process.set_name(part, 0x91000 + index * 0x1000, name);
        process.set(part + offsets::instance::__parent, parent);
        process.set(part + offsets::base_part::__transparency, alpha);

    }
    let primitive = 0x80000;
    process.set(visible + offsets::base_part::__primitive, primitive);
    process.set(visible + offsets::base_part::__shape, 1_u8);
    process.set(primitive + offsets::primitive::__position, Vec3::default());
    process.set(
        primitive + offsets::primitive::__rotation,
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
    );
    process.set(primitive + offsets::primitive::__size, Vec3 { x: 2.0, y: 2.0, z: 2.0 });

    let (geometry, ignored) = entity_geometry(&process, Instance::new(&process, entity)).unwrap();

    assert_eq!(
        geometry.iter().map(|part| part.address).collect::<Vec<_>>(),
        vec![visible]
    );
    assert_eq!(ignored, vec![visible, helper, transparent]);

}

#[test]
fn repeated_native_world_parts_reuse_the_same_topology() {

    let first = native_geometry(NativeShape::Wedge).unwrap();
    let second = native_geometry(NativeShape::Wedge).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(first.triangles.len(), 8);
    assert_eq!(first.vertices.len(), 6);

}

#[test]
fn reads_generator_progress_from_the_live_model_attribute() {

    let process = FakeProcess::default();
    let generator = 0x1000;
    process.set_number_attribute(generator, 0x2000, 0x3000, 0x4000, 0x5000, "RepairProgress", 63.0);

    assert_eq!(
        read_generator_progress(&process, Instance::new(&process, generator)),
        Some(GeneratorProgress {
            current: 63.0,
            maximum: 100.0,
        })
    );

}

#[test]
fn generator_progress_rejects_non_numeric_attribute_payloads() {

    for kind in ["bool", "string", "int64"] {

        let process = FakeProcess::default();
        let generator = 0x1000;
        let key = 0x5000;
        process.set_number_attribute(generator, 0x2000, 0x3000, 0x4000, key, "RepairProgress", 63.0);
        process.set_bytes(key + 0x300, kind.as_bytes());
        process.set(key + 0x300 + offsets::misc::__string_length, kind.len() as u64);
        assert!(read_generator_progress(&process, Instance::new(&process, generator)).is_none());

    }

}

fn progress_child(process: &FakeProcess, class: &str) -> (usize, usize) {

    let generator = 0x1000;
    let child = 0x2000;
    process.set_child(generator, 0x3000, child);
    process.set(child + offsets::instance::__parent, generator);
    process.set_name(child, 0x4000, "Progress");
    process.set_class(child, 0x5000, 0x6000, class);
    (generator, child)

}

#[test]
fn generator_number_values_use_their_value_field_not_stats_storage() {

    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "NumberValue");
    process.set(child + offsets::misc::__value, 63.25_f64);
    process.set(child + offsets::stats_item::__value, 12.0_f64);
    assert_eq!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
        Some(63.25)
    );

}

#[test]
fn generator_integer_values_are_not_reinterpreted_as_floats() {

    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "IntValue");
    process.set(child + offsets::misc::__value, 63_i64);
    process.set(child + offsets::stats_item::__value, 12.0_f64);
    assert_eq!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
        Some(63.0)
    );

}

#[test]
fn generator_stats_values_use_their_class_specific_storage() {

    for class in ["StatsItem", "IntValueInstance", "DoubleValueInstance"] {

        let process = FakeProcess::default();
        let (generator, child) = progress_child(&process, class);
        process.set(child + offsets::misc::__value, 12.0_f64);
        process.set(child + offsets::stats_item::__value, 63.0_f64);
        assert_eq!(
            read_progress_value(&process, Instance::new(&process, generator), &["Progress"]),
            Some(63.0)
        );

    }

}

#[test]
fn generator_progress_does_not_read_non_numeric_values_or_detached_children() {

    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "StringValue");
    process.set(child + offsets::misc::__value, 63.0_f64);
    process.set(child + offsets::stats_item::__value, 63.0_f64);
    let instance = Instance::new(&process, generator);
    assert!(read_progress_value(&process, instance, &["Progress"]).is_none());
    process.set_class(child, 0x5000, 0x6000, "NumberValue");
    process.set(child + offsets::instance::__parent, 0_usize);
    assert!(read_progress_value(&process, instance, &["Progress"]).is_none());

}

#[test]
fn invalid_generator_numbers_do_not_fall_back_to_a_different_float_layout() {

    for value in [f64::NAN, f64::INFINITY, -1.0, 100_001.0] {

        let process = FakeProcess::default();
        let (generator, child) = progress_child(&process, "NumberValue");
        process.set(child + offsets::misc::__value, value);
        process.set(child + offsets::stats_item::__value, 42.0_f64);
        assert!(
            read_progress_value(&process, Instance::new(&process, generator), &["Progress"])
                .is_none()
        );

    }

}

#[test]
fn generator_progress_rejects_duplicate_numeric_aliases() {

    let process = FakeProcess::default();
    let (generator, child) = progress_child(&process, "NumberValue");
    process.set(child + offsets::misc::__value, 63.0_f64);
    let duplicate = 0x7000;
    process.set(0x3000 + offsets::instance::__children_end, 0x3120_usize);
    process.set(0x3110, duplicate);
    process.set(duplicate + offsets::instance::__parent, generator);
    process.set_name(duplicate, 0x8000, "Progress");
    process.set_class(duplicate, 0x9000, 0xa000, "NumberValue");
    process.set(duplicate + offsets::misc::__value, 20.0_f64);
    assert!(
        read_progress_value(&process, Instance::new(&process, generator), &["Progress"]).is_none()
    );

}

mod pallet_tests {
    use super::*;

    const __upright: crate::shared::shared_math::Mat3 =
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
    const __dropped: crate::shared::shared_math::Mat3 =
        crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0] };

    struct PalletFixture {
        process: FakeProcess,
        workspace: usize,
        map: usize,
        folder: usize,
        pallet: usize,
        anchor: usize,
        body: usize,
    }

    fn node(process: &FakeProcess, address: usize, parent: usize, name: &str, class: &str) {

        process.set_name(address, address + 0x1000, name);
        process.set_class(address, address + 0x2000, address + 0x2100, class);
        process.set(address + offsets::instance::__parent, parent);

    }

    fn children(process: &FakeProcess, address: usize, values: &[usize]) {

        let listing = address + 0x3000;
        process.set(address + offsets::instance::__children_start, listing);
        process.set(listing, listing + 0x100);
        process.set(listing + offsets::instance::__children_end, listing + 0x100 + values.len() * 0x10);
        for (index, value) in values.iter().enumerate() {
            process.set(listing + 0x100 + index * 0x10, *value);
        }

    }

    fn part(process: &FakeProcess, address: usize, transparency: f32) {

        let primitive = address + 0x4000;
        process.set(address + offsets::base_part::__primitive, primitive);
        process.set(address + offsets::base_part::__transparency, transparency);
        process.set(address + offsets::base_part::__shape, 1_u8);
        process.set(primitive + offsets::primitive::__position, Vec3 { x: 12.0, y: 2.0, z: -8.0 });
        process.set(primitive + offsets::primitive::__rotation, __upright);
        process.set(primitive + offsets::primitive::__size, Vec3 { x: 4.0, y: 5.0, z: 1.0 });

    }

    fn fixture(mesh: bool, collection: bool, anchor_name: &str) -> PalletFixture {

        let process = FakeProcess::default();
        let (workspace, map, folder, pallet, anchor, body) = (0x10000, 0x20000, 0x30000, 0x40000, 0x50000, 0x60000);
        node(&process, workspace, 0, "Workspace", "Workspace");
        node(&process, map, workspace, "Map", "Model");
        node(&process, folder, map, "Pallets", "Folder");
        children(&process, workspace, &[map]);
        let parent = if collection { folder } else { map };
        children(&process, map, &[if collection { folder } else { pallet }]);
        if collection {
            children(&process, folder, &[pallet]);
        }
        node(
            &process,
            pallet,
            parent,
            if mesh { "PalletModel" } else { "Palletwrong" },
            if mesh { "MeshPart" } else { "Model" },
        );
        let anchor = if mesh {

            part(&process, pallet, 0.0);
            pallet

        } else {

            node(&process, anchor, pallet, anchor_name, "Part");
            node(&process, body, pallet, "Boards", "Part");
            part(&process, anchor, 1.0);
            part(&process, body, 0.0);
            children(&process, pallet, &[anchor, body]);
            anchor

        };
        PalletFixture { process, workspace, map, folder, pallet, anchor, body }

    }

    #[test]
    fn complete_scan_keeps_both_named_model_anchor_variants() {

        for name in ["HumanoidRootPart", "PrimaryPartPallet"] {

            let fixture = fixture(false, true, name);
            fixture.process.set(fixture.anchor + offsets::base_part::__transparency, 0.0_f32);
            let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
            assert_eq!(observations.len(), 1);
            let pallet = &observations[0];
            assert_eq!(pallet.address, fixture.pallet);
            assert_eq!(pallet.kind, WorldEntityKind::Pallet);
            assert_eq!(pallet.pallet_state, Some(PalletState::Available));
            assert_eq!(pallet.geometry.len(), 1);
            assert_eq!(pallet.geometry[0].address, fixture.body);
            assert!(pallet.occlusion_parts.contains(&fixture.anchor));

        }

    }

    #[test]
    fn visible_pallet_points_stay_occlusion_only() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let point = 0x70000;
        node(&fixture.process, point, fixture.pallet, "PalletPoint", "Part");
        part(&fixture.process, point, 0.0);
        children(&fixture.process, fixture.pallet, &[fixture.anchor, point, fixture.body]);

        let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;

        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].geometry.len(), 1);
        assert_eq!(observations[0].geometry[0].address, fixture.body);
        assert!(observations[0].occlusion_parts.contains(&point));

    }

    #[test]
    fn pallet_actions_use_the_exact_anchor_instead_of_the_visual_center() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let interaction = Vec3 { x: 12.0, y: 2.0, z: -8.0 };
        fixture
            .process
            .set(fixture.body + 0x4000 + offsets::primitive::__position, Vec3 { x: 80.0, y: 2.0, z: -8.0 });

        let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;

        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].position, interaction);

    }

    #[test]
    fn a_direct_map_pallet_requires_its_live_primary_anchor() {

        for name in ["HumanoidRootPart", "PrimaryPartPallet"] {

            let fixture = fixture(false, false, name);
            fixture.process.set(fixture.pallet + offsets::model::__primary_part, fixture.anchor);
            let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
            assert_eq!(observations.len(), 1);
            assert_eq!(observations[0].address, fixture.pallet);
            assert_eq!(observations[0].pallet_state, Some(PalletState::Available));
            assert_eq!(observations[0].geometry.len(), 1);
            assert_eq!(observations[0].geometry[0].address, fixture.body);

        }

    }

    #[test]
    fn a_direct_map_pallet_cannot_borrow_an_unrelated_primary_part() {

        for primary in [0, 0x50000, 0x60000, 0x70000] {

            let fixture = fixture(false, false, "HumanoidRootPart");
            fixture.process.set(fixture.pallet + offsets::model::__primary_part, primary);
            if primary == fixture.anchor {
                fixture.process.set(fixture.anchor + offsets::instance::__parent, fixture.map);
            }
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );

        }

    }

    #[test]
    fn a_primary_anchor_replaced_during_the_read_is_not_published() {

        struct ChangedPrimary<'a> {
            fixture: &'a PalletFixture,
        }
        impl ProcessIo for ChangedPrimary<'_> {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

                self.fixture.process.read_bytes(address, buffer)?;
                if address == self.fixture.anchor + 0x4000 + offsets::primitive::__rotation {
                    self.fixture.process.set(self.fixture.pallet + offsets::model::__primary_part, self.fixture.body);
                }
                Ok(())

            }
        }
        let fixture = fixture(false, false, "HumanoidRootPart");
        fixture.process.set(fixture.pallet + offsets::model::__primary_part, fixture.anchor);
        let process = ChangedPrimary { fixture: &fixture };
        assert!(
            scan_world(&process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );

    }

    #[test]
    fn decorative_mesh_payload_does_not_exhaust_world_entity_discovery() {

        let fixture = fixture(false, true, "HumanoidRootPart");
        let decoration = 0x80000;
        node(&fixture.process, decoration, fixture.map, "Decoration", "Model");
        let parts: Vec<_> = (0..4_096).map(|index| 0x100000 + index * 0x10000).collect();
        for address in &parts {
            node(&fixture.process, *address, decoration, "Boards", "Part");
        }
        children(&fixture.process, decoration, &parts);
        children(&fixture.process, fixture.map, &[decoration, fixture.folder]);

        let observation = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(observation.entities.len(), 1);
        assert_eq!(observation.entities[0].address, fixture.pallet);
        assert_eq!(
            observation.entities[0].pallet_state,
            Some(PalletState::Available)
        );
        assert!(observation.issues.is_empty());

    }

    #[test]
    fn standalone_pallet_mesh_uses_its_own_native_geometry_once() {

        for collection in [false, true] {

            let fixture = fixture(true, collection, "unused");
            let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
            assert_eq!(observations.len(), 1);
            let pallet = &observations[0];
            assert_eq!(pallet.address, fixture.pallet);
            assert_eq!(pallet.pallet_state, Some(PalletState::Available));
            assert_eq!(pallet.geometry.len(), 1);
            assert_eq!(pallet.geometry[0].address, fixture.pallet);
            assert_eq!(
                pallet.geometry[0].size,
                Vec3 {
                    x: 4.0,
                    y: 5.0,
                    z: 1.0
                }
            );
            assert!(
                pallet.geometry[0].mesh.is_none(),
                "unresolved mesh data must not become a box"
            );
            assert_eq!(pallet.occlusion_parts, [fixture.pallet]);

        }

    }

    #[test]
    fn every_supported_anchor_reports_the_observed_drop_orientation() {

        for (mesh, name) in [(false, "HumanoidRootPart"), (false, "PrimaryPartPallet"), (true, "unused")] {

            let fixture = fixture(mesh, true, name);
            fixture.process.set(fixture.anchor + 0x4000 + offsets::primitive::__rotation, __dropped);
            let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
            assert_eq!(observations.len(), 1);
            assert_eq!(observations[0].pallet_state, Some(PalletState::Dropped));

        }

    }

    #[test]
    fn a_pallet_mesh_inside_a_canonical_model_is_not_a_second_entity() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        node(&fixture.process, fixture.body, fixture.pallet, "PalletModel", "MeshPart");
        let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].address, fixture.pallet);
        assert_eq!(observations[0].geometry[0].address, fixture.body);

    }

    #[test]
    fn a_nested_pallets_folder_does_not_duplicate_the_owning_pallet_model() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let nested = 0x70000;
        node(&fixture.process, nested, fixture.pallet, "Pallets", "Folder");
        node(&fixture.process, fixture.body, nested, "PalletModel", "MeshPart");
        children(&fixture.process, fixture.pallet, &[fixture.anchor, nested]);
        children(&fixture.process, nested, &[fixture.body]);
        let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].address, fixture.pallet);
        assert_eq!(observations[0].geometry[0].address, fixture.body);

    }

    #[test]
    fn a_pallet_reparented_outside_the_current_map_is_not_a_current_entity() {

        for mesh in [false, true] {

            let fixture = fixture(mesh, true, "HumanoidRootPart");
            fixture.process.set(fixture.folder + offsets::instance::__parent, 0_usize);
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );
            fixture.process.set(fixture.folder + offsets::instance::__parent, fixture.folder);
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );

        }

    }

    #[test]
    fn a_collection_moved_during_the_anchor_read_is_not_published() {

        struct MovingCollection {
            process: FakeProcess,
            rotation: usize,
            folder: usize,
        }
        impl ProcessIo for MovingCollection {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

                self.process.read_bytes(address, buffer)?;
                if address == self.rotation {
                    self.process.set(self.folder + offsets::instance::__parent, 0_usize);
                }
                Ok(())

            }
        }
        let fixture = fixture(false, true, "PrimaryPartPallet");
        let process = MovingCollection {
            process: fixture.process,
            rotation: fixture.anchor + 0x4000 + offsets::primitive::__rotation,
            folder: fixture.folder,
        };
        assert!(
            scan_world(&process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );

    }

    #[test]
    fn alternate_schema_does_not_promote_decorations_or_wrong_classes() {

        for (mesh, name, class) in [
            (true, "PalletCrateV1(Y)", "MeshPart"),
            (true, "PalletModelDecoration", "MeshPart"),
            (true, "PalletModel", "Part"),
            (true, "Palletwrong", "MeshPart"),
            (false, "PalletModel", "Model"),
        ] {

            let fixture = fixture(mesh, true, "HumanoidRootPart");
            node(&fixture.process, fixture.pallet, fixture.folder, name, class);
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );

        }
        let fixture = fixture(true, true, "unused");
        node(&fixture.process, fixture.folder, fixture.map, "Decorations", "Folder");
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );

    }

    #[test]
    fn duplicate_conflicting_or_reparented_anchors_are_not_available_pallets() {

        for mode in 0..3 {

            let fixture = fixture(false, true, "HumanoidRootPart");
            let other = 0x70000;
            node(
                &fixture.process,
                other,
                fixture.pallet,
                if mode == 0 {
                    "HumanoidRootPart"
                } else {
                    "PrimaryPartPallet"
                },
                "Part",
            );
            part(&fixture.process, other, 1.0);
            if mode == 1 {
                fixture.process.set(other + 0x4000 + offsets::primitive::__rotation, __dropped);
            } else if mode == 2 {
                fixture.process.set(other + offsets::instance::__parent, fixture.map);
            }
            children(&fixture.process, fixture.pallet, &[fixture.anchor, other, fixture.body]);
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );

        }

    }

    #[test]
    fn consistent_named_anchors_do_not_duplicate_a_pallet() {

        let fixture = fixture(false, true, "HumanoidRootPart");
        let other = 0x70000;
        node(&fixture.process, other, fixture.pallet, "PrimaryPartPallet", "Part");
        part(&fixture.process, other, 1.0);
        children(&fixture.process, fixture.pallet, &[fixture.anchor, other, fixture.body]);
        let observations = scan_world(&fixture.process, fixture.workspace).unwrap().entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].address, fixture.pallet);

    }

    #[test]
    fn broken_anchor_rotation_or_class_does_not_masquerade_as_dropped() {

        for value in [0.0, f32::NAN, f32::INFINITY] {

            let fixture = fixture(false, true, "PrimaryPartPallet");
            fixture.process.set(
                fixture.anchor + 0x4000 + offsets::primitive::__rotation,
                crate::shared::shared_math::Mat3 { data: [value; 9] },
            );
            assert!(
                scan_world(&fixture.process, fixture.workspace)
                    .unwrap()
                    .entities
                    .is_empty()
            );

        }
        let fixture = fixture(false, true, "PrimaryPartPallet");
        node(&fixture.process, fixture.anchor, fixture.pallet, "PrimaryPartPallet", "Folder");
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );

    }

    #[test]
    fn hidden_standalone_pallet_has_no_visible_geometry() {

        let fixture = fixture(true, false, "unused");
        fixture.process.set(fixture.pallet + offsets::base_part::__transparency, 1.0_f32);
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );

    }

    fn action_players(
        position: Vec3,
        now_ms: u64,
    ) -> (crate::services::players::PlayerSnapshot, crate::services::players::PlayerRosterSnapshot) {

        use crate::services::players::{
            PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
        };
        let local = PlayerSnapshot {
            key: PlayerKey { player_address: 1, generation: 1 },
            character_address: 2,
            team_name: Some("Survivors".into()),
            life_state: PlayerLifeState::Alive,
            health: 100.0,
            max_health: 100.0,
            position: Some(position),
            sequence: 1,
            updated_at_ms: now_ms,
            state_updated_at_ms: now_ms,
            ..Default::default()
        };
        let mut killer = PlayerSnapshot {
            key: PlayerKey { player_address: 3, generation: 1 },
            character_address: 4,
            team_name: Some("Killer".into()),
            life_state: PlayerLifeState::Alive,
            health: 100.0,
            max_health: 100.0,
            position: Some(Vec3 { z: position.z + 3.0, ..position }),
            sequence: 1,
            updated_at_ms: now_ms,
            state_updated_at_ms: now_ms,
            ..Default::default()
        };
        killer.part_rotations.insert("HumanoidRootPart".into(), __upright);
        let roster = PlayerRosterSnapshot {
            sequence: 1,
            updated_at_ms: now_ms,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([killer]),
            error: None,
        };
        (local, roster)

    }

    #[test]
    fn another_objects_geometry_failure_does_not_remove_an_actionable_pallet() {

        use crate::games::violence_district::action_types::{Action, Target};
        let fixture = fixture(false, true, "PrimaryPartPallet");
        let (generator, body) = (0x70000, 0x80000);
        node(&fixture.process, generator, fixture.map, "Generator", "Model");
        node(&fixture.process, body, generator, "Body", "Part");
        children(&fixture.process, fixture.map, &[fixture.folder, generator]);
        children(&fixture.process, generator, &[body]);
        part(&fixture.process, body, 0.0);
        fixture.process.set(body + 0x4000 + offsets::primitive::__size, Vec3::default());
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 2);
        assert!(
            batch
                .issues
                .iter()
                .any(|issue| issue.contains("0x70000") && issue.contains("geometry"))
        );
        let broken = batch.entities.iter().find(|entity| entity.address == generator).unwrap();
        assert!(
            broken.geometry.is_empty(),
            "an incomplete model must not become a partial shape or box"
        );
        let position = batch.entities.iter().find(|entity| entity.address == fixture.pallet).unwrap().position;
        let now_ms = batch.updated_at_ms;
        let mut service = crate::services::world::WorldService::default();
        service.commit_observation(batch, position, now_ms).unwrap();
        let world = service.snapshot();
        let pallet = world.entities.iter().find(|entity| entity.key.address == fixture.pallet).unwrap();
        let (local, roster) = action_players(position, now_ms);
        assert_eq!(
            Action::Pallet.target(
                &local,
                &roster,
                Some(&world),
                &crate::settings::ViolenceDistrictSettings::default(),
                now_ms,
                None
            ),
            Some(Target::World(pallet.key))
        );

    }

    #[test]
    fn pallet_action_state_does_not_depend_on_its_render_geometry() {

        use crate::games::violence_district::action_types::{Action, Target};
        let fixture = fixture(false, true, "PrimaryPartPallet");
        fixture.process.set(fixture.body + 0x4000 + offsets::primitive::__size, Vec3::default());
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 1);
        assert_eq!(batch.entities[0].pallet_state, Some(PalletState::Available));
        assert!(batch.entities[0].geometry.is_empty());
        assert!(batch.issues.iter().any(|issue| issue.contains("0x40000")));
        let position = batch.entities[0].position;
        let now_ms = batch.updated_at_ms;
        let mut service = crate::services::world::WorldService::default();
        service.commit_observation(batch, position, now_ms).unwrap();
        let world = service.snapshot();
        let (local, roster) = action_players(position, now_ms);
        assert!(Action::Pallet.eligible(&local, now_ms));
        assert_eq!(
            Action::Pallet.target(
                &local,
                &roster,
                Some(&world),
                &crate::settings::ViolenceDistrictSettings::default(),
                now_ms,
                None
            ),
            Some(Target::World(world.entities[0].key))
        );

        fixture.process.set(
            fixture.anchor + 0x4000 + offsets::primitive::__rotation,
            crate::shared::shared_math::Mat3 { data: [0.0; 9] },
        );
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty(),
            "geometry recovery must not invent a valid pallet state"
        );

    }

    #[test]
    fn missing_geometry_and_position_do_not_invent_a_world_origin_target() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let (generator, body) = (0x70000, 0x80000);
        node(&fixture.process, generator, fixture.map, "Generator", "Model");
        node(&fixture.process, body, generator, "Body", "Part");
        children(&fixture.process, fixture.map, &[fixture.folder, generator]);
        children(&fixture.process, generator, &[body]);
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 1);
        assert_eq!(batch.entities[0].address, fixture.pallet);
        assert!(batch.issues.iter().any(|issue| issue.contains("0x70000")));

    }

    #[test]
    fn detached_map_reference_does_not_discard_valid_pallets() {

        let cyclic = fixture(false, true, "PrimaryPartPallet");
        children(&cyclic.process, cyclic.map, &[cyclic.folder, cyclic.map]);
        let batch = scan_world(&cyclic.process, cyclic.workspace).unwrap();
        assert_eq!(batch.entities.len(), 1);
        assert_eq!(batch.entities[0].address, cyclic.pallet);
        assert!(
            batch
                .issues
                .iter()
                .any(|issue| issue.contains("detached child omitted"))
        );

    }

    #[test]
    fn replaced_map_cannot_publish_a_partial_current_world() {

        struct ChangedMap<'a> {
            fixture: &'a PalletFixture,
            changed: AtomicBool,
        }
        impl ProcessIo for ChangedMap<'_> {
            fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

                self.fixture.process.read_bytes(address, buffer)?;
                if address == self.fixture.body + 0x4000 + offsets::primitive::__size
                    && !self.changed.swap(true, Ordering::AcqRel)
                {
                    children(&self.fixture.process, self.fixture.workspace, &[]);
                }
                Ok(())

            }
        }
        let fixture = fixture(false, true, "PrimaryPartPallet");
        let process = ChangedMap { fixture: &fixture, changed: AtomicBool::new(false) };
        let result = scan_world(&process, fixture.workspace);
        assert!(process.changed.load(Ordering::Acquire));
        assert!(
            result.is_err(),
            "a completed geometry read cannot validate a map that was replaced"
        );

    }

    #[test]
    fn gate_and_hatch_reach_the_shared_3d_scene_and_expire_with_action_data() {

        use crate::games::violence_district::{action_types::Action, world_overlay};
        let fixture = fixture(false, true, "PrimaryPartPallet");
        let (gate, gate_body, hatch, hatch_body) = (0x70000, 0x80000, 0x90000, 0xa0000);
        children(&fixture.process, fixture.map, &[gate, hatch]);
        node(&fixture.process, gate, fixture.map, "ExitGate", "Model");
        node(&fixture.process, gate_body, gate, "Box", "Part");
        children(&fixture.process, gate, &[gate_body]);
        part(&fixture.process, gate_body, 0.0);
        fixture.process.set(gate_body + offsets::base_part::__shape, 2_u8);
        node(&fixture.process, hatch, fixture.map, "Hatch", "Model");
        node(&fixture.process, hatch_body, hatch, "Body", "Part");
        children(&fixture.process, hatch, &[hatch_body]);
        part(&fixture.process, hatch_body, 0.0);
        fixture.process.set(hatch_body + offsets::base_part::__shape, 2_u8);
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 2);
        assert!(batch.issues.is_empty());
        for entity in &batch.entities {

            assert_eq!(entity.geometry.len(), 1);
            let part = &entity.geometry[0];
            assert!(part.mesh_id.is_none());
            assert!(
                part.mesh.as_ref().unwrap().render_vertices.len() > 8,
                "use the native cylinder, not its bounds"
            );
            assert_eq!(entity.occlusion_parts, vec![part.address]);

        }
        let position = batch.entities[0].position;
        let now_ms = batch.updated_at_ms;
        let mut service = crate::services::world::WorldService::default();
        service.commit_observation(batch, position, now_ms).unwrap();
        let world = service.snapshot();
        let settings = crate::settings::ViolenceDistrictSettings {
            visuals: crate::settings::ViolenceDistrictVisualSettings {
                exit_gates: true,
                hatch: true,
                fade_by_distance: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut matrix = crate::shared::shared_math::Mat4::default();
        matrix.data[0] = 0.025;
        matrix.data[5] = 0.025;
        matrix.data[11] = 0.5;
        matrix.data[15] = 1.0;
        let bounds = crate::process::WindowBounds { width: 800, height: 600, ..Default::default() };
        let mut cache = world_overlay::SceneCache::default();
        for age in [0, 1_000] {

            let at_ms = now_ms + age;
            let (local, roster) = action_players(position, at_ms);
            assert!(Action::Gate.eligible(&local, at_ms));
            let scene = world_overlay::build_scene(&mut cache, &world, matrix, Arc::from([]), &settings.visuals, at_ms)
                .unwrap();
            assert_eq!(
                scene
                    .batches
                    .iter()
                    .map(|batch| batch.instances.len())
                    .sum::<usize>(),
                2
            );
            assert!(
                !world_overlay::build_commands(&world, matrix, bounds, &settings.visuals, at_ms)
                    .is_empty()
            );
            assert!(
                Action::Gate
                    .target(&local, &roster, Some(&world), &settings, at_ms, None)
                    .is_some()
            );

        }
        for age in [1_001, 30_000] {

            let at_ms = now_ms + age;
            let (local, roster) = action_players(position, at_ms);
            assert!(Action::Gate.eligible(&local, at_ms));
            assert!(
                world_overlay::build_scene(
                    &mut cache,
                    &world,
                    matrix,
                    Arc::from([]),
                    &settings.visuals,
                    at_ms
                )
                .is_none()
            );
            assert!(
                world_overlay::build_commands(&world, matrix, bounds, &settings.visuals, at_ms)
                    .is_empty()
            );
            assert!(
                Action::Gate
                    .target(&local, &roster, Some(&world), &settings, at_ms, None)
                    .is_none()
            );

        }

    }

    #[test]
    fn geometry_issue_reporting_is_bounded_without_dropping_other_objects() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let mut entities = vec![fixture.folder];
        for index in 0..32 {

            let generator = 0x100000 + index * 0x20000;
            let body = generator + 0x10000;
            node(&fixture.process, generator, fixture.map, "Generator", "Model");
            node(&fixture.process, body, generator, "Body", "Part");
            children(&fixture.process, generator, &[body]);
            part(&fixture.process, body, 0.0);
            fixture.process.set(body + 0x4000 + offsets::primitive::__size, Vec3::default());
            entities.push(generator);

        }
        children(&fixture.process, fixture.map, &entities);
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 33);
        assert!(batch.issues.len() <= __max_world_issues + 1);
        assert!(batch.issues.last().unwrap().contains("omitted"));
        assert!(
            batch
                .entities
                .iter()
                .find(|entity| entity.address == fixture.pallet)
                .unwrap()
                .geometry[0]
                .mesh
                .is_some()
        );

    }

    #[test]
    fn collecting_gate_geometry_uses_only_the_exact_lever_and_box() {

        let fixture = fixture(false, true, "PrimaryPartPallet");
        let (gate, exit_lever, main, box_part, wall) = (0x70000, 0x80000, 0x90000, 0xa0000, 0xb0000);
        children(&fixture.process, fixture.map, &[gate]);
        node(&fixture.process, gate, fixture.map, "Gate", "Model");
        children(&fixture.process, gate, &[exit_lever, box_part, wall]);
        node(&fixture.process, exit_lever, gate, "ExitLever", "Model");
        children(&fixture.process, exit_lever, &[main]);
        for (address, parent, name) in [(main, exit_lever, "Main"), (box_part, gate, "Box"), (wall, gate, "Wall")] {

            node(&fixture.process, address, parent, name, "Part");
            part(&fixture.process, address, 0.0);

        }
        let position = Vec3 { x: 12.0, y: 2.0, z: -8.0 };
        fixture.process.set(wall + 0x4000 + offsets::primitive::__position, Vec3 { x: 92.0, ..position });
        let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
        assert_eq!(batch.entities.len(), 1);
        assert_eq!(batch.entities[0].geometry.len(), 2);
        let mut addresses = batch.entities[0].geometry.iter().map(|part| part.address).collect::<Vec<_>>();
        addresses.sort_unstable();
        assert_eq!(addresses, [main, box_part]);
        assert_eq!(
            batch.entities[0].position, position,
            "the gate interaction anchor must stay on ExitLever.Main"
        );

    }
}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_view_depth_uses_reversed_z() {

    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live depth probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live depth probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live depth probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live depth probe could not enumerate the data model")
        .expect("live depth probe found no Workspace");
    let render_engine: usize = process
        .read(process.module_base + offsets::visual_engine::__pointer)
        .expect("live depth probe could not read the render engine");
    let matrix: crate::shared::shared_math::Mat4 = process
        .read(render_engine + offsets::visual_engine::__view_matrix)
        .expect("live depth probe could not read the view matrix");
    let camera: usize = process
        .read(workspace.address + offsets::workspace::__current_camera)
        .expect("live depth probe could not read the current camera");
    let position: Vec3 = process
        .read(camera + offsets::camera::__position)
        .expect("live depth probe could not read the camera position");
    let rotation: crate::shared::shared_math::Mat3 = process
        .read(camera + offsets::camera::__rotation)
        .expect("live depth probe could not read the camera rotation");
    let forward = Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    };
    let point = |distance: f32| Vec3 {
        x: position.x + forward.x * distance,
        y: position.y + forward.y * distance,
        z: position.z + forward.z * distance,
    };
    let near = clip_depth(point(5.0), matrix).expect("near point did not project");
    let far = clip_depth(point(50.0), matrix).expect("far point did not project");

    assert!(
        near > far,
        "live projection must remain reversed-z: near={near}, far={far}"
    );

}

fn clip_depth(world: Vec3, matrix: crate::shared::shared_math::Mat4) -> Option<f32> {

    let z = world.x * matrix.data[8] + world.y * matrix.data[9] + world.z * matrix.data[10] + matrix.data[11];
    let w = world.x * matrix.data[12] + world.y * matrix.data[13] + world.z * matrix.data[14] + matrix.data[15];

    (z.is_finite() && w.is_finite() && w.abs() > f32::EPSILON).then_some(z / w)

}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_generator_progress_probe() {

    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let observations = scan_world(&process, workspace.address).expect("live probe world scan failed").entities;
    let generators = observations
        .iter()
        .filter(|observation| observation.kind == WorldEntityKind::Generator)
        .collect::<Vec<_>>();

    assert!(!generators.is_empty(), "live probe found no generator");
    assert!(
        generators
            .iter()
            .all(|generator| generator.generator_progress.is_some()),
        "a live generator has no repair percentage"
    );

}

#[test]
#[ignore = "requires an attached live Violence District round"]
fn live_hook_mesh_probe() {

    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let mut observations = scan_world(&process, workspace.address).expect("live probe world scan failed").entities;
    observations.retain(|observation| observation.kind == WorldEntityKind::Hook);
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    meshes
        .wait_for_meshes(&mut observations, Duration::from_secs(30))
        .expect("live hook mesh loading failed");
    let mut observation = scan_world(&process, workspace.address).expect("live hook rescan failed after mesh loading");
    observation.entities.retain(|entity| entity.kind == WorldEntityKind::Hook);
    meshes.refresh(&mut observation.entities).expect("live hook mesh refresh failed");
    assert!(
        observation.fresh(crate::shared::time::unix_ms()),
        "live hook rescan is stale"
    );
    let hooks = observation
        .entities
        .iter()
        .filter(|observation| observation.kind == WorldEntityKind::Hook)
        .collect::<Vec<_>>();

    assert!(!hooks.is_empty(), "live probe found no hook");
    assert!(
        hooks.iter().all(|hook| !hook.geometry.is_empty()),
        "a live hook has no geometry"
    );
    assert!(
        hooks
            .iter()
            .all(|hook| hook.geometry.iter().all(|part| part.mesh.is_some())),
        "a live hook has unresolved visible geometry"
    );

}

#[test]
#[ignore = "requires an attached live Violence District round with a generator or pallet in view"]
fn live_world_mesh_probe() {

    let auth = crate::auth::AuthControl::default();
    let process = TargetProcess::attach(crate::auth_services::AuthService::new(auth))
        .expect("live probe could not attach to Roblox");
    let fake: usize = process
        .read(process.module_base + offsets::fake_data_model::__pointer)
        .expect("live probe could not read the fake data model");
    let data_model: usize = process
        .read(fake + offsets::fake_data_model::__real_data_model)
        .expect("live probe could not read the data model");
    let workspace = Instance::new(&process, data_model)
        .find_class("Workspace")
        .expect("live probe could not enumerate the data model")
        .expect("live probe found no Workspace");
    let mut observations = scan_world(&process, workspace.address).expect("live probe world scan failed").entities;
    observations.retain(|observation| {
        matches!(
            observation.kind,
            WorldEntityKind::Generator | WorldEntityKind::Pallet
        )
    });
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    let loaded = meshes.wait_for_meshes(&mut observations, Duration::from_secs(30));
    for kind in [WorldEntityKind::Generator, WorldEntityKind::Pallet] {

        let parts = observations
            .iter()
            .filter(|entity| entity.kind == kind)
            .flat_map(|entity| &entity.geometry)
            .collect::<Vec<_>>();
        let missing = parts
            .iter()
            .filter(|part| part.mesh.is_none())
            .filter_map(|part| part.mesh_id)
            .collect::<std::collections::BTreeSet<_>>();
        eprintln!(
            "live world meshes: kind={kind:?} parts={} resolved={} unresolved_ids={missing:?}",
            parts.len(),
            parts.iter().filter(|part| part.mesh.is_some()).count()
        );

    }
    loaded.expect("live generator/pallet mesh loading failed");
    let mut observation = scan_world(&process, workspace.address).expect("live world rescan failed after mesh loading");
    observation
        .entities
        .retain(|entity| {
            matches!(
            entity.kind,
            WorldEntityKind::Generator | WorldEntityKind::Pallet
        )
        });
    meshes.refresh(&mut observation.entities).expect("live world mesh refresh failed");

    let targets = observation
        .entities
        .iter()
        .filter(|observation| {
            matches!(
                observation.kind,
                WorldEntityKind::Generator | WorldEntityKind::Pallet
            )
        })
        .collect::<Vec<_>>();
    let resolved_parts = targets
        .iter()
        .flat_map(|observation| observation.geometry.iter())
        .filter_map(|part| part.mesh.as_ref())
        .collect::<Vec<_>>();
    let local_position = targets.first().map(|target| target.position).expect("live probe has no target position");

    assert!(
        !targets.is_empty(),
        "live probe found no generator or pallet"
    );
    assert!(
        targets
            .iter()
            .all(|observation| !observation.geometry.is_empty()
                && observation.geometry.iter().all(|part| part.mesh.is_some())),
        "a live generator or pallet has unresolved visible geometry"
    );
    assert!(
        resolved_parts
            .iter()
            .all(|mesh| !mesh.render_vertices.is_empty()
                && !mesh.render_indices.is_empty()
                && mesh.render_indices.len() % 3 == 0
                && mesh
                    .render_indices
                    .iter()
                    .all(|index| (*index as usize) < mesh.render_vertices.len())),
        "a resolved live mesh has no valid indexed render surface"
    );

    let now_ms = crate::shared::time::unix_ms();
    let mut service = crate::services::world::WorldService::default();

    service
        .commit_observation(observation, local_position, now_ms)
        .expect("live probe could not publish its world snapshot");
    let render_engine: usize = process
        .read(process.module_base + offsets::visual_engine::__pointer)
        .expect("live mesh probe could not read the render engine");
    let matrix: crate::shared::shared_math::Mat4 = process
        .read(render_engine + offsets::visual_engine::__view_matrix)
        .expect("live mesh probe could not read the current view matrix");
    let settings = crate::settings::ViolenceDistrictVisualSettings {
        generators: true,
        pallets: true,
        world_distance: false,
        generator_progress: false,
        ..Default::default()
    };
    let world = service.snapshot();
    let mut cache = crate::games::violence_district::world_overlay::SceneCache::default();
    let scene = crate::games::violence_district::world_overlay::build_scene(
        &mut cache,
        &world,
        matrix,
        Arc::from([]),
        &settings,
        crate::shared::time::unix_ms(),
    )
    .expect("no current live mesh reached the scene; keep a generator or pallet in view");

    // scene submission is not native pixel or occlusion acceptance.
    assert!(!scene.batches.is_empty());
    for batch in scene.batches.iter() {

        assert!(!batch.instances.is_empty());
        assert!(
            world
                .entities
                .iter()
                .flat_map(|entity| entity.geometry.iter())
                .filter_map(|part| part.mesh.as_ref())
                .any(|mesh| Arc::ptr_eq(&batch.vertices, &mesh.render_vertices)
                    && Arc::ptr_eq(&batch.indices, &mesh.render_indices)),
            "the native scene must reuse the decoded world surface, not HUD lines or bounds"
        );

    }

}
