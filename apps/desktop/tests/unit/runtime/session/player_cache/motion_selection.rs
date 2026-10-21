use super::*;

#[test]
fn selected_parts_use_exact_keys_skip_missing_and_keep_each_name_once() {

    let addresses = HashMap::from([
        ("Head".to_string(), head),
        ("HumanoidRootPart".to_string(), root),
        ("LeftHand".to_string(), hand),
        ("head".to_string(), 0x1000),
        ("@mesh_1".to_string(), 0x2000),
    ]);
    let locked = ["Head", "Missing", "LeftHand", "HumanoidRootPart", "LeftHand", "head"];
    let selected = motion_parts(&addresses, false, Some(&locked))
        .map(|(name, address)| (name.as_str(), *address))
        .collect::<Vec<_>>();

    assert_eq!(selected, vec![("Head", head), ("HumanoidRootPart", root), ("LeftHand", hand), ("head", 0x1000)]);
    assert!(motion_parts(&HashMap::new(), false, Some(&locked)).next().is_none());

}

#[test]
fn full_selection_keeps_original_iteration_order_and_borrows_the_stored_keys() {

    let addresses = (0..64).map(|index| (format!("@mesh_{index}"), index)).collect::<HashMap<_, _>>();
    let expected = addresses.iter().collect::<Vec<_>>();
    let actual = motion_parts(&addresses, true, Some(&["Head", "Missing"])).collect::<Vec<_>>();
    assert_eq!(actual, expected);
    for ((name, address), (original_name, original_address)) in actual.iter().zip(expected.iter()) {

        assert!(std::ptr::eq(*name, *original_name));
        assert!(std::ptr::eq(*address, *original_address));

    }

}

#[test]
fn selected_sets_match_the_original_filter_for_missing_aliases_and_duplicate_locks() {

    let names = ["Head", "HumanoidRootPart", "LeftHand", "Torso", "@mesh_1", "head"];
    let choices = ["Head", "HumanoidRootPart", "LeftHand", "@mesh_1", "Missing"];
    for mask in 0..64 {

        let addresses = names
            .iter()
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(index, name)| (name.to_string(), index))
            .collect::<HashMap<_, _>>();
        for length in 0..4 {
            for code in 0..5usize.pow(length) {

                let locked =
                    (0..length).map(|index| choices[code / 5usize.pow(index) % choices.len()]).collect::<Vec<_>>();
                for full in [false, true] {

                    let expected = addresses
                        .iter()
                        .filter(|(name, _)| full || name.as_str() == "Head"
                            || name.as_str() == "HumanoidRootPart" || locked.contains(&name.as_str()))
                        .map(|(name, address)| (name.clone(), *address))
                        .collect::<HashMap<_, _>>();
                    let actual = motion_parts(&addresses, full, Some(&locked)).collect::<Vec<_>>();
                    let actual_map =
                        actual.iter().map(|(name, address)| ((*name).clone(), **address)).collect::<HashMap<_, _>>();
                    assert_eq!(actual.len(), actual_map.len());
                    assert_eq!(actual_map, expected);

                }

            }
        }

    }

}

#[test]
fn large_unselected_mesh_layouts_keep_core_reads_and_samples_unchanged() {

    let mut memory = Memory::fixture();
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), Vec3::default());
    let mut initial = request(false);
    initial.local_root_address = local_root;
    let baseline = scan_motion(&memory, initial).unwrap();
    let baseline_reads = memory.reads.lock().unwrap().len();

    for _ in 0..3 {

        let mut next = request(false);
        next.local_root_address = local_root;
        let player = &mut Arc::make_mut(&mut next.players.players)[0];
        player
            .part_addresses
            .extend((0..2_048).map(|index| (format!("@mesh_{index}"), 0x900000 + index * 0x100)));
        memory.reads.lock().unwrap().clear();
        let sampled = scan_motion(&memory, next).unwrap();
        assert_eq!(sampled.samples, baseline.samples);
        assert_eq!(sampled.local_position, baseline.local_position);
        assert_eq!(memory.reads.lock().unwrap().len(), baseline_reads);

    }

}

#[test]
fn locked_duplicates_and_core_names_never_repeat_a_selected_part_read() {

    let mut memory = Memory::fixture();
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), Vec3::default());
    let mut next = request(false);
    let key = next.players.players[0].key;
    next.selection.locked = Some((key, &["Head", "LeftHand", "LeftHand", "HumanoidRootPart", "Head", "Missing"]));
    let sampled = scan_motion(&memory, next).unwrap();
    assert_eq!(sampled.samples[0].parts.len(), 3);
    let reads = memory.reads.lock().unwrap();
    for address in [head, root] {
        assert_eq!(reads.iter().filter(|read| **read == address + offsets::base_part::primitive()).count(), 2);
    }
    assert_eq!(reads.iter().filter(|read| **read == hand + offsets::base_part::primitive()).count(), 1);
    drop(reads);
    memory.reads.lock().unwrap().clear();
    let mut other_key = request(false);
    other_key.selection.locked = Some((PlayerKey { generation: key.generation + 1, ..key }, &["LeftHand"]));
    let scan = scan_motion(&memory, other_key).unwrap();
    assert!(!scan.samples[0].parts.contains_key("LeftHand"));
    assert!(!memory.reads.lock().unwrap().contains(&(hand + offsets::base_part::primitive())));

}

#[test]
fn full_requests_keep_unreadable_mesh_entries_and_the_original_read_failure_slots() {

    let memory = Memory::fixture();
    let mut next = request(true);
    Arc::make_mut(&mut next.players.players)[0]
        .part_addresses
        .extend((0..32).map(|index| (format!("@mesh_{index}"), 0x900000 + index * 0x100)));
    let scan = scan_motion(&memory, next).unwrap();
    assert!(scan.samples[0].rotations_requested);
    assert_eq!(scan.samples[0].parts.len(), 35);
    for index in 0..32 {
        assert_eq!(scan.samples[0].parts[&format!("@mesh_{index}")], PlayerPartMotion::default());
    }
    assert_eq!(scan.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));

}

#[test]
fn invalid_character_keeps_selected_failure_slots_without_reading_any_cached_parts() {

    let mut memory = Memory::fixture();
    memory.set(10 + offsets::player::model_instance(), 101usize);
    let mut next = request(false);
    next.selection.locked = Some((next.players.players[0].key, &["LeftHand", "LeftHand", "Head"]));
    let scan = scan_motion(&memory, next).unwrap();
    assert_eq!(scan.samples[0].parts.len(), 3);
    assert!(scan.samples[0].parts.values().all(|part| *part == PlayerPartMotion::default()));
    assert_eq!(scan.samples[0].position, None);
    assert_eq!(*memory.reads.lock().unwrap(), vec![10 + offsets::player::model_instance()]);

}

#[test]
fn aliases_at_one_address_keep_distinct_part_names_and_root_velocity() {

    let memory = Memory::fixture();
    let mut next = request(false);
    Arc::make_mut(&mut next.players.players)[0].part_addresses.insert("Head".to_string(), root);
    let scan = scan_motion(&memory, next).unwrap();
    assert_eq!(scan.samples[0].parts.len(), 2);
    assert_eq!(scan.samples[0].parts["Head"].position, scan.samples[0].parts["HumanoidRootPart"].position);
    assert_eq!(scan.samples[0].root_velocity, Some(Vec3::default()));
    assert_eq!(memory.reads.lock().unwrap().iter().filter(|read| **read == root + offsets::base_part::primitive()).count(), 4);

}
