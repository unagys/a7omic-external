use super::*;

fn local() -> PlayerSnapshot {

    PlayerSnapshot {
        key: crate::services::players::PlayerKey { player_address: 0x10000, generation: 1 },
        character_address: 0x20000,
        team_name: Some("Survivors".into()),
        position: Some(crate::shared::shared_math::Vec3::default()),
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        updated_at_ms: 1_000,
        state_updated_at_ms: 1_000,
        ..Default::default()
    }

}

#[test]
fn silent_input_rejects_incomplete_character_state() {

    let original = local();
    assert_eq!(input_error(Some(&original), 1_000), None);
    for case in 0..5 {

        let mut player = original.clone();
        match case {

            0 => player.life_state = PlayerLifeState::Unknown,
            1 => player.max_health = 0.0,
            2 => player.max_health = f32::NAN,
            3 => player.key.player_address = 0,
            _ => player.key.generation = 0,

        }
        assert!(
            input_error(Some(&player), 1_000).is_some(),
            "ineligible local case {case} still permits silent input"
        );

    }

}

#[test]
fn silent_input_keeps_killer_unknown_state_and_rejects_stale_state() {

    let mut player = local();
    player.team_name = Some("Killer".into());
    player.life_state = PlayerLifeState::Unknown;
    assert_eq!(input_error(Some(&player), 1_000), None);
    player.updated_at_ms = 1_200;
    assert!(
        input_error(Some(&player), 1_000).is_some(),
        "a future sample is not current input evidence"
    );
    player.updated_at_ms = 1_000;
    player.state_updated_at_ms = 0;
    assert!(
        input_error(Some(&player), 1_000).is_some(),
        "fresh motion cannot renew stale action state"
    );

}

#[test]
fn spear_passive_remains_readable_while_idle_but_never_reuses_stale_state() {

    let mut player = local();
    player.control.weapon_aiming = Some(false);
    player.control.spear_passive = Some(true);
    assert_eq!(passive(Some(&player), 1_000), Some(true));
    player.control.spear_passive = Some(false);
    assert_eq!(passive(Some(&player), 1_000), Some(false));
    player.control.spear_passive = None;
    assert_eq!(passive(Some(&player), 1_000), None);
    player.control.spear_passive = Some(true);
    player.state_updated_at_ms = 0;
    assert_eq!(passive(Some(&player), 1_000), None);
    player.state_updated_at_ms = 1_000;
    player.character_address = 0;
    assert_eq!(passive(Some(&player), 1_000), None);

}
