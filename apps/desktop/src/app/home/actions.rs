use super::*;

#[tauri::command]
pub(crate) fn set_v2_player_action(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    action: String,
    player: V2PlayerSelectorDto,
    enabled: bool,
) -> Result<V2PlayerActionsDto, String> {

    auth.require_active()?;

    let name = player.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err("player name is invalid".to_string());
    }

    let player_address = player
        .player_address
        .as_deref()
        .map(str::parse::<usize>)
        .transpose()
        .map_err(|_| "player address is invalid".to_string())?;
    if player_address == Some(0) {
        return Err("player address is invalid".to_string());
    }

    let action = parse_player_action(&action)?;
    runtime
        .set_home_player_action(
            action,
            HomePlayerSelector {
                user_id: player.user_id,
                name: name.to_string(),
                player_address,
                bot: player.bot,
                player_generation: player.player_generation,
                target_generation: player.target_generation,
            },
            enabled,
        )
        .map(Into::into)

}

pub(super) fn parse_player_action(value: &str) -> Result<HomePlayerAction, String> {

    match value {

        "teleport" => Ok(HomePlayerAction::Teleport),
        "spectate" => Ok(HomePlayerAction::Spectate),
        "track" => Ok(HomePlayerAction::Track),
        _ => Err("player action is invalid".to_string()),

    }

}
