use super::*;

fn player(address: usize, velocity: Option<Vec3>) -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: address, generation: 1 },
        character_address: address + 0x1000,
        name: format!("Player_{address}"),
        root_velocity: velocity,
        parts: HashMap::from([("Head".to_string(), Vec3 { x: 1.0, y: 2.0, z: 3.0 })]),
        part_addresses: HashMap::from([("Head".to_string(), address + 0x2000)]),
        part_sizes: HashMap::from([("Head".to_string(), Vec3 { x: 2.0, y: 3.0, z: 4.0 })]),
        part_rotations: HashMap::from([("Head".to_string(), Mat3::default())]),
        ..Default::default()
    }

}

#[test]
fn empty_and_uncorrected_rosters_borrow_the_original_payload() {

    let resolver = VelocityResolver::default();
    let empty = resolver.resolved_players(&[]);
    assert!(matches!(empty, Cow::Borrowed(_)));
    let players = [player(1, None), player(2, Some(Vec3 { x: 12.0, ..Default::default() }))];
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Borrowed(_)));
    assert!(std::ptr::eq(result.as_ref(), players.as_slice()));
    assert_eq!(result.as_ref(), players.as_slice());

}

#[test]
fn stable_warm_history_stays_borrowed_without_changing_sampling() {

    let mut resolver = VelocityResolver::default();
    let players = [player(1, Some(Vec3 { x: 12.0, y: 2.0, z: -3.0 }))];
    for _ in 0..9 {

        resolver.sample(&players);
        let result = resolver.resolved_players(&players);
        assert!(matches!(result, Cow::Borrowed(_)));
        assert!(std::ptr::eq(result.as_ref(), players.as_slice()));
        assert_eq!(result.as_ref(), players.as_slice());

    }
    assert_eq!(resolver.samples[&players[0].key].len(), 5);

}

#[test]
fn one_correction_owns_an_isolated_roster_and_preserves_all_other_fields() {

    let mut resolver = VelocityResolver::default();
    let players = [
        player(1, None),
        player(2, Some(Vec3 { x: 200.0, y: 1.0, z: 2.0 })),
        player(3, Some(Vec3 { x: 20.0, ..Default::default() })),
    ];
    resolver.samples.insert(
        players[1].key,
        VecDeque::from([
            Vec3 { x: 9.0, y: 1.0, z: 2.0 },
            Vec3 { x: 10.0, y: 1.0, z: 2.0 },
            Vec3 { x: 11.0, y: 1.0, z: 2.0 },
        ]),
    );
    let original = players.clone();
    let mut expected = players.clone();
    expected[1].root_velocity = Some(Vec3 { x: 10.0, y: 1.0, z: 2.0 });
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Owned(_)));
    assert_eq!(result.as_ref(), expected.as_slice());
    assert_eq!(players, original);
    let mut owned = result.into_owned();
    owned[1].parts.clear();
    assert_eq!(players[1].parts, original[1].parts);

}

#[test]
fn all_corrections_after_the_first_are_applied_in_roster_order() {

    let mut resolver = VelocityResolver::default();
    let players = (0..6)
        .map(|index| player(index + 1, Some(Vec3 { x: 100.0, ..Default::default() })))
        .collect::<Vec<_>>();
    for (index, player) in players.iter().enumerate() {

        let value = (index + 1) as f32;
        resolver.samples.insert(player.key, VecDeque::from([Vec3 { x: value, ..Default::default() }; 3]));

    }
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Owned(_)));
    for (index, player) in result.iter().enumerate() {

        assert_eq!(player.key, players[index].key);
        assert_eq!(player.root_velocity.unwrap().x, (index + 1) as f32);
        assert_eq!(player.parts, players[index].parts);

    }

}

#[test]
fn signed_zero_correction_is_not_lost_to_float_equality() {

    let mut resolver = VelocityResolver::default();
    let players = [player(1, Some(Vec3 { x: -0.0, ..Default::default() }))];
    resolver.samples.insert(players[0].key, VecDeque::from([Vec3::default(); 3]));
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Owned(_)));
    assert_eq!(result[0].root_velocity.unwrap().x.to_bits(), 0.0_f32.to_bits());
    assert_eq!(players[0].root_velocity.unwrap().x.to_bits(), (-0.0_f32).to_bits());

}

#[test]
fn unchanged_nonfinite_velocity_bits_are_preserved_without_copying() {

    let resolver = VelocityResolver::default();
    let velocity = Vec3 {
        x: f32::from_bits(0x7FC00123),
        y: f32::INFINITY,
        z: f32::NEG_INFINITY,
    };
    let players = [player(1, Some(velocity))];
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Borrowed(_)));
    let result = result[0].root_velocity.unwrap();
    assert_eq!([result.x.to_bits(), result.y.to_bits(), result.z.to_bits()],
        [velocity.x.to_bits(), velocity.y.to_bits(), velocity.z.to_bits()]);

}

#[test]
fn a_missing_raw_velocity_does_not_resurrect_old_history() {

    let mut resolver = VelocityResolver::default();
    let players = [player(1, None)];
    resolver.samples.insert(players[0].key, VecDeque::from([Vec3 { x: 5.0, ..Default::default() }; 3]));
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Borrowed(_)));
    assert!(result[0].root_velocity.is_none());

}

#[test]
fn history_from_an_old_player_generation_is_not_reused() {

    let mut resolver = VelocityResolver::default();
    let mut previous = player(1, Some(Vec3 { x: 5.0, ..Default::default() }));
    for _ in 0..3 {
        resolver.sample(std::slice::from_ref(&previous));
    }
    previous.key.generation += 1;
    previous.root_velocity = Some(Vec3 { x: 200.0, ..Default::default() });
    let players = [previous];
    resolver.sample(&players);
    let result = resolver.resolved_players(&players);
    assert!(matches!(result, Cow::Borrowed(_)));
    assert_eq!(resolver.samples.len(), 1);
    assert_eq!(resolver.samples[&players[0].key].len(), 1);
    assert_eq!(result[0].root_velocity.unwrap().x, 200.0);

}
