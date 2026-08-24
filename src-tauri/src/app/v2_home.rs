use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::auth_services::{AuthControl, AuthService};
use crate::runtime::session::{EngineSession, HomeSnapshot};
use crate::settings::PlayerModsSettings;
use crate::state::{GameProfile, SharedState};

#[derive(Serialize)]
pub(crate) struct V2HomeStateDto {
    game_name: Option<String>,
    thumbnail_url: Option<String>,
    roblox_version: Option<String>,
    a7mc_version: &'static str,
    auth_active: bool,
    player: Option<V2PlayerDto>,
    player_count: Option<usize>,
    server_players: Vec<V2ServerPlayerDto>,
    server_capacity: Option<u32>,
    ping_ms: Option<f32>,
    player_mods: PlayerModsSettings,
}

#[derive(Serialize)]
struct V2PlayerDto {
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
struct V2ServerPlayerDto {
    user_id: Option<u64>,
    name: String,
    display_name: String,
    avatar_url: Option<String>,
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

#[tauri::command]
pub(crate) async fn get_v2_home_state(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    service: tauri::State<'_, AuthService>,
) -> Result<V2HomeStateDto, String> {
    let snapshot = state.snapshot();
    let roblox_version = snapshot
        .target_version
        .or_else(crate::platform::process::target_version);
    let fallback_name = snapshot.selected_game.map(game_label).map(str::to_string);
    let runtime = read_runtime(roblox_version.as_ref(), service.inner().clone()).await;
    let universe_id = snapshot
        .target_universe_id
        .or_else(|| runtime.as_ref().and_then(|value| value.universe_id));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|error| error.to_string())?;
    let (game_name, thumbnail_url, server_capacity) =
        game_details(&client, universe_id, fallback_name).await;
    let player = player_details(&client, runtime.as_ref(), universe_id).await;
    let server_players = server_player_details(&client, runtime.as_ref()).await;
    Ok(V2HomeStateDto {
        game_name,
        thumbnail_url,
        roblox_version,
        a7mc_version: env!("CARGO_PKG_VERSION"),
        auth_active: auth.is_active(),
        player,
        player_count: runtime.as_ref().map(|value| value.player_count),
        server_players,
        server_capacity,
        ping_ms: runtime.as_ref().and_then(|value| value.ping_ms),
        player_mods: snapshot.settings.player_mods,
    })
}

async fn server_player_details(
    client: &reqwest::Client,
    runtime: Option<&HomeSnapshot>,
) -> Vec<V2ServerPlayerDto> {
    let Some(runtime) = runtime else {
        return Vec::new();
    };
    let user_ids = runtime
        .server_players
        .iter()
        .filter_map(|player| player.user_id)
        .collect::<Vec<_>>();
    let avatar_urls = if user_ids.is_empty() {
        HashMap::new()
    } else {
        response::<RobloxThumbnailsResponse>(
            client,
            format!(
                "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={}&size=150x150&format=Png&isCircular=false",
                user_ids
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        )
        .await
        .map(|response| {
            response
                .data
                .into_iter()
                .filter_map(|thumbnail| {
                    thumbnail
                        .target_id
                        .map(|target_id| (target_id, thumbnail.image_url))
                })
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default()
    };
    runtime
        .server_players
        .iter()
        .map(|player| V2ServerPlayerDto {
            user_id: player.user_id,
            name: player.name.clone(),
            display_name: player.display_name.clone(),
            avatar_url: player
                .user_id
                .and_then(|user_id| avatar_urls.get(&user_id).cloned()),
        })
        .collect()
}

async fn read_runtime(version: Option<&String>, service: AuthService) -> Option<HomeSnapshot> {
    version?;
    tauri::async_runtime::spawn_blocking(move || {
        EngineSession::attach(service).map(|session| session.home_snapshot())
    })
    .await
    .ok()
    .and_then(Result::ok)
}

async fn game_details(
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
    let game = response::<RobloxGamesResponse>(client, games_url)
        .await
        .and_then(|value| value.data.into_iter().next());
    let server_capacity = game.as_ref().map(|game| game.max_players);
    let game_name = game.map(|game| game.name).or(fallback_name);
    let thumbnail_url = response::<RobloxThumbnailsResponse>(client, thumbnails_url)
        .await
        .and_then(|value| value.data.into_iter().next())
        .map(|thumbnail| thumbnail.image_url);
    (game_name, thumbnail_url, server_capacity)
}

async fn player_details(
    client: &reqwest::Client,
    runtime: Option<&HomeSnapshot>,
    universe_id: Option<u64>,
) -> Option<V2PlayerDto> {
    let runtime = runtime?;
    let user_id = runtime.user_id?;
    let avatar_url = response::<RobloxThumbnailsResponse>(
        client,
        format!("https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"),
    )
    .await
    .and_then(|value| value.data.into_iter().next())
    .map(|thumbnail| thumbnail.image_url);
    let created_at = response::<RobloxUser>(
        client,
        format!("https://users.roblox.com/v1/users/{user_id}"),
    )
    .await
    .map(|user| user.created);
    let friends = response::<RobloxFriends>(
        client,
        format!("https://friends.roblox.com/v1/users/{user_id}/friends/count"),
    )
    .await
    .map(|friends| friends.count);
    let friend_ids = response::<RobloxFriendsResponse>(
        client,
        format!("https://friends.roblox.com/v1/users/{user_id}/friends?limit=200"),
    )
    .await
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

fn game_label(profile: GameProfile) -> &'static str {
    match profile {
        GameProfile::BladeBall => "Blade Ball",
        GameProfile::Hypershoot => "Hypershoot",
        GameProfile::Universal => "Universal",
        GameProfile::ViolenceDistrict => "Violence District",
    }
}
