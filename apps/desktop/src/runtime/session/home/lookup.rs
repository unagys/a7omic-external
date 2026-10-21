use super::*;
use crate::services::players::PlayerSnapshot;

pub(super) fn player_key(user_id: Option<u64>, name: &str) -> String {

    user_id.map_or_else(|| name.to_string(), |value| value.to_string())

}

pub(super) fn player_action_key(
    user_id: Option<u64>,
    name: &str,
    address: Option<usize>,
    character: Option<usize>,
) -> String {

    user_id.map_or_else(
        || match (address, character) {

            (Some(address), Some(character)) => format!("addr:{address}:{character}"),
            _ => name.to_string(),

        },
        |id| id.to_string(),
    )

}

pub(super) fn matching_bot<'a>(
    players: &'a [PlayerSnapshot],
    selector: &HomePlayerSelector,
) -> Result<Option<&'a PlayerSnapshot>, String> {

    if selector.user_id.is_some() || selector.bot == Some(false) {
        return Ok(None);
    }
    if selector.player_address.is_none() {

        let bot_exists = players.iter().any(|player| player.bot && player.name.eq_ignore_ascii_case(&selector.name));
        if selector.bot == Some(true) || bot_exists {
            return Err("training bot identity is missing; refresh the player list".to_string());
        }
        return Ok(None);

    }
    let mut matches = players.iter().filter(|player| {
        player.bot
            && player.name.eq_ignore_ascii_case(&selector.name)
            && selector.player_address.is_none_or(|address| player.key.player_address == address)
    });
    let bot = matches.next();
    if bot.is_some() && matches.next().is_some() {
        return Err("multiple training bots match; refresh the player list".to_string());
    }
    if bot.is_none() && selector.bot == Some(true) {
        return Err("training bot is no longer active".to_string());
    }
    Ok(bot)

}

pub(super) fn has_active_player_key(players: &[HomeServerPlayer], key: &str, generation: Option<&str>) -> bool {

    if let Some((address, character)) = key.strip_prefix("addr:").and_then(|key| key.split_once(':')) {
        return players.iter().any(|player| {
            player.user_id.is_none()
                && player.player_address.as_deref() == Some(address)
                && player.character_address.as_deref() == Some(character)
                && player.player_generation.as_deref() == generation
        });
    }

    // ids use canonical decimal keys, while name keys can also be numeric.
    let numeric_key = key.parse::<u64>().ok().filter(|_| {
        key == "0"
            || (key.as_bytes().first().is_some_and(|first| (b'1'..=b'9').contains(first))
                && key.bytes().all(|byte| byte.is_ascii_digit()))
    });

    players.iter().any(|player| {
        player.player_generation.as_deref() == generation
            && ((numeric_key.is_some() && player.user_id == numeric_key)
                || (player.user_id.is_none() && player.name.as_str() == key))
    })

}

pub(super) fn active_player_is_live(
    process: &dyn ProcessIo,
    players_address: usize,
    players: &[HomeServerPlayer],
    key: &str,
    generation: Option<&str>,
    identity: Option<(usize, usize)>,
) -> bool {

    let Some((player_address, character_address)) = identity else {
        return false;
    };
    let listed = players.iter().any(|player| {
        player.player_address.as_deref().and_then(|address| address.parse::<usize>().ok()) == Some(player_address)
            && player.character_address.as_deref().and_then(|address| address.parse::<usize>().ok())
                == Some(character_address)
            && has_active_player_key(std::slice::from_ref(player), key, generation)
    });
    if !listed {
        return false;
    }

    let instance = Instance::new(process, player_address);
    let parent_matches = instance.parent().ok().flatten().is_some_and(|parent| parent.address == players_address);
    let character_matches =
        instance.model().ok().flatten().is_some_and(|character| character.address == character_address);
    parent_matches && character_matches

}

pub(super) fn humanoid(
    process: &TargetProcess,
    player: usize,
    expected_character: Option<usize>,
) -> Result<usize, String> {

    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    if expected_character.is_some_and(|expected| expected != character.address) {
        return Err("player character changed; refresh the player list".to_string());
    }
    character
        .find_class("Humanoid")
        .map_err(string_error)?
        .map(|instance| instance.address)
        .ok_or_else(|| "player humanoid is unavailable".to_string())

}

pub(super) fn root_primitive(
    process: &TargetProcess,
    player: usize,
    expected_character: Option<usize>,
    expected_root: Option<usize>,
) -> Result<usize, String> {

    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    if expected_character.is_some_and(|expected| expected != character.address) {
        return Err("player character changed; refresh the player list".to_string());
    }
    let root = character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
        .ok_or_else(|| "player root part is unavailable".to_string())?;
    if expected_root.is_some_and(|expected| expected != root.address) {
        return Err("player root changed; refresh the player list".to_string());
    }
    root.primitive()
        .map_err(string_error)?
        .ok_or_else(|| "player root primitive is unavailable".to_string())

}

pub(super) fn current_camera(process: &TargetProcess, workspace: usize) -> Result<usize, String> {

    process
        .read::<usize>(workspace + offsets::workspace::current_camera())
        .map_err(string_error)
        .and_then(|camera| {

            (camera != 0)
                .then_some(camera)
                .ok_or_else(|| "current camera is unavailable".to_string())

        })

}
