use serde::Serialize;
use tauri::Emitter;

use super::*;
use crate::settings::{
    UniversalCustomTeamMemberSettings, UniversalCustomTeamSettings, normalize_custom_team_text,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2CustomTeamMemberDto {
    user_id: Option<u64>,
    name: String,
    bot: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2CustomTeamDto {
    id: String,
    name: String,
    allied: bool,
    members: Vec<V2CustomTeamMemberDto>,
}

#[tauri::command]
pub(crate) fn get_v2_custom_teams(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<Vec<V2CustomTeamDto>, String> {
    auth.require_active()?;

    Ok(custom_team_dtos(&state.snapshot().settings))
}

#[tauri::command]
pub(crate) fn save_v2_custom_team(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    team_id: Option<String>,
    name: String,
    allied: bool,
) -> Result<V2CustomTeamDto, String> {
    auth.require_active()?;
    let team = save_custom_team_settings(
        state.inner(),
        team_id.as_deref(),
        name,
        allied,
        AppSettings::save,
    )?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;

    Ok(team)
}

#[tauri::command]
pub(crate) fn delete_v2_custom_team(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    team_id: String,
) -> Result<Vec<V2CustomTeamDto>, String> {
    auth.require_active()?;
    let team_id = normalize_custom_team_uuid(&team_id)?;
    let teams = delete_custom_team_settings(state.inner(), &team_id, AppSettings::save)?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;

    Ok(teams)
}

#[tauri::command]
pub(crate) fn set_v2_custom_team_member(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
    team_id: String,
    player: V2PlayerSelectorDto,
    enabled: bool,
) -> Result<Vec<V2CustomTeamDto>, String> {
    auth.require_active()?;
    let team_id = normalize_custom_team_uuid(&team_id)?;
    require_custom_team_target(&state.snapshot(), &player.target_generation)?;
    let member = resolve_custom_team_member(&runtime.home_snapshot()?, &player)?;
    let verified = resolve_custom_team_member(&runtime.home_snapshot()?, &player)?;
    if member != verified {
        return Err("selected player changed; refresh the player list".to_string());
    }
    let teams = set_custom_team_member_settings(
        state.inner(),
        &player.target_generation,
        &team_id,
        member,
        enabled,
        AppSettings::save,
    )?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;

    Ok(teams)
}

pub(super) fn custom_team_dtos(settings: &AppSettings) -> Vec<V2CustomTeamDto> {
    settings
        .universal
        .custom_teams
        .iter()
        .map(Into::into)
        .collect()
}

fn save_custom_team_settings(
    state: &SharedState,
    team_id: Option<&str>,
    name: String,
    allied: bool,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<V2CustomTeamDto, String> {
    let team_id = team_id.map(normalize_custom_team_uuid).transpose()?;
    let name = normalize_custom_team_text(&name, 32, "team name")?;
    state
        .commit_settings_with(
            None,
            |current| {
                let mut next = current.settings.clone();
                let team = match team_id.as_deref() {
                    Some(team_id) => next
                        .universal
                        .custom_teams
                        .iter_mut()
                        .find(|team| team.id == team_id)
                        .ok_or_else(|| "custom team no longer exists".to_string())?,
                    None => {
                        if next.universal.custom_teams.len() >= 16 {
                            return Err(
                                "Universal custom teams are limited to 16 entries".to_string()
                            );
                        }
                        next.universal
                            .custom_teams
                            .push(UniversalCustomTeamSettings {
                                id: uuid::Uuid::new_v4().hyphenated().to_string(),
                                name: name.clone(),
                                allied,
                                members: Vec::new(),
                            });
                        next.universal
                            .custom_teams
                            .last_mut()
                            .ok_or_else(|| "custom team could not be created".to_string())?
                    }
                };
                team.name = name.clone();
                team.allied = allied;
                let dto = V2CustomTeamDto::from(&*team);
                next.universal.validate_custom_teams()?;

                Ok((next, dto))
            },
            save,
        )
        .map(|(_, team)| team)
        .map_err(|error| error.to_string())
}

fn delete_custom_team_settings(
    state: &SharedState,
    team_id: &str,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<Vec<V2CustomTeamDto>, String> {
    state
        .commit_settings_with(
            None,
            |current| {
                let mut next = current.settings.clone();
                let before = next.universal.custom_teams.len();
                next.universal
                    .custom_teams
                    .retain(|team| team.id != team_id);
                if next.universal.custom_teams.len() == before {
                    return Err("custom team no longer exists".to_string());
                }
                let teams = custom_team_dtos(&next);

                Ok((next, teams))
            },
            save,
        )
        .map(|(_, teams)| teams)
        .map_err(|error| error.to_string())
}

fn set_custom_team_member_settings(
    state: &SharedState,
    target_generation: &str,
    team_id: &str,
    member: UniversalCustomTeamMemberSettings,
    enabled: bool,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<Vec<V2CustomTeamDto>, String> {
    state
        .commit_settings_with(
            None,
            |current| {
                require_custom_team_target(current, target_generation)?;
                let mut next = current.settings.clone();
                if !next
                    .universal
                    .custom_teams
                    .iter()
                    .any(|team| team.id == team_id)
                {
                    return Err("custom team no longer exists".to_string());
                }
                for team in &mut next.universal.custom_teams {
                    team.members
                        .retain(|current| !same_custom_team_member(current, &member));
                }
                if enabled {
                    let team = next
                        .universal
                        .custom_teams
                        .iter_mut()
                        .find(|team| team.id == team_id)
                        .ok_or_else(|| "custom team no longer exists".to_string())?;
                    if team.members.len() >= 64 {
                        return Err("A Universal custom team is limited to 64 members".to_string());
                    }
                    team.members.push(member);
                }
                next.universal.validate_custom_teams()?;
                let teams = custom_team_dtos(&next);

                Ok((next, teams))
            },
            save,
        )
        .map(|(_, teams)| teams)
        .map_err(|error| error.to_string())
}

fn resolve_custom_team_member(
    runtime: &HomeSnapshot,
    selector: &V2PlayerSelectorDto,
) -> Result<UniversalCustomTeamMemberSettings, String> {
    let name = normalize_custom_team_text(&selector.name, 64, "member name")?;
    let generation = selector
        .player_generation
        .parse::<u64>()
        .map_err(|_| "player generation is invalid".to_string())?;
    let player = runtime
        .player_roster
        .players
        .iter()
        .find(|player| {
            player.key.generation == generation
                && player.name == name
                && match selector.user_id {
                    Some(user_id) => player.user_id == Some(user_id),
                    None => player.user_id.is_none() && player.bot,
                }
        })
        .ok_or_else(|| "selected player changed; refresh the player list".to_string())?;

    Ok(UniversalCustomTeamMemberSettings {
        user_id: player.user_id,
        name: player.name.clone(),
        bot: player.bot,
    })
}

fn require_custom_team_target(
    state: &crate::state::AppStateDto,
    target_generation: &str,
) -> Result<(), String> {
    if target_generation.is_empty()
        || target_generation.len() > 64
        || state.target_generation.as_deref() != Some(target_generation)
    {
        return Err("target session changed; refresh the player list".to_string());
    }
    if !state
        .selected_game
        .is_some_and(GameProfile::uses_universal_runtime)
    {
        return Err("select Universal before editing custom teams".to_string());
    }

    Ok(())
}

fn normalize_custom_team_uuid(value: &str) -> Result<String, String> {
    uuid::Uuid::parse_str(value.trim())
        .map(|value| value.hyphenated().to_string())
        .map_err(|_| "custom team ID is invalid".to_string())
}

fn same_custom_team_member(
    left: &UniversalCustomTeamMemberSettings,
    right: &UniversalCustomTeamMemberSettings,
) -> bool {
    match (left.user_id, right.user_id) {
        (Some(left), Some(right)) => left == right,
        (None, None) => {
            left.bot && right.bot && left.name.eq_ignore_ascii_case(right.name.as_str())
        }
        _ => false,
    }
}

impl From<&UniversalCustomTeamSettings> for V2CustomTeamDto {
    fn from(value: &UniversalCustomTeamSettings) -> Self {
        Self {
            id: value.id.clone(),
            name: value.name.clone(),
            allied: value.allied,
            members: value.members.iter().map(Into::into).collect(),
        }
    }
}

impl From<&UniversalCustomTeamMemberSettings> for V2CustomTeamMemberDto {
    fn from(value: &UniversalCustomTeamMemberSettings) -> Self {
        Self {
            user_id: value.user_id,
            name: value.name.clone(),
            bot: value.bot,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::services::players::{
        PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };

    fn state() -> SharedState {
        let state = SharedState::with_settings(AppSettings::default());
        state.update(|current| {
            current.selected_game = Some(GameProfile::Universal);
            current.target_generation = Some("test-session".to_string());
        });
        state
    }

    fn member() -> UniversalCustomTeamMemberSettings {
        UniversalCustomTeamMemberSettings {
            user_id: Some(245),
            name: "Nova".to_string(),
            bot: false,
        }
    }

    #[test]
    fn team_create_move_and_delete_are_atomic() {
        let state = state();
        let first =
            save_custom_team_settings(&state, None, "  allies  ".to_string(), true, |settings| {
                settings.validate_for_persistence()
            })
            .unwrap();
        let second =
            save_custom_team_settings(&state, None, "enemies".to_string(), false, |settings| {
                settings.validate_for_persistence()
            })
            .unwrap();

        let teams = set_custom_team_member_settings(
            &state,
            "test-session",
            &first.id,
            member(),
            true,
            |settings| settings.validate_for_persistence(),
        )
        .unwrap();
        assert_eq!(teams[0].members.len(), 1);

        let moved = set_custom_team_member_settings(
            &state,
            "test-session",
            &second.id,
            member(),
            true,
            |settings| settings.validate_for_persistence(),
        )
        .unwrap();
        assert!(
            moved
                .iter()
                .find(|team| team.id == first.id)
                .unwrap()
                .members
                .is_empty()
        );
        assert_eq!(
            moved
                .iter()
                .find(|team| team.id == second.id)
                .unwrap()
                .members
                .len(),
            1
        );

        let remaining = delete_custom_team_settings(&state, &first.id, |settings| {
            settings.validate_for_persistence()
        })
        .unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, second.id);
    }

    #[test]
    fn failed_team_save_keeps_settings_and_revision_unchanged() {
        let state = state();
        let before = state.snapshot();
        let result = save_custom_team_settings(&state, None, "allies".to_string(), true, |_| {
            Err("injected save failure".to_string())
        });

        assert_eq!(result.unwrap_err(), "injected save failure");
        let after = state.snapshot();
        assert_eq!(after.settings, before.settings);
        assert_eq!(after.settings_revision, before.settings_revision);
    }

    #[test]
    fn player_resolution_requires_the_current_identity_and_generation() {
        let player = PlayerSnapshot {
            key: PlayerKey {
                player_address: 55,
                generation: 8,
            },
            user_id: Some(245),
            name: "Nova".to_string(),
            ..Default::default()
        };
        let runtime = HomeSnapshot {
            universe_id: None,
            place_id: Some(1818),
            job_id: None,
            server_region: None,
            session_started_at_ms: 1,
            session_elapsed_ms: 1,
            user_id: Some(1),
            name: "local".to_string(),
            display_name: "Local".to_string(),
            player_count: 2,
            ping_ms: None,
            local_player: None,
            player_roster: PlayerRosterSnapshot {
                sequence: 8,
                updated_at_ms: 1,
                status: PlayerRosterStatus::Ready,
                error: None,
                players: Arc::from([player]),
            },
            player_actions: HomePlayerActions::default(),
        };
        let selected = V2PlayerSelectorDto {
            user_id: Some(245),
            name: "Nova".to_string(),
            player_generation: "8".to_string(),
            target_generation: "test-session".to_string(),
        };

        assert_eq!(
            resolve_custom_team_member(&runtime, &selected),
            Ok(member())
        );
        let stale = V2PlayerSelectorDto {
            player_generation: "7".to_string(),
            ..selected
        };
        assert!(resolve_custom_team_member(&runtime, &stale).is_err());
    }
}
