use super::*;

#[test]
fn chams_needs_through_walls_and_at_least_one_layer() {

    let mut settings = UniversalEspSettings { chams_enabled: true, ..Default::default() };

    settings.chams_through_walls = false;
    assert!(!chams_layers_enabled(&settings));

    settings.chams_through_walls = true;
    settings.chams_fill = false;
    settings.chams_outline = false;
    assert!(!chams_layers_enabled(&settings));

    settings.chams_outline = true;
    assert!(chams_layers_enabled(&settings));

}

#[test]
fn hypershot_profile_actor_reaches_exact_scene_with_bot_and_team_filters_off() {

    let mut player = PlayerData {
        health: 100.0,
        distance: 10.0,
        teammate: true,
        bot: true,
        ..Default::default()
    };
    player.control.profile_actor = true;
    let settings = UniversalEspSettings {
        enabled: true,
        enemy_esp: true,
        team_esp: false,
        render_bots: false,
        max_distance: 1_000.0,
        ..Default::default()
    };

    assert!(eligible(&&player, &settings));

}
