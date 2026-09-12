use super::*;

const __max_custom_teams: usize = 16;
const __max_custom_team_members: usize = 64;
const __max_custom_team_members_total: usize = 256;

impl UniversalSettings {
    pub(crate) fn custom_team_for(
        &self,
        user_id: Option<u64>,
        name: &str,
        bot: bool,
    ) -> Option<&UniversalCustomTeamSettings> {
        self.custom_teams.iter().find(|team| {
            team.members
                .iter()
                .any(|member| custom_team_member_matches(member, user_id, name, bot))
        })
    }

    pub(crate) fn validate_custom_teams(&self) -> Result<(), String> {
        if self.custom_teams.len() > __max_custom_teams {
            return Err("Universal custom teams are limited to 16 entries".to_string());
        }
        let member_count = self
            .custom_teams
            .iter()
            .map(|team| team.members.len())
            .sum::<usize>();
        if member_count > __max_custom_team_members_total {
            return Err("Universal custom teams are limited to 256 members".to_string());
        }
        let mut ids = std::collections::HashSet::with_capacity(self.custom_teams.len());
        let mut names = std::collections::HashSet::with_capacity(self.custom_teams.len());
        let mut members = std::collections::HashSet::with_capacity(member_count);
        for team in &self.custom_teams {
            let id = uuid::Uuid::parse_str(&team.id)
                .map_err(|_| "Universal custom team ID is invalid".to_string())?
                .hyphenated()
                .to_string();
            if team.id != id || !ids.insert(id) {
                return Err("Universal custom team IDs must be unique canonical UUIDs".to_string());
            }
            let name = normalize_custom_team_text(&team.name, 32, "team name")?;
            if name != team.name || !names.insert(custom_team_name_key(&name)) {
                return Err("Universal custom team names must be unique".to_string());
            }
            if team.members.len() > __max_custom_team_members {
                return Err("A Universal custom team is limited to 64 members".to_string());
            }
            for member in &team.members {
                let name = normalize_custom_team_text(&member.name, 64, "member name")?;
                if name != member.name {
                    return Err("Universal custom team member name is invalid".to_string());
                }
                let key = if member.bot {
                    if member.user_id.is_some() {
                        return Err("Universal custom team bots cannot have a User ID".to_string());
                    }
                    format!("bot:{}", custom_team_name_key(&name))
                } else {
                    let user_id = member.user_id.filter(|value| *value != 0).ok_or_else(|| {
                        "Universal custom team players require a User ID".to_string()
                    })?;
                    format!("user:{user_id}")
                };
                if !members.insert(key) {
                    return Err(
                        "A Universal custom team member can belong to only one team".to_string()
                    );
                }
            }
        }

        Ok(())
    }
}

pub(crate) fn normalize_custom_team_text(
    value: &str,
    maximum: usize,
    label: &str,
) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > maximum || value.chars().any(char::is_control) {
        return Err(format!(
            "Universal custom {label} must contain 1 to {maximum} visible characters"
        ));
    }

    Ok(value.to_string())
}

fn custom_team_member_matches(
    member: &UniversalCustomTeamMemberSettings,
    user_id: Option<u64>,
    name: &str,
    bot: bool,
) -> bool {
    if member.bot != bot {
        return false;
    }
    if bot {
        return member.user_id.is_none()
            && custom_team_name_key(&member.name) == custom_team_name_key(name);
    }

    member.user_id.is_some() && member.user_id == user_id
}

fn custom_team_name_key(value: &str) -> String {
    value.to_lowercase()
}

#[cfg(test)]
mod tests {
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
}
