use super::*;
use crate::services::players::PlayerKey;

#[test]
fn player_keys_prefer_stable_user_ids() {

    assert_eq!(player_key(Some(245), "nova"), "245");
    assert_eq!(player_key(None, "bot"), "bot");
    assert_eq!(player_action_key(Some(245), "nova", Some(10), Some(20)), "245");
    assert_eq!(player_action_key(None, "bot", Some(10), Some(20)), "addr:10:20");

}

#[test]
fn active_player_keys_match_ids_and_name_fallbacks() {

    let players = [
        home_server_player(&PlayerSnapshot {
            user_id: Some(245),
            name: "nova".to_string(),
            ..Default::default()
        }),
        home_server_player(&PlayerSnapshot { name: "bot".to_string(), ..Default::default() }),
    ];

    assert!(has_active_player_key(&players, "245", Some("0:0")));
    assert!(has_active_player_key(&players, "bot", Some("0:0")));
    assert!(!has_active_player_key(&players, "nova", Some("0:0")));
    assert!(!has_active_player_key(&players, "unknown", Some("0:0")));
    assert!(!has_active_player_key(&players, "0245", Some("0:0")));

    let numeric_name = home_server_player(&PlayerSnapshot { name: "0245".to_string(), ..Default::default() });
    assert!(has_active_player_key(std::slice::from_ref(&numeric_name), "0245", Some("0:0")));

    let addressed_bot = home_server_player(&PlayerSnapshot {
        key: PlayerKey { player_address: 10, generation: 2 },
        character_address: 20,
        bot: true,
        name: "bot".to_string(),
        ..Default::default()
    });
    assert!(has_active_player_key(std::slice::from_ref(&addressed_bot), "addr:10:20", Some("2:0")));
    assert!(!has_active_player_key(std::slice::from_ref(&addressed_bot), "addr:11:20", Some("2:0")));
    assert!(!has_active_player_key(std::slice::from_ref(&addressed_bot), "addr:10:30", Some("2:0")));

}

#[test]
fn duplicate_named_bots_require_an_exact_instance() {

    let bots = [10, 20].map(|address| PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 7 },
        bot: true,
        name: "Training Bot".to_string(),
        ..Default::default()
    });
    let mut selector = HomePlayerSelector {
        user_id: None,
        name: "Training Bot".to_string(),
        player_address: None,
        bot: None,
        player_generation: "7".to_string(),
        target_generation: "session".to_string(),
    };

    assert!(matching_bot(&bots, &selector).is_err());
    assert!(matching_bot(&bots[..1], &selector).is_err());
    selector.player_address = Some(20);
    selector.bot = Some(true);
    assert_eq!(matching_bot(&bots, &selector).unwrap().unwrap().key.player_address, 20);
    selector.player_address = Some(30);
    assert!(matching_bot(&bots, &selector).is_err());

}

#[test]
fn address_key_stays_stable_but_active_action_expires_after_generation_change() {

    let mut player = PlayerSnapshot {
        key: PlayerKey { player_address: 10, generation: 2 },
        character_address: 20,
        name: "actor".to_string(),
        ..Default::default()
    };
    let key = player_action_key(None, &player.name, Some(player.key.player_address), Some(player.character_address));

    assert!(has_active_player_key(&[home_server_player(&player)], &key, Some("2:0")));
    player.parts_generation = 3;
    assert!(!has_active_player_key(&[home_server_player(&player)], &key, Some("2:0")));
    assert!(has_active_player_key(&[home_server_player(&player)], &key, Some("2:3")));
    player.key.generation = 3;
    assert!(!has_active_player_key(&[home_server_player(&player)], &key, Some("2:3")));
    player.character_address = 30;
    assert!(!has_active_player_key(&[home_server_player(&player)], &key, Some("3:3")));

}

#[test]
fn home_players_keep_cached_runtime_details() {

    let player = PlayerSnapshot {
        key: PlayerKey { player_address: 10, generation: 2 },
        user_id: Some(5_192_667_011),
        name: "Wannnzzz4".to_string(),
        display_name: "wxnn".to_string(),
        teammate: true,
        health: 75.0,
        max_health: 100.0,
        distance: Some(18.6),
        ..Default::default()
    };

    let player = home_server_player(&player);

    assert_eq!(player.user_id, Some(5_192_667_011));
    assert_eq!(player.player_generation.as_deref(), Some("2:0"));
    assert_eq!(player.distance, Some(18.6));
    assert_eq!(player.health, Some(75.0));
    assert_eq!(player.max_health, Some(100.0));
    assert_eq!(player.life_state.as_deref(), Some("alive"));
    assert_eq!(player.teammate, Some(true));

}

#[test]
fn home_does_not_turn_missing_distance_into_a_number() {

    let player = PlayerSnapshot {
        name: "Player".to_string(),
        health: 75.0,
        distance: None,
        ..Default::default()
    };
    let cached = home_server_player(&player);

    assert_eq!(cached.distance, None);
    assert_eq!(cached.name, "Player");
    assert_eq!(cached.health, Some(75.0));

}
