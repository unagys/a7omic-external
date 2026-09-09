use super::*;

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
fn unavailable_runtime_is_not_reported_as_an_empty_roster() {
    let roster = player_roster_dto(None, Some("game is not attached".to_string()), Vec::new());

    assert_eq!(roster.status, "unavailable");
    assert_eq!(roster.error.as_deref(), Some("game is not attached"));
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
    assert!(!mods.jump_power_enabled);
    assert_eq!(mods.jump_power, 50.0);
    let value = serde_json::to_value(&mods).unwrap();
    assert!(value.get("jump").is_none());
    assert!(value.get("jump_mode").is_none());
}

#[test]
fn failed_save_keeps_home_settings_and_revision_unchanged() {
    let state = SharedState::with_settings(AppSettings::default());
    let before = state.snapshot();
    let result = update_home_mods(
        &state,
        PlayerModsPatch {
            walkspeed_enabled: Some(true),
            walkspeed: Some(64.0),
            ..Default::default()
        },
        |_| Err("injected save failure".to_string()),
    );

    assert_eq!(result.unwrap_err(), "injected save failure");
    let after = state.snapshot();
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.settings_revision, before.settings_revision);
}

#[test]
fn successful_save_commits_home_settings_once() {
    let state = SharedState::with_settings(AppSettings::default());
    let result = update_home_mods(
        &state,
        PlayerModsPatch {
            walkspeed_enabled: Some(true),
            walkspeed: Some(64.0),
            ..Default::default()
        },
        |settings| {
            assert!(settings.universal.player_mods.walkspeed.binding.enabled);
            Ok(())
        },
    )
    .unwrap();

    assert!(result.walkspeed_enabled);
    assert_eq!(state.snapshot().settings_revision, 1);
}
