use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::runtime::session::HomeSnapshot;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    player_generation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    character_address: Option<String>,
    bot: bool,
    user_id: Option<u64>,
    name: String,
    display_name: String,
    avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    distance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    health: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_health: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    life_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    teammate: Option<bool>,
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
    let thumbnail_url = thumbnail.and_then(|value| value.data.into_iter().next()).map(|thumbnail| thumbnail.image_url);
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

    let avatar_url = avatar.and_then(|value| value.data.into_iter().next()).map(|thumbnail| thumbnail.image_url);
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

    let (friends_online, friends_joined) = match presence {

        Some(values) => {

            let mut online = 0;
            let mut joined = 0;
            for value in values {

                if value.user_presence_type > 0 {
                    online += 1;
                }
                if value.universe_id.is_some() && value.universe_id == universe_id {
                    joined += 1;
                }

            }

            (Some(online), Some(joined))

        }
        None => (None, None),

    };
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

pub(super) async fn server_player_details(
    client: &reqwest::Client,
    runtime: Option<&HomeSnapshot>,
) -> Vec<V2ServerPlayerDto> {

    let Some(runtime) = runtime else {
        return Vec::new();
    };

    let ids = runtime.server_players.iter().filter_map(|player| player.user_id).collect::<Vec<_>>();
    let mut avatars = HashMap::new();

    for chunk in ids.chunks(100) {

        let users = chunk.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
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

    runtime
        .server_players
        .iter()
        .map(|player| V2ServerPlayerDto {
            player_generation: player.player_generation.clone(),
            player_address: player.player_address.clone(),
            character_address: player.character_address.clone(),
            bot: player.bot,
            user_id: player.user_id,
            name: player.name.clone(),
            display_name: player.display_name.clone(),

            avatar_url: player.user_id.and_then(|user_id| avatars.get(&user_id).cloned()),

            distance: player.distance,
            health: player.health,
            max_health: player.max_health,
            life_state: player.life_state.clone(),
            teammate: player.teammate,
        })
        .collect()

}

fn cache_avatar(client: &reqwest::Client, user_id: u64, url: String) {

    let client = client.clone();
    tokio::spawn(async move {
        avatar_cache::cache_remote(client, user_id, url).await;
    });

}

async fn presence_details(client: &reqwest::Client, user_ids: Vec<u64>) -> Option<Vec<RobloxPresence>> {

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

async fn response<T: serde::de::DeserializeOwned>(client: &reqwest::Client, url: String) -> Option<T> {

    client.get(url).send().await.ok()?.json().await.ok()

}
