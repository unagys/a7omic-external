use super::*;

struct Image {
    blocks: BTreeMap<usize, Vec<u8>>,
    classes: BTreeMap<String, usize>,
    next: usize,
    class_name: usize,
    class_descriptor: usize,
    reads: Vec<(usize, usize)>,
    lists: Vec<(usize, usize)>,
}

impl Image {
    fn new() -> Self {

        let layout = source::layout().unwrap();
        Self {
            blocks: BTreeMap::new(),
            classes: BTreeMap::new(),
            next: 0x10000000,
            class_name: source::offset(&layout, "Instance", "ClassName").unwrap(),
            class_descriptor: source::offset(&layout, "Instance", "ClassDescriptor").unwrap(),
            reads: Vec::new(),
            lists: Vec::new(),
        }

    }

    fn alloc(&mut self) -> usize {

        let address = self.next;
        self.next += 0x1000;
        self.blocks.insert(address, vec![0; 0x1000]);
        address

    }

    fn bytes(&mut self, address: usize, data: &[u8]) {

        let (&base, block) = self.blocks.range_mut(..=address).next_back().unwrap();
        block[address - base..address - base + data.len()].copy_from_slice(data);

    }

    fn word(&mut self, address: usize, value: usize) {

        self.bytes(address, &(value as u64).to_le_bytes());

    }

    fn string(&mut self, address: usize, value: &str) {

        let mut header = [0u8; 24];
        header[16..].copy_from_slice(&(value.len() as u64).to_le_bytes());
        if value.len() < 16 {
            header[..value.len()].copy_from_slice(value.as_bytes());
        } else {

            let storage = self.alloc();
            self.bytes(storage, value.as_bytes());
            header[..8].copy_from_slice(&(storage as u64).to_le_bytes());

        }
        self.bytes(address, &header);

    }

    fn node(&mut self, layout: &ModelLayout, kind: &str, name: &str, parent: usize) -> usize {

        let descriptor = if let Some(&value) = self.classes.get(kind) {
            value
        } else {

            let descriptor = self.alloc();
            let name = self.alloc();
            self.string(name, kind);
            self.word(descriptor + self.class_name, name);
            self.classes.insert(kind.to_string(), descriptor);
            descriptor

        };
        let address = self.alloc();
        let container = self.alloc();
        self.string(container + layout.name, name);
        self.word(address + layout.name_container, container);
        self.word(address + self.class_descriptor, descriptor);
        self.word(address + layout.common.parent, parent);
        address

    }

    fn children(&mut self, layout: &Layout, parent: usize, children: &[usize]) {

        let header = self.alloc();
        let storage = self.alloc();
        self.word(parent + layout.children, header);
        self.word(header, storage);
        self.word(header + 8, storage + children.len() * 16);
        for (index, address) in children.iter().enumerate() {
            self.word(storage + index * 16, *address);
        }
        if !children.is_empty() {
            self.lists.push((storage, children.len() * 16));
        }

    }

    fn list_reads(&self) -> usize {

        self.reads.iter().filter(|read| self.lists.contains(read)).count()

    }
}

impl Memory for Image {
    fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String> {

        self.reads.push((address, size));
        let (&base, block) = self.blocks.range(..=address).next_back().ok_or("Unmapped model fixture read")?;
        block
            .get(address - base..address - base + size)
            .map(|value| value.to_vec())
            .ok_or("Model fixture overread".into())

    }
}

struct Scene {
    model: usize,
    workspace: usize,
    player: usize,
    character: usize,
    humanoid: usize,
    animator: usize,
    description: usize,
    parts: BTreeMap<String, usize>,
}

fn target() -> AvatarDescription {

    serde_json::from_value(serde_json::json!({
        "playerAvatarType":"R15",
        "scales":{"height":1.0,"width":1.0,"head":1.0,"depth":1.0,"proportion":0.0,"bodyType":0.0},
        "bodyColor3s":{"headColor3":"EAB892","torsoColor3":"EAB892","rightArmColor3":"EAB892",
            "leftArmColor3":"EAB892","rightLegColor3":"EAB892","leftLegColor3":"EAB892"},
        "assets":[
            {"id":100,"name":"cap","assetType":{"id":8,"name":"Hat"}},
            {"id":101,"name":"shirt","assetType":{"id":11,"name":"Shirt"}},
            {"id":102,"name":"pants","assetType":{"id":12,"name":"Pants"}},
            {"id":103,"name":"head","assetType":{"id":79,"name":"DynamicHead"}},
            {"id":104,"name":"mood","assetType":{"id":78,"name":"MoodAnimation"}},
            {"id":105,"name":"axe","assetType":{"id":46,"name":"BackAccessory"}}
        ]
    }))
    .unwrap()

}

fn character(
    image: &mut Image,
    probe: &ModelProbe,
    model: usize,
    workspace: usize,
    player: usize,
    target: bool,
) -> Scene {

    let layout = &probe.layout;
    let character = image.node(layout, "Model", "local", workspace);
    let humanoid = image.node(layout, "Humanoid", "Humanoid", character);
    let animator = image.node(layout, "Animator", "Animator", humanoid);
    let description = image.node(layout, "HumanoidDescription", "HumanoidDescription", humanoid);
    image.word(player + layout.character, character);
    image.bytes(humanoid + layout.rig, &1u32.to_le_bytes());
    for (&offset, &expected) in layout.scalar_assets.iter().zip(&probe.scalar_expected) {
        image.word(
            description + offset,
            if expected == 0 || target {
                expected as usize
            } else {
                expected as usize + 100
            },
        );
    }
    for (&offset, &value) in layout.scales.iter().zip(&probe.scales) {
        image.bytes(description + offset, &(value as f32).to_le_bytes());
    }
    let mut parts = BTreeMap::new();
    for (name, color) in &probe.colors {

        let part = image.node(layout, "MeshPart", name, character);
        image.bytes(part + layout.color, if target { color } else { &[80, 80, 80] });
        if name == "Head" {

            image.bytes(part + layout.vertices, &1282u32.to_le_bytes());
            image.bytes(part + layout.skinned, &[1]);

        }
        parts.insert(name.clone(), part);

    }
    let mut children = parts.values().copied().collect::<Vec<_>>();
    children.push(humanoid);
    image.children(&layout.common, character, &children);
    image.children(&layout.common, humanoid, &[animator, description]);
    let mut children = Vec::new();
    for (kind, id) in [
        ("BodyPartDescription", 103),
        ("AccessoryDescription", 100),
        ("AccessoryDescription", 105),
    ] {

        let child = image.node(layout, kind, kind, description);
        image.word(
            child
                + if kind == "BodyPartDescription" {
                    layout.body_asset
                } else {
                    layout.accessory_asset
                },
            if target { id } else { id + 100 },
        );
        children.push(child);

    }
    image.children(&layout.common, description, &children);
    Scene {
        model,
        workspace,
        player,
        character,
        humanoid,
        animator,
        description,
        parts,
    }

}

fn fixture() -> (ModelProbe, Image, Scene) {

    let probe = ModelProbe::new(&target()).unwrap();
    let mut image = Image::new();
    let model = image.node(&probe.layout, "DataModel", "game", 0);
    let workspace = image.node(&probe.layout, "Workspace", "Workspace", model);
    let player = image.node(&probe.layout, "Player", "local", model);
    let scene = character(&mut image, &probe, model, workspace, player, true);
    (probe, image, scene)

}

#[test]
fn matching_fields_reuse_discovery_and_never_claim_full_rendering() {

    let (mut probe, mut image, scene) = fixture();
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "target_description");
    assert_eq!(state.current_asset_ids, [100, 101, 102, 103, 104, 105]);
    assert_eq!(state.assets_match, Some(true));
    assert_eq!(state.body_colors_match, Some(true));
    assert_eq!(state.scales_match, Some(true));
    assert_eq!(state.rig_matches, Some(true));
    assert_eq!(state.head_vertices, Some(1282));
    assert!(!state.full_avatar_verified);
    let lists = image.list_reads();
    for _ in 0..16 {
        assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");
    }
    assert_eq!(image.list_reads(), lists);
    assert_eq!(probe.state.character_child_lists, 1);
    assert_eq!(probe.state.description_child_lists, 2);
    let serialized = serde_json::to_value(probe.state()).unwrap();
    assert!(serialized.get("character").is_none());
    assert!(serialized.get("player").is_none());

}

#[test]
fn missing_character_and_description_wait_without_repeated_enumeration() {

    let (mut probe, mut image, scene) = fixture();
    image.word(scene.player + probe.layout.character, 0);
    for _ in 0..8 {
        assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "waiting_character");
    }
    assert_eq!(probe.state.character_child_lists, 0);
    image.word(scene.player + probe.layout.character, scene.character);
    image.word(scene.humanoid + probe.layout.common.children, 0);
    for _ in 0..8 {
        assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "waiting_description");
    }
    assert_eq!(probe.state.character_child_lists, 1);
    assert_eq!(probe.state.description_child_lists, 1);
    image.children(&probe.layout.common, scene.humanoid, &[scene.animator, scene.description]);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");
    assert_eq!(probe.state.character_child_lists, 1);
    assert_eq!(probe.state.description_child_lists, 3);

}

#[test]
fn respawn_invalidates_old_target_and_reads_only_the_new_body() {

    let (mut probe, mut image, scene) = fixture();
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");
    let replacement = character(&mut image, &probe, scene.model, scene.workspace, scene.player, false);
    image.reads.clear();
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.observed_character_generation, 2);
    assert_eq!(state.status, "other_description");
    assert_eq!(state.assets_match, Some(false));
    assert_eq!(state.body_colors_match, Some(false));
    assert_eq!(probe.character, replacement.character);
    let head = scene.parts["Head"];
    assert!(!image.reads.iter().any(|(address, _)| (head..head + 0x1000).contains(address)));

}

#[test]
fn changed_body_ownership_clears_match_and_backs_off_discovery() {

    let (mut probe, mut image, scene) = fixture();
    probe.observe(&mut image, scene.player, scene.model);
    let head = scene.parts["Head"];
    image.word(head + probe.layout.common.parent, 0);
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "waiting_model");
    assert!(state.assets_match.is_none());
    assert!(state.error.is_some());
    let lists = image.list_reads();
    for _ in 0..8 {
        probe.observe(&mut image, scene.player, scene.model);
    }
    assert_eq!(image.list_reads(), lists);
    image.word(head + probe.layout.common.parent, scene.character);
    probe.retry_at = Instant::now();
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");

}

#[test]
fn swapped_native_asset_roles_and_nonfinite_scales_cannot_match() {

    let (mut probe, mut image, scene) = fixture();
    image.word(scene.description + probe.layout.scalar_assets[3], 101);
    image.word(scene.description + probe.layout.scalar_assets[4], 102);
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.current_asset_ids, [100, 101, 102, 103, 104, 105]);
    assert_eq!(state.assets_match, Some(false));
    assert_eq!(state.status, "other_description");
    image.bytes(scene.description + probe.layout.scales[0], &f32::NAN.to_le_bytes());
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "waiting_model");
    assert!(state.scales_match.is_none());

}

#[test]
fn duplicate_part_names_are_cached_as_unsupported_and_mesh_counts_are_not_render_proof() {

    let (mut probe, mut image, scene) = fixture();
    let head = scene.parts["Head"];
    image.bytes(head + probe.layout.vertices, &0u32.to_le_bytes());
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "target_description");
    assert_eq!(state.head_vertices, Some(0));
    assert!(!state.full_avatar_verified);
    let arm = scene.parts["LeftUpperArm"];
    let container = source::word(&mut image, arm + probe.layout.name_container).unwrap();
    image.string(container + probe.layout.name, "Head");
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "unsupported_rig");
    assert!(state.assets_match.is_none());
    let lists = image.list_reads();
    for _ in 0..8 {
        probe.observe(&mut image, scene.player, scene.model);
    }
    assert_eq!(image.list_reads(), lists);

}

#[test]
fn model_state_getter_reads_no_process_data_and_reports_age() {

    let (mut probe, mut image, scene) = fixture();
    probe.observe(&mut image, scene.player, scene.model);
    probe.state.updated = Instant::now() - Duration::from_millis(20);
    let reads = image.reads.len();
    assert!(probe.state().sample_age_ms >= 20);
    assert_eq!(image.reads.len(), reads);

}

#[test]
fn initial_fields_compare_exact_colors_and_scales_across_replaced_characters() {

    let (mut probe, mut image, scene) = fixture();
    let source = character(&mut image, &probe, scene.model, scene.workspace, scene.player, false);
    let initial = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(initial.body_colors_match, Some(false));
    assert!(!initial.initial_fields_available);
    probe.capture_initial();
    assert_eq!(probe.state().initial_fields_match, Some(true));
    let lists = image.list_reads();
    probe.capture_initial();
    assert_eq!(image.list_reads(), lists);

    let target = character(&mut image, &probe, scene.model, scene.workspace, scene.player, true);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).initial_fields_match, Some(false));
    probe.capture_initial();
    assert!(probe.initial.as_ref().unwrap().assets.contains(&200));

    let restored = character(&mut image, &probe, scene.model, scene.workspace, scene.player, false);
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.initial_fields_match, Some(true));
    assert_eq!(state.observed_character_generation, 3);
    assert!(!state.full_avatar_verified);
    let head = restored.parts["Head"];
    let color = image.read(head + probe.layout.color, 3).unwrap();
    image.bytes(head + probe.layout.color, &[1, 2, 3]);
    let changed = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(changed.body_colors_match, Some(false));
    assert_eq!(changed.initial_fields_match, Some(false));
    image.bytes(head + probe.layout.color, &color);
    image.bytes(restored.description + probe.layout.scales[0], &0.9f32.to_le_bytes());
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).initial_fields_match, Some(false));
    image.bytes(restored.description + probe.layout.scales[0], &1f32.to_le_bytes());
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).initial_fields_match, Some(true));
    assert_ne!(source.character, target.character);

}

#[test]
fn missing_or_unsupported_initial_fields_stay_unavailable_and_waiting_clears_comparison() {

    let (mut probe, mut image, scene) = fixture();
    image.word(scene.player + probe.layout.character, 0);
    probe.observe(&mut image, scene.player, scene.model);
    assert!(!probe.capture_initial());
    assert!(!probe.state().initial_fields_available);
    assert_eq!(probe.state().initial_fields_match, None);
    image.word(scene.player + probe.layout.character, scene.character);
    image.bytes(scene.humanoid + probe.layout.rig, &0u32.to_le_bytes());
    probe.observe(&mut image, scene.player, scene.model);
    assert!(!probe.capture_initial());
    assert!(!probe.state().initial_fields_available);
    image.bytes(scene.humanoid + probe.layout.rig, &1u32.to_le_bytes());
    probe.observe(&mut image, scene.player, scene.model);
    assert!(probe.capture_initial());
    assert!(probe.state().initial_fields_available);
    image.word(scene.player + probe.layout.character, 0);
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert!(state.initial_fields_available);
    assert_eq!(state.initial_fields_match, None);

}

#[test]
fn two_different_nontarget_colors_are_not_a_coherent_sample() {

    struct ChangingColor {
        image: Image,
        field: usize,
        samples: u8,
    }

    impl Memory for ChangingColor {
        fn read(&mut self, address: usize, size: usize) -> Result<Vec<u8>, String> {

            if address == self.field && size == 3 {

                self.samples += 1;
                return Ok(vec![self.samples, 2, 3]);

            }
            self.image.read(address, size)

        }
    }

    let (mut probe, image, scene) = fixture();
    let mut image = ChangingColor {
        image,
        field: scene.parts["Head"] + probe.layout.color,
        samples: 0,
    };
    let state = probe.observe(&mut image, scene.player, scene.model);
    assert_eq!(state.status, "waiting_model");
    assert!(state.error.unwrap().contains("changed during sampling"));
    assert_eq!(state.body_colors_match, None);
    probe.capture_initial();
    assert!(!probe.state().initial_fields_available);

}

#[test]
fn cached_missing_description_detects_replacement_in_the_same_child_slot() {

    let (mut probe, mut image, scene) = fixture();
    image.children(&probe.layout.common, scene.humanoid, &[scene.animator]);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "waiting_description");
    let header = word(&mut image, scene.humanoid + probe.layout.common.children).unwrap();
    let storage = word(&mut image, header).unwrap();
    image.word(storage, scene.description);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");
    assert_eq!(probe.state.character_child_lists, 1);
    assert_eq!(probe.state.description_child_lists, 3);

}

#[test]
fn cached_missing_humanoid_detects_replacement_without_a_header_change() {

    let (mut probe, mut image, scene) = fixture();
    let pending = image.node(&probe.layout, "Folder", "pending", scene.character);
    let mut children = scene.parts.values().copied().collect::<Vec<_>>();
    children.push(pending);
    image.children(&probe.layout.common, scene.character, &children);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "waiting_humanoid");
    let header = word(&mut image, scene.character + probe.layout.common.children).unwrap();
    let storage = word(&mut image, header).unwrap();
    image.word(storage + (children.len() - 1) * 16, scene.humanoid);
    assert_eq!(probe.observe(&mut image, scene.player, scene.model).status, "target_description");
    assert_eq!(probe.state.character_child_lists, 2);

}
