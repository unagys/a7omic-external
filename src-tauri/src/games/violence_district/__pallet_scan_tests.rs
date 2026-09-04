use super::*;

const __UPRIGHT: crate::shared::shared_math::Mat3 = crate::shared::shared_math::Mat3 {
    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
};
const __DROPPED: crate::shared::shared_math::Mat3 = crate::shared::shared_math::Mat3 {
    data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
};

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
    process.set(address + offsets::instance::PARENT, parent);
}

fn children(process: &FakeProcess, address: usize, values: &[usize]) {
    let listing = address + 0x3000;
    process.set(address + offsets::instance::CHILDREN_START, listing);
    process.set(listing, listing + 0x100);
    process.set(
        listing + offsets::instance::CHILDREN_END,
        listing + 0x100 + values.len() * 0x10,
    );
    for (index, value) in values.iter().enumerate() {
        process.set(listing + 0x100 + index * 0x10, *value);
    }
}

fn part(process: &FakeProcess, address: usize, transparency: f32) {
    let primitive = address + 0x4000;
    process.set(address + offsets::base_part::PRIMITIVE, primitive);
    process.set(address + offsets::base_part::TRANSPARENCY, transparency);
    process.set(address + offsets::base_part::SHAPE, 1_u8);
    process.set(
        primitive + offsets::primitive::POSITION,
        Vec3 {
            x: 12.0,
            y: 2.0,
            z: -8.0,
        },
    );
    process.set(primitive + offsets::primitive::ROTATION, __UPRIGHT);
    process.set(
        primitive + offsets::primitive::SIZE,
        Vec3 {
            x: 4.0,
            y: 5.0,
            z: 1.0,
        },
    );
}

fn fixture(mesh: bool, collection: bool, anchor_name: &str) -> PalletFixture {
    let process = FakeProcess::default();
    let (workspace, map, folder, pallet, anchor, body) =
        (0x10000, 0x20000, 0x30000, 0x40000, 0x50000, 0x60000);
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
    PalletFixture {
        process,
        workspace,
        map,
        folder,
        pallet,
        anchor,
        body,
    }
}

#[test]
fn complete_scan_keeps_both_named_model_anchor_variants() {
    for name in ["HumanoidRootPart", "PrimaryPartPallet"] {
        let fixture = fixture(false, true, name);
        fixture
            .process
            .set(fixture.anchor + offsets::base_part::TRANSPARENCY, 0.0_f32);
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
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
    node(
        &fixture.process,
        point,
        fixture.pallet,
        "PalletPoint",
        "Part",
    );
    part(&fixture.process, point, 0.0);
    children(
        &fixture.process,
        fixture.pallet,
        &[fixture.anchor, point, fixture.body],
    );

    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;

    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].geometry.len(), 1);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
    assert!(observations[0].occlusion_parts.contains(&point));
}

#[test]
fn pallet_actions_use_the_exact_anchor_instead_of_the_visual_center() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let interaction = Vec3 {
        x: 12.0,
        y: 2.0,
        z: -8.0,
    };
    fixture.process.set(
        fixture.body + 0x4000 + offsets::primitive::POSITION,
        Vec3 {
            x: 80.0,
            y: 2.0,
            z: -8.0,
        },
    );

    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;

    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].position, interaction);
}

#[test]
fn a_direct_map_pallet_requires_its_live_primary_anchor() {
    for name in ["HumanoidRootPart", "PrimaryPartPallet"] {
        let fixture = fixture(false, false, name);
        fixture.process.set(
            fixture.pallet + offsets::model::PRIMARY_PART,
            fixture.anchor,
        );
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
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
        fixture
            .process
            .set(fixture.pallet + offsets::model::PRIMARY_PART, primary);
        if primary == fixture.anchor {
            fixture
                .process
                .set(fixture.anchor + offsets::instance::PARENT, fixture.map);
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
            if address == self.fixture.anchor + 0x4000 + offsets::primitive::ROTATION {
                self.fixture.process.set(
                    self.fixture.pallet + offsets::model::PRIMARY_PART,
                    self.fixture.body,
                );
            }
            Ok(())
        }
    }
    let fixture = fixture(false, false, "HumanoidRootPart");
    fixture.process.set(
        fixture.pallet + offsets::model::PRIMARY_PART,
        fixture.anchor,
    );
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
    node(
        &fixture.process,
        decoration,
        fixture.map,
        "Decoration",
        "Model",
    );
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
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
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
    for (mesh, name) in [
        (false, "HumanoidRootPart"),
        (false, "PrimaryPartPallet"),
        (true, "unused"),
    ] {
        let fixture = fixture(mesh, true, name);
        fixture.process.set(
            fixture.anchor + 0x4000 + offsets::primitive::ROTATION,
            __DROPPED,
        );
        let observations = scan_world(&fixture.process, fixture.workspace)
            .unwrap()
            .entities;
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].pallet_state, Some(PalletState::Dropped));
    }
}

#[test]
fn a_pallet_mesh_inside_a_canonical_model_is_not_a_second_entity() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    node(
        &fixture.process,
        fixture.body,
        fixture.pallet,
        "PalletModel",
        "MeshPart",
    );
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
}

#[test]
fn a_nested_pallets_folder_does_not_duplicate_the_owning_pallet_model() {
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let nested = 0x70000;
    node(
        &fixture.process,
        nested,
        fixture.pallet,
        "Pallets",
        "Folder",
    );
    node(
        &fixture.process,
        fixture.body,
        nested,
        "PalletModel",
        "MeshPart",
    );
    children(&fixture.process, fixture.pallet, &[fixture.anchor, nested]);
    children(&fixture.process, nested, &[fixture.body]);
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
    assert_eq!(observations[0].geometry[0].address, fixture.body);
}

#[test]
fn a_pallet_reparented_outside_the_current_map_is_not_a_current_entity() {
    for mesh in [false, true] {
        let fixture = fixture(mesh, true, "HumanoidRootPart");
        fixture
            .process
            .set(fixture.folder + offsets::instance::PARENT, 0_usize);
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
        fixture
            .process
            .set(fixture.folder + offsets::instance::PARENT, fixture.folder);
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
                self.process
                    .set(self.folder + offsets::instance::PARENT, 0_usize);
            }
            Ok(())
        }
    }
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let process = MovingCollection {
        process: fixture.process,
        rotation: fixture.anchor + 0x4000 + offsets::primitive::ROTATION,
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
        node(
            &fixture.process,
            fixture.pallet,
            fixture.folder,
            name,
            class,
        );
        assert!(
            scan_world(&fixture.process, fixture.workspace)
                .unwrap()
                .entities
                .is_empty()
        );
    }
    let fixture = fixture(true, true, "unused");
    node(
        &fixture.process,
        fixture.folder,
        fixture.map,
        "Decorations",
        "Folder",
    );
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
            fixture
                .process
                .set(other + 0x4000 + offsets::primitive::ROTATION, __DROPPED);
        } else if mode == 2 {
            fixture
                .process
                .set(other + offsets::instance::PARENT, fixture.map);
        }
        children(
            &fixture.process,
            fixture.pallet,
            &[fixture.anchor, other, fixture.body],
        );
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
    node(
        &fixture.process,
        other,
        fixture.pallet,
        "PrimaryPartPallet",
        "Part",
    );
    part(&fixture.process, other, 1.0);
    children(
        &fixture.process,
        fixture.pallet,
        &[fixture.anchor, other, fixture.body],
    );
    let observations = scan_world(&fixture.process, fixture.workspace)
        .unwrap()
        .entities;
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].address, fixture.pallet);
}

#[test]
fn broken_anchor_rotation_or_class_does_not_masquerade_as_dropped() {
    for value in [0.0, f32::NAN, f32::INFINITY] {
        let fixture = fixture(false, true, "PrimaryPartPallet");
        fixture.process.set(
            fixture.anchor + 0x4000 + offsets::primitive::ROTATION,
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
    node(
        &fixture.process,
        fixture.anchor,
        fixture.pallet,
        "PrimaryPartPallet",
        "Folder",
    );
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
    fixture
        .process
        .set(fixture.pallet + offsets::base_part::TRANSPARENCY, 1.0_f32);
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
) -> (
    crate::services::players::PlayerSnapshot,
    crate::services::players::PlayerRosterSnapshot,
) {
    use crate::services::players::{
        PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    let local = PlayerSnapshot {
        key: PlayerKey {
            player_address: 1,
            generation: 1,
        },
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
        key: PlayerKey {
            player_address: 3,
            generation: 1,
        },
        character_address: 4,
        team_name: Some("Killer".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(Vec3 {
            z: position.z + 3.0,
            ..position
        }),
        sequence: 1,
        updated_at_ms: now_ms,
        state_updated_at_ms: now_ms,
        ..Default::default()
    };
    killer
        .part_rotations
        .insert("HumanoidRootPart".into(), __UPRIGHT);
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
    use crate::games::violence_district::__action_types::{Action, Target};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (generator, body) = (0x70000, 0x80000);
    node(
        &fixture.process,
        generator,
        fixture.map,
        "Generator",
        "Model",
    );
    node(&fixture.process, body, generator, "Body", "Part");
    children(&fixture.process, fixture.map, &[fixture.folder, generator]);
    children(&fixture.process, generator, &[body]);
    part(&fixture.process, body, 0.0);
    fixture
        .process
        .set(body + 0x4000 + offsets::primitive::SIZE, Vec3::default());
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 2);
    assert!(
        batch
            .issues
            .iter()
            .any(|issue| issue.contains("0x70000") && issue.contains("geometry"))
    );
    let broken = batch
        .entities
        .iter()
        .find(|entity| entity.address == generator)
        .unwrap();
    assert!(
        broken.geometry.is_empty(),
        "an incomplete model must not become a partial shape or box"
    );
    let position = batch
        .entities
        .iter()
        .find(|entity| entity.address == fixture.pallet)
        .unwrap()
        .position;
    let now_ms = batch.updated_at_ms;
    let mut service = crate::services::world::WorldService::default();
    service.commit_observation(batch, position, now_ms).unwrap();
    let world = service.snapshot();
    let pallet = world
        .entities
        .iter()
        .find(|entity| entity.key.address == fixture.pallet)
        .unwrap();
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
    use crate::games::violence_district::__action_types::{Action, Target};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    fixture.process.set(
        fixture.body + 0x4000 + offsets::primitive::SIZE,
        Vec3::default(),
    );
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
        fixture.anchor + 0x4000 + offsets::primitive::ROTATION,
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
    node(
        &fixture.process,
        generator,
        fixture.map,
        "Generator",
        "Model",
    );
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
    assert!(batch.issues.iter().any(|issue| issue.contains("detached child omitted")));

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
            if address == self.fixture.body + 0x4000 + offsets::primitive::SIZE
                && !self.changed.swap(true, Ordering::AcqRel)
            {
                children(&self.fixture.process, self.fixture.workspace, &[]);
            }
            Ok(())
        }
    }
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let process = ChangedMap {
        fixture: &fixture,
        changed: AtomicBool::new(false),
    };
    let result = scan_world(&process, fixture.workspace);
    assert!(process.changed.load(Ordering::Acquire));
    assert!(
        result.is_err(),
        "a completed geometry read cannot validate a map that was replaced"
    );
}

#[test]
fn gate_and_hatch_reach_the_shared_3d_scene_and_expire_with_action_data() {
    use crate::games::violence_district::{__action_types::Action, world_overlay};
    let fixture = fixture(false, true, "PrimaryPartPallet");
    let (gate, gate_body, hatch, hatch_body) = (0x70000, 0x80000, 0x90000, 0xa0000);
    children(&fixture.process, fixture.map, &[gate, hatch]);
    node(&fixture.process, gate, fixture.map, "ExitGate", "Model");
    node(&fixture.process, gate_body, gate, "Box", "Part");
    children(&fixture.process, gate, &[gate_body]);
    part(&fixture.process, gate_body, 0.0);
    fixture.process.set(gate_body + offsets::base_part::SHAPE, 2_u8);
    node(&fixture.process, hatch, fixture.map, "Hatch", "Model");
    node(&fixture.process, hatch_body, hatch, "Body", "Part");
    children(&fixture.process, hatch, &[hatch_body]);
    part(&fixture.process, hatch_body, 0.0);
    fixture.process.set(hatch_body + offsets::base_part::SHAPE, 2_u8);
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
    let bounds = crate::process::WindowBounds {
        width: 800,
        height: 600,
        ..Default::default()
    };
    let mut cache = world_overlay::SceneCache::default();
    for age in [0, 1_000] {
        let at_ms = now_ms + age;
        let (local, roster) = action_players(position, at_ms);
        assert!(Action::Gate.eligible(&local, at_ms));
        let scene = world_overlay::build_scene(
            &mut cache,
            &world,
            matrix,
            Arc::from([]),
            &settings.visuals,
            at_ms,
        )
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
        node(
            &fixture.process,
            generator,
            fixture.map,
            "Generator",
            "Model",
        );
        node(&fixture.process, body, generator, "Body", "Part");
        children(&fixture.process, generator, &[body]);
        part(&fixture.process, body, 0.0);
        fixture
            .process
            .set(body + 0x4000 + offsets::primitive::SIZE, Vec3::default());
        entities.push(generator);
    }
    children(&fixture.process, fixture.map, &entities);
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 33);
    assert!(batch.issues.len() <= __MAX_WORLD_ISSUES + 1);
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
    let (gate, exit_lever, main, box_part, wall) =
        (0x70000, 0x80000, 0x90000, 0xa0000, 0xb0000);
    children(&fixture.process, fixture.map, &[gate]);
    node(&fixture.process, gate, fixture.map, "Gate", "Model");
    children(&fixture.process, gate, &[exit_lever, box_part, wall]);
    node(&fixture.process, exit_lever, gate, "ExitLever", "Model");
    children(&fixture.process, exit_lever, &[main]);
    for (address, parent, name) in [
        (main, exit_lever, "Main"),
        (box_part, gate, "Box"),
        (wall, gate, "Wall"),
    ] {
        node(&fixture.process, address, parent, name, "Part");
        part(&fixture.process, address, 0.0);
    }
    let position = Vec3 {
        x: 12.0,
        y: 2.0,
        z: -8.0,
    };
    fixture.process.set(
        wall + 0x4000 + offsets::primitive::POSITION,
        Vec3 {
            x: 92.0,
            ..position
        },
    );
    let batch = scan_world(&fixture.process, fixture.workspace).unwrap();
    assert_eq!(batch.entities.len(), 1);
    assert_eq!(batch.entities[0].geometry.len(), 2);
    let mut addresses = batch.entities[0].geometry.iter()
        .map(|part| part.address)
        .collect::<Vec<_>>();
    addresses.sort_unstable();
    assert_eq!(addresses, [main, box_part]);
    assert_eq!(
        batch.entities[0].position, position,
        "the gate interaction anchor must stay on ExitLever.Main"
    );
}
