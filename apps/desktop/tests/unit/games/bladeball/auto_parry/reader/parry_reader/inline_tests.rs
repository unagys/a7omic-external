use super::*;
use crate::process::ProcessError;
use bytemuck::{Pod, bytes_of};

#[path = "multi_ball_catalog.rs"]
mod multi_ball_catalog;

#[path = "fracture.rs"]
mod fracture;

#[derive(Default)]
struct Memory {
    bytes: Mutex<std::collections::HashMap<usize, u8>>,
    reads: Mutex<Vec<usize>>,
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {

        self.bytes
            .lock()
            .extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn string(&self, address: usize, value: &str) {

        self.bytes.lock().extend(value.bytes().enumerate().map(|(index, byte)| (address + index, byte)));
        self.set(address + offsets::misc::string_length(), value.len() as u64);

    }

    fn instance(&self, address: usize, parent: usize, name: &str, class: &str) {

        self.set(address + offsets::instance::parent(), parent);
        self.set(address + offsets::instance::name_container(), address + 0x1000);
        self.string(address + 0x1000 + offsets::instance::name(), name);
        self.set(address + offsets::instance::class_descriptor(), address + 0x2000);
        self.set(address + 0x2000 + offsets::instance::class_name(), address + 0x2100);
        self.string(address + 0x2100, class);

    }

    fn children(&self, owner: usize, children: &[usize]) {

        let list = owner + 0x4000;
        let start = if children.is_empty() { 0 } else { list + 0x100 };
        self.set(owner + offsets::instance::children_start(), list);
        self.set(list, start);
        self.set(list + offsets::instance::children_end(), start + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(start + index * 0x10, *child);
        }

    }

    fn attributes(&self, owner: usize, base: usize, names: &[&str]) -> usize {

        self.set(owner + 0x38, base);
        self.set(base, base + 0x100);
        self.set(base + 8, base + 0x110);
        self.set(base + 0x100, base + 0x200);
        let listing = base + 0x400;
        self.set(base + 0x210, listing);
        for (index, name) in names.iter().enumerate() {

            let key = base + 0x1000 + index * 0x100;
            self.set(listing + index * 0x58, key);
            self.string(key + 8, name);

        }
        listing

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().push(address);
        let bytes = self.bytes.lock();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = bytes.get(&(address + index)).copied().unwrap_or_default();
        }
        Ok(())

    }
}

fn frozen_memory() -> (Memory, (usize, usize, usize, usize), usize) {

    let memory = Memory::default();
    let scope = (0x1000, 0x2000, 0x3000, 0x4000);
    memory.set(scope.1 + offsets::instance::parent(), scope.0);
    memory.set(scope.2 + offsets::instance::parent(), scope.1);
    memory.set(scope.2 + offsets::base_part::primitive(), scope.3);
    let listing = memory.attributes(scope.2, 0x10000, &["realBall", "Frozen"]);
    for attribute in [listing, listing + 0x58] {

        memory.set(attribute + 0x10, 0x9000_usize);
        memory.set(attribute + attribute_value, 1_u8);

    }
    (memory, scope, listing)

}

#[test]
fn frozen_reader_uses_cached_values_and_rejects_detached_or_reused_balls() {

    let (memory, scope, listing) = frozen_memory();
    let mut frozen = Frozen::default();
    assert!(frozen.read(&memory, Some(scope), 1));
    memory.reads.lock().clear();
    for _ in 0..10 {
        assert!(frozen.read(&memory, Some(scope), 1));
    }
    let reads = memory.reads.lock();
    assert!(!reads.contains(&(scope.2 + offsets::instance::children_start())));
    assert!(!reads.contains(&(listing + 2 * 0x58)));
    drop(reads);
    memory.set(listing + 0x58 + attribute_value, 0_u8);
    assert!(!frozen.read(&memory, Some(scope), 1));
    memory.set(listing + 0x58 + attribute_value, 1_u8);
    memory.set(listing + 0x58 + 0x10, 0x9100_usize);
    assert!(!frozen.read(&memory, Some(scope), 1));
    memory.set(listing + 0x58 + 0x10, 0x9000_usize);
    memory.set(scope.2 + offsets::instance::parent(), 0_usize);
    assert!(!frozen.read(&memory, Some(scope), 1));
    memory.set(scope.2 + offsets::instance::parent(), scope.1);
    memory.set(scope.2 + offsets::base_part::primitive(), scope.3 + 0x100);
    assert!(!frozen.read(&memory, Some(scope), 1));

}

#[test]
fn frozen_reader_discards_readable_slots_after_attribute_container_replacement() {

    let (memory, scope, old) = frozen_memory();
    let mut frozen = Frozen::default();
    assert!(frozen.read(&memory, Some(scope), 1));
    let current = memory.attributes(scope.2, 0x20000, &["realBall", "Frozen"]);
    for attribute in [current, current + 0x58] {
        memory.set(attribute + 0x10, 0x9000_usize);
    }
    memory.set(current + attribute_value, 1_u8);
    memory.set(current + 0x58 + attribute_value, 0_u8);
    assert_eq!(read_value::<u8>(&memory, old + 0x58 + attribute_value).unwrap(), 1);
    assert!(!frozen.read(&memory, Some(scope), 1));
    memory.set(current + 0x58 + attribute_value, 1_u8);
    assert!(frozen.read(&memory, Some(scope), 1));
    memory.set(current + 0x58, 0_usize);
    assert!(!frozen.read(&memory, Some(scope), 1));

}

#[test]
fn frozen_reader_discovers_missing_attributes_with_bounded_retries() {

    let (memory, scope, _) = frozen_memory();
    memory.set(scope.2 + 0x38, 0_usize);
    let mut frozen = Frozen::default();
    assert!(!frozen.read(&memory, Some(scope), 1));
    memory.reads.lock().clear();
    for _ in 0..10 {
        assert!(!frozen.read(&memory, Some(scope), 1));
    }
    assert!(!memory.reads.lock().contains(&(scope.2 + 0x38)));
    memory.reads.lock().clear();
    assert!(!frozen.read(&memory, None, 2));
    assert!(memory.reads.lock().is_empty());
    assert!(!frozen.read(&memory, Some(scope), 3));
    assert!(memory.reads.lock().contains(&(scope.2 + 0x38)));

}

#[test]
fn frozen_sample_expires_and_cannot_cross_ball_or_enabled_generations() {

    let now = Instant::now();
    let scope = (0x1000, 0x2000, 0x3000, 0x4000);
    let reader = ParryReader { mailbox: Arc::new(Mailbox::default()), thread: None };
    reader.set_frozen(Some(scope));
    reader.mailbox.state.lock().frozen = Some((now, true));
    assert!(reader.poll_frozen(scope, now));
    assert!(!reader.poll_frozen(scope, now + Duration::from_millis(51)));
    assert!(!reader.poll_frozen(scope, now - Duration::from_millis(1)));
    assert!(!reader.poll_frozen((scope.0, scope.1, scope.2, scope.3 + 0x100), now));
    reader.set_frozen(None);
    reader.set_frozen(Some(scope));
    assert!(!reader.poll_frozen(scope, now));

}

#[test]
fn telekinesis_reader_samples_all_casters_and_clears_with_the_current_ability() {

    let memory = Memory::default();
    memory.set(0x2000 + offsets::instance::parent(), 0x1000_usize);
    let mut players = Vec::new();
    let mut listings = Vec::new();
    for index in 0..2 {

        let model = 0x3000 + index * 0x1000;
        memory.set(model + offsets::instance::parent(), 0x2000_usize);
        let listing =
            memory.attributes(model, 0x10000 + index * 0x10000, &["Ability", "LastAbilityUsed", "AbilityActive"]);
        memory.string(listing + attribute_value, "");
        memory.string(listing + 0x58 + attribute_value, "Telekinesis");
        memory.set(listing + 0x58 * 2 + attribute_value, 1_u8);
        listings.push(listing);
        players.push(PlayerSnapshot {
            key: PlayerKey { player_address: model, generation: 1 },
            address: model,
            character_address: model,
            bot: true,
            health: 100.0,
            updated_at_ms: unix_ms(),
            ..Default::default()
        });

    }
    let casters = (0x1000, 0x2000, Arc::from(players.clone()));
    let mut reader = Telekinesis::default();
    assert!(reader.read(&memory, Some(&casters), 1, None).is_none());
    memory.string(listings[1] + attribute_value, "Telekinesis");
    assert_eq!(reader.read(&memory, Some(&casters), 1, None), Some((players[1].key, 0x4000)));
    let local_only = (0x1000, 0x2000, Arc::from([]));
    assert_eq!(reader.read(&memory, Some(&local_only), 1, Some(&players[1])),
        Some((players[1].key, 0x4000)));
    memory.reads.lock().clear();
    reader.read(&memory, Some(&casters), 1, None);
    let reads = memory.reads.lock();
    for (player, listing) in players.iter().zip(&listings) {

        assert!(reads.contains(&(listing + attribute_value + offsets::misc::string_length())));
        assert!(!reads.contains(&(player.character_address + offsets::instance::children_start())));

    }
    drop(reads);
    memory.string(listings[1] + attribute_value, "");
    assert!(reader.read(&memory, Some(&casters), 1, None).is_none());
    memory.string(listings[1] + attribute_value, "Telekinesis");
    memory.set(0x4000 + offsets::instance::parent(), 0_usize);
    assert!(reader.read(&memory, Some(&casters), 1, None).is_none());
    memory.reads.lock().clear();
    assert!(reader.read(&memory, None, 2, None).is_none());
    assert!(memory.reads.lock().is_empty());

}

#[test]
fn telekinesis_sample_cannot_survive_respawn_disable_or_stale_roster() {

    let now = Instant::now();
    let player = PlayerSnapshot {
        key: PlayerKey { player_address: 0x3000, generation: 1 },
        character_address: 0x4000,
        health: 100.0,
        updated_at_ms: unix_ms(),
        ..Default::default()
    };
    let players = Arc::from([player.clone()]);
    let reader = ParryReader { mailbox: Arc::new(Mailbox::default()), thread: None };
    reader.set_casters(0x1000, Some(0x2000), Some(&players));
    reader.mailbox.state.lock().telekinesis = Some((now, player.key, player.character_address));
    assert!(reader.poll_telekinesis(0x1000, now));
    assert!(!reader.poll_telekinesis(0x1000, now + Duration::from_millis(51)));
    let mut changed = player.clone();
    changed.key.generation += 1;
    reader.set_casters(0x1000, Some(0x2000), Some(&Arc::from([changed])));
    assert!(!reader.poll_telekinesis(0x1000, now));
    reader.set_casters(0x1000, Some(0x2000), None);
    reader.set_casters(0x1000, Some(0x2000), Some(&players));
    assert!(!reader.poll_telekinesis(0x1000, now));
    let mut stale = player.clone();
    stale.updated_at_ms = unix_ms().saturating_sub(1_000);
    assert!(!caster_current(&stale, unix_ms()));

}

#[test]
fn target_collider_expires_and_cannot_cross_identity_changes() {

    let now = Instant::now();
    let shape = TargetShape {
        model: 0x1000,
        position: Vec3::default(),
        size: Vec3 { x: 17.0, y: 17.0, z: 17.0 },
        rotation: Mat3::default(),
        observed: now,
    };
    let reader = ParryReader::with_target(shape);
    assert!(reader.poll_target(0x1000, now).is_some());
    assert!(reader.poll_target(0x2000, now).is_none());
    assert!(
        reader
            .poll_target(0x1000, now - Duration::from_millis(1))
            .is_none()
    );
    assert!(
        reader
            .poll_target(0x1000, now + Duration::from_millis(51))
            .is_none()
    );
    reader.set_target(0x1000, false);
    assert!(reader.poll_target(0x1000, now).is_some());
    reader.set_target(0x1000, true);
    assert!(reader.poll_target(0x1000, now).is_none());
    reader.set_target(0x2000, false);
    reader.set_target(0x1000, false);
    assert!(reader.poll_target(0x1000, now).is_none());

}

#[test]
fn disabled_effects_do_not_read_memory() {

    let memory = Memory::default();
    assert_eq!(Effects::default().read(&memory, None, 0, None), (false, false));
    assert!(memory.reads.lock().is_empty());

}

#[test]
fn effect_discovery_retries_missing_objects_and_reuses_owned_links() {

    let memory = Memory::default();
    let now = Instant::now();
    let discoveries = std::cell::Cell::new(0);
    let mut path = EffectPath::default();
    let missing = || {

        discoveries.set(discoveries.get() + 1);
        None

    };
    assert!(!path.resolve(&memory, now, missing));
    assert!(!path.resolve(&memory, now + Duration::from_millis(100), missing));
    assert_eq!(discoveries.get(), 1);
    let link = EffectLink {
        address: 0x100000,
        parent: 0x200000,
        name: "Ui",
        class: "BillboardGui",
    };
    memory.instance(link.address, link.parent, link.name, link.class);
    assert!(path.resolve(&memory, now + missing_retry, || Some(vec![link])));
    for _ in 0..10 {
        assert!(path.resolve(&memory, now + missing_retry, || panic!("cached path enumerated")));
    }
    assert!(!memory.reads.lock().contains(&(link.address + offsets::instance::children_start())));
    memory.set(link.address + offsets::instance::parent(), 0usize);
    assert!(!path.resolve(&memory, now + missing_retry, || panic!("detached path rediscovered immediately")));

}

#[test]
fn bounty_gui_requires_the_owned_structure_and_rejects_duplicate_markers() {

    let memory = Memory::default();
    let (model, head, ui, icon, label, scale) = (0x100000, 0x110000, 0x120000, 0x130000, 0x140000, 0x150000);
    for (address, parent, name, class) in [
        (head, model, "Head", "Part"),
        (ui, head, "Ui", "BillboardGui"),
        (icon, ui, "Icon", "ImageLabel"),
        (label, ui, "Claimer", "TextLabel"),
        (scale, icon, "Scale", "UIScale"),
    ] {
        memory.instance(address, parent, name, class);
    }
    memory.children(model, &[head]);
    memory.children(head, &[ui]);
    memory.children(ui, &[icon, label]);
    memory.children(icon, &[scale]);
    let links = bounty_path(&memory, model, None).expect("complete bounty marker");
    assert_eq!(links.last().unwrap().address, label);
    let mut path = EffectPath { links, retry_at: None };
    memory.reads.lock().clear();
    assert!(path.resolve(&memory, Instant::now(), || panic!("owned marker rediscovered")));
    for parent in [model, head, ui, icon] {
        assert!(!memory.reads.lock().contains(&(parent + offsets::instance::children_start())));
    }
    memory.set(ui + offsets::instance::parent(), 0usize);
    assert!(!path.resolve(&memory, Instant::now(), || panic!("detached marker rediscovered")));
    memory.set(ui + offsets::instance::parent(), head);
    memory.children(head, &[ui, ui]);
    assert!(bounty_path(&memory, model, None).is_none());

}

#[test]
fn effect_samples_expire_and_cannot_survive_ball_replacement_or_disable() {

    let now = Instant::now();
    let reader = ParryReader { mailbox: Arc::new(Mailbox::default()), thread: None };
    let scope = EffectRequest {
        workspace: 1,
        alive: 2,
        model: 3,
        ball: 4,
        folder: 5,
        primitive: 6,
        bounty: true,
        martyrdom: true,
    };
    reader.set_effects(Some(scope));
    reader.mailbox.state.lock().effect_sample = Some((now, true, true));
    assert_eq!(reader.poll_effects(scope, now), (true, true));
    assert_eq!(reader.poll_effects(scope, now + Duration::from_millis(51)), (false, false));
    assert_eq!(reader.poll_effects(scope, now - Duration::from_millis(1)), (false, false));
    reader.set_effects(Some(EffectRequest { ball: 7, ..scope }));
    assert_eq!(reader.poll_effects(scope, now), (false, false));
    reader.set_effects(None);
    reader.set_effects(Some(scope));
    assert_eq!(reader.poll_effects(scope, now), (false, false));

}

#[test]
fn latest_sample_is_retained_but_expires_and_cannot_cross_models() {

    let now = Instant::now();
    let reader = ParryReader { mailbox: Arc::new(Mailbox::default()), thread: None };
    reader.request(0x1000);
    reader.mailbox.state.lock().sample = Some(ParrySample {
        model: 0x1000,
        started: now - Duration::from_millis(1),
        observed: now,
        parrying: Some(true),
    });
    reader.mailbox.state.lock().humanoid = Some(0x3000);
    assert_eq!(reader.humanoid(0x1000), Some(0x3000));
    assert!(reader.humanoid(0x2000).is_none());
    assert_eq!(reader.poll(0x1000, now).unwrap().parrying, Some(true));
    assert!(
        reader
            .poll(0x1000, now + Duration::from_millis(50))
            .is_some()
    );
    assert!(
        reader
            .poll(0x1000, now + Duration::from_millis(51))
            .is_none()
    );
    assert!(reader.poll(0x2000, now).is_none());
    assert!(reader.poll(0, now).is_none());
    let generation = reader.mailbox.state.lock().generation;
    reader.request(0x2000);
    reader.request(0x1000);
    assert!(reader.poll(0x1000, now).is_none());
    assert!(reader.humanoid(0x1000).is_none());
    assert_ne!(reader.mailbox.state.lock().generation, generation);

}
