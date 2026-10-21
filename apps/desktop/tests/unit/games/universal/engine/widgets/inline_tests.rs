use super::*;

fn player(address: usize, generation: u64, sequence: u64, health: f32, now_ms: u64) -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: address, generation },
        user_id: Some(address as u64),
        name: format!("name{address}"),
        display_name: format!("display{address}"),
        health,
        max_health: 100.0,
        updated_at_ms: now_ms,
        sequence,
        ..Default::default()
    }

}

#[test]
fn first_sample_and_generation_change_do_not_create_damage() {

    let mut state = WidgetState::default();
    state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
    assert!(state.events.is_empty());
    state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
    assert_eq!(state.events.len(), 1);
    state.observe(&[player(1, 2, 3, 40.0, 1020)], 1020);
    assert!(state.events.is_empty());

}

#[test]
fn damage_expires_and_stale_source_clears() {

    let mut state = WidgetState::default();
    state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
    state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
    state.observe(&[player(1, 1, 3, 80.0, 1400)], 1400);
    assert_eq!(state.events.len(), 1);
    state.observe(&[player(1, 1, 4, 80.0, 1660)], 1660);
    assert!(state.events.is_empty());
    state.observe(&[player(1, 1, 4, 80.0, 1660)], 2000);
    assert!(state.health.is_empty());

}

#[test]
fn disappeared_players_lose_damage_events() {

    let mut state = WidgetState::default();
    state.observe(&[player(1, 1, 1, 100.0, 1000)], 1000);
    state.observe(&[player(1, 1, 2, 80.0, 1010)], 1010);
    state.observe(&[player(2, 1, 3, 100.0, 1020)], 1020);
    assert!(state.events.is_empty());
    assert!(!state.health.contains_key(&PlayerKey {
        player_address: 1,
        generation: 1,
    }));

}

#[test]
fn target_priority_is_track_then_spectate_then_combat() {

    let players = [player(1, 1, 1, 90.0, 1000), player(2, 1, 1, 80.0, 1000)];
    let context = WidgetContext {
        tracked: Some("1"),
        spectated: Some("2"),
        hide_identity: true,
    };
    assert_eq!(
        choose_target(&players, context, Some(players[1].key))
            .unwrap()
            .key,
        players[0].key
    );
    let context = WidgetContext { tracked: Some("missing"), ..context };
    assert_eq!(
        choose_target(&players, context, Some(players[0].key))
            .unwrap()
            .key,
        players[1].key
    );

}

#[test]
fn address_selector_does_not_follow_a_reused_player_instance() {

    let mut old = player(10, 2, 1, 90.0, 1000);
    old.user_id = None;
    old.character_address = 20;
    let mut replacement = player(10, 3, 2, 90.0, 1010);
    replacement.user_id = None;
    replacement.character_address = 30;

    assert!(matches_selector(&old, "addr:10:20"));
    assert!(!matches_selector(&replacement, "addr:10:20"));
    assert!(matches_selector(&replacement, "addr:10:30"));

}

#[test]
fn hud_masks_identity_when_privacy_is_enabled() {

    let mut frame = RenderFrame::default();
    let mut player = player(1, 1, 1, 80.0, 1000);
    player.distance = Some(25.0);
    let bounds = WindowBounds { width: 800, height: 600, ..Default::default() };
    draw_hud(&mut frame, &player, true, bounds);
    let labels = frame.commands.iter().filter_map(|command| match command {

        DrawCommand::TextLine { segments, .. } => Some(segments[0].text.as_str()),
        _ => None,

    });
    let labels = labels.collect::<Vec<_>>();
    assert!(labels.contains(&"Player"));
    assert!(!labels.iter().any(|label| label.contains("display1")));

}
