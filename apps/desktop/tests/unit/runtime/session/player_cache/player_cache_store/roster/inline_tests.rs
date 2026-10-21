use super::*;

#[test]
fn rejects_nonfinite_roster_positions() {

    assert!(position_is_finite(crate::shared::shared_math::Vec3 {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    }));
    assert!(!position_is_finite(crate::shared::shared_math::Vec3 {
        x: f32::NAN,
        y: 2.0,
        z: 3.0,
    }));
    assert!(!position_is_finite(crate::shared::shared_math::Vec3 {
        x: 1.0,
        y: f32::INFINITY,
        z: 3.0,
    }));

}

#[test]
fn custom_team_keys_match_only_the_same_live_value() {

    let lobby = TeamKey::Number((-1.0_f64).to_bits());
    let red = TeamKey::Number(0.0_f64.to_bits());
    let blue = TeamKey::Number(1.0_f64.to_bits());

    assert_eq!(lobby, TeamKey::Number((-1.0_f64).to_bits()));
    assert_ne!(red, blue);
    assert_ne!(TeamKey::Text("1".to_string()), blue);
    assert_eq!(team_number_name(-1.0), "-1");
    assert!(!valid_team_number(-1.0));
    assert!(!valid_team_number(f64::NAN));
    assert!(!valid_team_number(0.25));

}

#[test]
fn bots_with_unknown_teams_fail_closed_only_in_team_modes() {

    let free_for_all = TeamIdentity::default();
    let red = TeamIdentity {
        key: Some(TeamKey::Number(0.0_f64.to_bits())),
        name: Some("0".to_string()),
    };
    let blue = TeamIdentity {
        key: Some(TeamKey::Number(1.0_f64.to_bits())),
        name: Some("1".to_string()),
    };

    assert!(!bot_is_teammate(&free_for_all, &TeamIdentity::default()));
    assert!(bot_is_teammate(&red, &TeamIdentity::default()));
    assert!(bot_is_teammate(&red, &red));
    assert!(!bot_is_teammate(&red, &blue));

}

#[test]
fn custom_team_members_set_runtime_alliance_without_replacing_native_team_data() {

    let mut settings = crate::settings::UniversalSettings::default();
    settings.custom_teams.push(crate::settings::UniversalCustomTeamSettings {
        id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
        name: "allies".to_string(),
        allied: true,
        members: vec![crate::settings::UniversalCustomTeamMemberSettings {
                user_id: Some(245),
                name: "Nova".to_string(),
                bot: false,
            }],
    });
    let mut player = PlayerData {
        user_id: Some(245),
        name: "renamed".to_string(),
        team_name: Some("Red".to_string()),
        teammate: false,
        ..Default::default()
    };

    apply_custom_team(&mut player, &settings);

    assert_eq!(player.team_name.as_deref(), Some("Red"));
    assert_eq!(
        player.control.custom_team_id.as_deref(),
        Some("abcdef12-3456-4789-abcd-ef1234567890")
    );
    assert_eq!(player.control.custom_team_name.as_deref(), Some("allies"));
    assert!(player.control.custom_ally);
    assert!(player.filtered_teammate());

}

#[test]
fn npc_paths_accept_game_workspace_dot_and_slash_forms() {

    assert_eq!(
        npc_path_parts("game.Workspace.Enemies/Boss"),
        vec!["Enemies", "Boss"]
    );
    assert_eq!(
        npc_path_parts("DataModel/Workspace/Enemies"),
        vec!["Enemies"]
    );
    assert!(npc_path_parts("Workspace").is_empty());

}

#[test]
fn custom_npc_marks_hostility_and_profile_identity() {

    let npc = UniversalNpcSettings {
        id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
        name: "Guards".to_string(),
        hostile: false,
        ..Default::default()
    };
    let mut player = PlayerData::default();

    mark_custom_npc(&mut player, &npc);

    assert!(player.teammate);
    assert!(!player.control.custom_npc_hostile);
    assert_eq!(player.control.custom_npc_name.as_deref(), Some("Guards"));

}
