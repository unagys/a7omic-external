use super::*;

#[test]
fn boot_readiness_only_requires_a_detected_target() {

    assert!(boot_ready(Some("version-ddf602d9cfe44005")));
    assert!(boot_ready(Some("version-c5aecda2245e4fae")));
    assert!(!boot_ready(None));

}

#[test]
fn player_actions_use_a_closed_command_set() {

    assert_eq!(
        parse_player_action("teleport"),
        Ok(HomePlayerAction::Teleport)
    );
    assert_eq!(
        parse_player_action("spectate"),
        Ok(HomePlayerAction::Spectate)
    );
    assert_eq!(parse_player_action("track"), Ok(HomePlayerAction::Track));
    assert!(parse_player_action("write_memory").is_err());

}

#[test]
fn home_mod_patch_maps_to_universal_bindings_and_values() {

    let mut settings = AppSettings::default();
    settings
        .universal
        .player_mods
        .apply(to_universal_mods_patch(PlayerModsPatch {
            walkspeed_enabled: Some(true),
            walkspeed: Some(64.0),
            fly_enabled: Some(false),
            fly_speed: Some(80.0),
            ..Default::default()
        }))
        .unwrap();

    let mods = get_home_player_mods(&settings, Some(GameProfile::Universal));
    assert!(mods.walkspeed_enabled);
    assert_eq!(mods.walkspeed, 64.0);
    assert!(!mods.fly_enabled);
    assert_eq!(mods.fly_speed, 80.0);
    assert_eq!(mods.jump_power, 50.0);

}
