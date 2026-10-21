use super::*;

const part: usize = 0x61000;
const special: usize = 0xA0000;
const child_list: usize = 0xB0000;
const child_entries: usize = 0xB1000;
const key: &str = "@mesh_61000_Mesh";

fn fixture(present: bool) -> Memory {

    let (mut memory, _) = mesh_fixture(2);
    memory.set_class(part, "Part");
    memory.set(part + offsets::instance::children_start(), child_list);
    memory.set(child_list, child_entries);
    memory.set(child_list + offsets::instance::children_end(), child_entries + usize::from(present) * 0x10);
    memory.set(child_entries, special);
    memory.set_class(special, "SpecialMesh");
    memory.set(special + offsets::instance::parent(), part);
    memory

}

#[test]
fn cached_special_mesh_never_reenumerates_the_part_children() {

    let mut memory = fixture(true);
    for index in 0..64 {

        let address = 0x500000 + index * 0x1000;
        memory.set(child_entries + index * 0x10, address);
        memory.set_class(address, "Folder");

    }
    memory.set(child_entries + 64 * 0x10, special);
    memory.set(child_list + offsets::instance::children_end(), child_entries + 65 * 0x10);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    let header_reads = memory.count(part + offsets::instance::children_start());
    let entry_reads = memory.count(child_entries);
    memory.reads.lock().unwrap().clear();

    for tick in 1..=9 {
        assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(tick * 50))[key], part);
    }
    assert_eq!(header_reads, 2);
    assert_eq!(entry_reads, 2);
    assert_eq!(memory.count(part + offsets::instance::children_start()), 0);
    assert_eq!(memory.count(child_entries), 0);
    assert_eq!(memory.count(special + offsets::instance::parent()), 9);
    assert_eq!(memory.count(special + offsets::instance::class_descriptor()), 9);

}

#[test]
fn detached_special_mesh_is_rejected_even_when_the_child_list_is_stale() {

    let mut memory = fixture(true);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    memory.set(special + offsets::instance::parent(), 0_usize);
    assert!(!scan_avatar(&memory, &mut cache, now + Duration::from_millis(50)).contains_key(key));
    memory.reads.lock().unwrap().clear();
    assert!(!scan_avatar(&memory, &mut cache, now + Duration::from_millis(100)).contains_key(key));
    assert_eq!(memory.count(part + offsets::instance::children_start()), 0);

}

#[test]
fn replaced_special_mesh_is_discovered_once_and_then_validated_directly() {

    let mut memory = fixture(true);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    let replacement = special + 0x1000;
    memory.set(special + offsets::instance::parent(), 0x42000_usize);
    memory.set(child_entries, replacement);
    memory.set_class(replacement, "SpecialMesh");
    memory.set(replacement + offsets::instance::parent(), part);
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(50))[key], part);
    memory.reads.lock().unwrap().clear();
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(100))[key], part);
    assert_eq!(memory.count(part + offsets::instance::children_start()), 0);
    assert_eq!(memory.count(special + offsets::instance::parent()), 0);
    assert_eq!(memory.count(replacement + offsets::instance::parent()), 1);

}

#[test]
fn reused_special_mesh_address_with_another_class_is_rejected() {

    let mut memory = fixture(true);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    memory.set_class(special, "Folder");
    assert!(!scan_avatar(&memory, &mut cache, now + Duration::from_millis(50)).contains_key(key));

}

#[test]
fn unreadable_special_mesh_parent_rejects_the_cached_part() {

    let mut memory = fixture(true);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    memory.fail_at = Some(special + offsets::instance::parent());
    let character = Instance::new(&memory, root);
    let children = character.children().unwrap();
    let mut names = vec![None; children.len()];
    let (mut parts, mut addresses, mut rotations, mut sizes) =
        (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    let result = read_avatar_parts(
        &memory,
        character,
        &children,
        &mut names,
        None,
        &mut parts,
        &mut addresses,
        &mut rotations,
        &mut sizes,
        &mut cache,
        now + Duration::from_millis(50),
    );
    assert!(result.is_err());
    assert!(!addresses.contains_key(key));

}

#[test]
fn missing_special_mesh_retries_at_discovery_expiry_without_cached_tick_scans() {

    let mut memory = fixture(false);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert!(!scan_avatar(&memory, &mut cache, now).contains_key(key));
    memory.set(child_list + offsets::instance::children_end(), child_entries + 0x10);
    memory.reads.lock().unwrap().clear();
    for tick in 1..=9 {
        assert!(!scan_avatar(&memory, &mut cache, now + Duration::from_millis(tick * 50)).contains_key(key));
    }
    assert_eq!(memory.count(part + offsets::instance::children_start()), 0);
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(500))[key], part);
    assert_eq!(memory.count(part + offsets::instance::children_start()), 2);

}

#[test]
fn target_scope_change_drops_special_mesh_identity_cache() {

    let memory = fixture(true);
    let mut cache = AvatarCache::default();
    cache.set_scope(1, 2, 3);
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    memory.reads.lock().unwrap().clear();
    cache.set_scope(4, 2, 3);
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(50))[key], part);
    assert_eq!(memory.count(part + offsets::instance::children_start()), 2);

}

#[test]
fn part_class_replacement_drops_the_old_special_mesh_binding() {

    let mut memory = fixture(true);
    let mut cache = AvatarCache::default();
    let now = Instant::now();
    assert_eq!(scan_avatar(&memory, &mut cache, now)[key], part);
    memory.set_class(part, "MeshPart");
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(50))[key], part);
    memory.reads.lock().unwrap().clear();
    assert_eq!(scan_avatar(&memory, &mut cache, now + Duration::from_millis(100))[key], part);
    assert_eq!(memory.count(part + offsets::instance::children_start()), 0);
    assert_eq!(memory.count(special + offsets::instance::parent()), 0);

}
