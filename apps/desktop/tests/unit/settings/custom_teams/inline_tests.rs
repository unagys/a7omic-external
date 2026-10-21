use super::*;

fn team() -> UniversalCustomTeamSettings {

    UniversalCustomTeamSettings {
        id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
        name: "allies".to_string(),
        allied: true,
        members: vec![
            UniversalCustomTeamMemberSettings {
                user_id: Some(245),
                name: "Nova".to_string(),
                bot: false,
            },
            UniversalCustomTeamMemberSettings {
                user_id: None,
                name: "Guard".to_string(),
                bot: true,
            },
        ],
    }

}

#[test]
fn matching_prefers_user_ids_and_uses_names_only_for_bots() {

    let mut settings = UniversalSettings::default();
    settings.custom_teams.push(team());

    assert_eq!(
        settings
            .custom_team_for(Some(245), "renamed", false)
            .map(|team| team.name.as_str()),
        Some("allies")
    );
    assert_eq!(
        settings
            .custom_team_for(None, "guard", true)
            .map(|team| team.name.as_str()),
        Some("allies")
    );
    settings.custom_teams[0].members[1].name = "Ångström".to_string();
    assert_eq!(
        settings
            .custom_team_for(None, "ångström", true)
            .map(|team| team.name.as_str()),
        Some("allies")
    );
    assert!(settings.custom_team_for(None, "Nova", false).is_none());

}

#[test]
fn validation_rejects_duplicate_members_across_teams() {

    let mut settings = UniversalSettings::default();
    let first = team();
    let mut second = team();
    second.id = "12345678-1234-4789-abcd-ef1234567890".to_string();
    second.name = "enemies".to_string();
    second.members.truncate(1);
    settings.custom_teams = vec![first, second];

    assert!(settings.validate_custom_teams().is_err());

}
