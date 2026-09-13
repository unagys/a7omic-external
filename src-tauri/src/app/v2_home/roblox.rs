use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::runtime::session::HomeSnapshot;
use crate::services::players::PlayerLifeState;
use crate::shared::avatar_cache;

#[derive(Serialize)]
pub(super) struct V2PlayerDto {
    user_id: u64,
    name: String,
    display_name: String,
    avatar_url: Option<String>,
    created_at: Option<String>,
    friends: Option<u32>,
    friends_joined: Option<usize>,
    friends_online: Option<usize>,
}

#[derive(Serialize)]
pub(super) struct V2ServerPlayerDto {
    player_generation: Option<String>,
    user_id: Option<u64>,
    name: String,
    display_name: String,
    avatar_url: Option<String>,
    health: Option<f32>,
    max_health: Option<f32>,
    distance: Option<f32>,
    team_name: Option<String>,
    teammate: bool,
    friend: bool,
    priority: bool,
    ignored: bool,
    custom_team_id: Option<String>,
    custom_team_name: Option<String>,
    custom_ally: bool,
    life_state: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2PublicServerDto {
    id: String,
    playing: u32,
    max_players: u32,
    fps: Option<f32>,
    ping_ms: Option<u32>,
    current: bool,
    joinable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2ServerListDto {
    target_generation: String,
    place_id: String,
    current_job_id: Option<String>,
    previous_page_cursor: Option<String>,
    next_page_cursor: Option<String>,
    servers: Vec<V2PublicServerDto>,
}

#[derive(Deserialize)]
struct RobloxGamesResponse {
    data: Vec<RobloxGame>,
}

#[derive(Deserialize)]
struct RobloxGame {
    name: String,
    #[serde(rename = "maxPlayers")]
    max_players: u32,
}

#[derive(Deserialize)]
struct RobloxThumbnailsResponse {
    data: Vec<RobloxThumbnail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxThumbnail {
    image_url: String,
    #[serde(default)]
    target_id: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxUser {
    created: String,
}

#[derive(Deserialize)]
struct RobloxFriends {
    count: u32,
}

#[derive(Deserialize)]
struct RobloxFriendsResponse {
    data: Vec<RobloxFriend>,
}

#[derive(Deserialize)]
struct RobloxFriend {
    id: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RobloxPresenceRequest {
    user_ids: Vec<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxPresenceResponse {
    user_presences: Vec<RobloxPresence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxPresence {
    user_presence_type: u8,
    universe_id: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxServersResponse {
    previous_page_cursor: Option<String>,
    next_page_cursor: Option<String>,
    data: Vec<RobloxServer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxServer {
    id: String,
    max_players: u32,
    playing: u32,
    #[serde(default)]
    fps: Option<f32>,
    #[serde(default)]
    ping: Option<u32>,
}

pub(super) async fn game_details(
    client: &reqwest::Client,
    universe_id: Option<u64>,
    fallback_name: Option<String>,
) -> (Option<String>, Option<String>, Option<u32>) {
    let Some(universe_id) = universe_id else {
        return (fallback_name, None, None);
    };
    let games_url = format!("https://games.roblox.com/v1/games?universeIds={universe_id}");
    let thumbnails_url = format!(
        "https://thumbnails.roblox.com/v1/games/icons?universeIds={universe_id}&returnPolicy=PlaceHolder&size=512x512&format=Png&isCircular=false"
    );
    let (game, thumbnail) = tokio::join!(
        response::<RobloxGamesResponse>(client, games_url),
        response::<RobloxThumbnailsResponse>(client, thumbnails_url),
    );
    let game = game.and_then(|value| value.data.into_iter().next());
    let server_capacity = game.as_ref().map(|game| game.max_players);
    let game_name = game.map(|game| game.name).or(fallback_name);
    let thumbnail_url = thumbnail
        .and_then(|value| value.data.into_iter().next())
        .map(|thumbnail| thumbnail.image_url);
    (game_name, thumbnail_url, server_capacity)
}

pub(super) async fn player_details(
    client: &reqwest::Client,
    runtime: Option<&HomeSnapshot>,
    universe_id: Option<u64>,
) -> Option<V2PlayerDto> {
    let runtime = runtime?;
    let user_id = runtime.user_id?;
    let (avatar, user, friends, friend_list) = tokio::join!(
        response::<RobloxThumbnailsResponse>(
            client,
            format!(
                "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"
            ),
        ),
        response::<RobloxUser>(
            client,
            format!("https://users.roblox.com/v1/users/{user_id}")
        ),
        response::<RobloxFriends>(
            client,
            format!("https://friends.roblox.com/v1/users/{user_id}/friends/count"),
        ),
        response::<RobloxFriendsResponse>(
            client,
            format!("https://friends.roblox.com/v1/users/{user_id}/friends?limit=200"),
        ),
    );
    let avatar_url = avatar
        .and_then(|value| value.data.into_iter().next())
        .map(|thumbnail| thumbnail.image_url);
    if let Some(url) = avatar_url.clone() {
        cache_avatar(client, user_id, url);
    }
    let created_at = user.map(|user| user.created);
    let friends = friends.map(|friends| friends.count);
    let friend_ids = friend_list
        .map(|friends| {
            friends
                .data
                .into_iter()
                .map(|friend| friend.id)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let presence = presence_details(client, friend_ids).await;
    let friends_online = presence.as_ref().map(|values| {
        values
            .iter()
            .filter(|value| value.user_presence_type > 0)
            .count()
    });
    let friends_joined = presence.as_ref().map(|values| {
        values
            .iter()
            .filter(|value| value.universe_id.is_some() && value.universe_id == universe_id)
            .count()
    });
    Some(V2PlayerDto {
        user_id,
        name: runtime.name.clone(),
        display_name: runtime.display_name.clone(),
        avatar_url,
        created_at,
        friends,
        friends_joined,
        friends_online,
    })
}

pub(super) async fn server_player_avatars(
    client: &reqwest::Client,
    runtime: Option<&HomeSnapshot>,
) -> HashMap<u64, String> {
    let Some(runtime) = runtime else {
        return HashMap::new();
    };
    let ids = runtime
        .player_roster
        .players
        .iter()
        .filter(|player| !player.bot)
        .filter_map(|player| player.user_id)
        .collect::<Vec<_>>();
    let mut avatars = HashMap::new();
    for chunk in ids.chunks(100) {
        let users = chunk
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={users}&size=150x150&format=Png&isCircular=false"
        );
        let Some(response) = response::<RobloxThumbnailsResponse>(client, url).await else {
            continue;
        };
        for thumbnail in response.data {
            if let Some(user_id) = thumbnail.target_id {
                cache_avatar(client, user_id, thumbnail.image_url.clone());
                avatars.insert(user_id, thumbnail.image_url);
            }
        }
    }
    avatars
}

pub(super) fn server_player_details(
    runtime: Option<&HomeSnapshot>,
    avatars: &HashMap<u64, String>,
) -> Vec<V2ServerPlayerDto> {
    let Some(runtime) = runtime else {
        return Vec::new();
    };
    runtime
        .player_roster
        .players
        .iter()
        .filter(|player| !player.bot)
        .map(|player| V2ServerPlayerDto {
            player_generation: (player.character_address != 0 && player.position.is_some())
                .then(|| player.key.generation.to_string()),
            user_id: player.user_id,
            name: player.name.clone(),
            display_name: player.display_name.clone(),
            avatar_url: player
                .user_id
                .and_then(|user_id| avatars.get(&user_id).cloned()),
            health: player.health.is_finite().then_some(player.health),
            max_health: player.max_health.is_finite().then_some(player.max_health),
            distance: player.distance.is_finite().then_some(player.distance),
            team_name: player.team_name.clone(),
            teammate: player.filtered_teammate(),
            friend: player.control.friend,
            priority: player.control.priority,
            ignored: player.control.ignored,
            custom_team_id: player.control.custom_team_id.clone(),
            custom_team_name: player.control.custom_team_name.clone(),
            custom_ally: player.control.custom_ally,
            life_state: life_state_label(player.life_state),
        })
        .collect()
}

pub(super) fn life_state_label(state: PlayerLifeState) -> &'static str {
    match state {
        PlayerLifeState::Alive => "alive",
        PlayerLifeState::Injured => "injured",
        PlayerLifeState::Downed => "downed",
        PlayerLifeState::Carried => "carried",
        PlayerLifeState::Hooked => "hooked",
        PlayerLifeState::Unknown => "unknown",
    }
}

pub(super) async fn public_servers(
    client: &reqwest::Client,
    target_generation: String,
    place_id: u64,
    current_job_id: Option<String>,
    cursor: Option<String>,
    sort_order: &'static str,
    exclude_full_games: bool,
) -> Result<V2ServerListDto, String> {
    let url = format!("https://games.roblox.com/v1/games/{place_id}/servers/Public");
    let exclude_full_games = exclude_full_games.to_string();
    let mut request = client.get(url).query(&[
        ("sortOrder", sort_order),
        ("excludeFullGames", exclude_full_games.as_str()),
        ("limit", "50"),
    ]);
    if let Some(cursor) = cursor.as_deref() {
        request = request.query(&[("cursor", cursor)]);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("Roblox server list request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("Roblox server list returned {status}"));
    }
    let response = response
        .json::<RobloxServersResponse>()
        .await
        .map_err(|error| format!("Roblox server list was invalid: {error}"))?;
    let servers = response
        .data
        .into_iter()
        .filter_map(|server| normalize_server(server, current_job_id.as_deref()))
        .collect();

    Ok(V2ServerListDto {
        target_generation,
        place_id: place_id.to_string(),
        current_job_id,
        previous_page_cursor: response.previous_page_cursor,
        next_page_cursor: response.next_page_cursor,
        servers,
    })
}

fn normalize_server(
    server: RobloxServer,
    current_job_id: Option<&str>,
) -> Option<V2PublicServerDto> {
    let id = uuid::Uuid::parse_str(server.id.trim())
        .ok()?
        .hyphenated()
        .to_string();
    if server.max_players == 0 || server.playing > server.max_players {
        return None;
    }

    Some(V2PublicServerDto {
        current: current_job_id.is_some_and(|current| current.eq_ignore_ascii_case(&id)),
        joinable: server.playing < server.max_players,
        id,
        playing: server.playing,
        max_players: server.max_players,
        fps: server.fps.filter(|value| value.is_finite() && *value > 0.0),
        ping_ms: server.ping,
    })
}

fn cache_avatar(client: &reqwest::Client, user_id: u64, url: String) {
    let client = client.clone();
    tokio::spawn(async move {
        avatar_cache::cache_remote(client, user_id, url).await;
    });
}

async fn presence_details(
    client: &reqwest::Client,
    user_ids: Vec<u64>,
) -> Option<Vec<RobloxPresence>> {
    if user_ids.is_empty() {
        return Some(Vec::new());
    }
    client
        .post("https://presence.roblox.com/v1/presence/users")
        .json(&RobloxPresenceRequest { user_ids })
        .send()
        .await
        .ok()?
        .json::<RobloxPresenceResponse>()
        .await
        .ok()
        .map(|response| response.user_presences)
}

async fn response<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: String,
) -> Option<T> {
    client.get(url).send().await.ok()?.json().await.ok()
}

#[cfg(test)]
mod server_tests {
    use super::*;

    #[test]
    fn public_server_normalization_rejects_bad_identity_and_capacity() {
        let server = RobloxServer {
            id: "ABCDEF12-3456-4789-ABCD-EF1234567890".to_string(),
            max_players: 16,
            playing: 4,
            fps: Some(59.9),
            ping: Some(80),
        };
        let normalized =
            normalize_server(server, Some("abcdef12-3456-4789-abcd-ef1234567890")).unwrap();

        assert_eq!(normalized.id, "abcdef12-3456-4789-abcd-ef1234567890");
        assert!(normalized.current);
        assert!(normalized.joinable);
        assert!(
            normalize_server(
                RobloxServer {
                    id: "bad".to_string(),
                    max_players: 16,
                    playing: 4,
                    fps: Some(60.0),
                    ping: Some(20),
                },
                None,
            )
            .is_none()
        );
        assert!(
            normalize_server(
                RobloxServer {
                    id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
                    max_players: 4,
                    playing: 5,
                    fps: Some(60.0),
                    ping: Some(20),
                },
                None,
            )
            .is_none()
        );
    }
}
