use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

use crate::app::notifications::{NotificationQueue, TestNotificationDto};
use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::configs::{self, ConfigEntryDto};
use crate::diagnostics::{WorkspacePageDto, WorkspaceScanDto};
use crate::recorder::RecorderStateDto;
use crate::runtime::{self, GameProfileDescriptorDto, RuntimeControl};
use crate::settings::SettingsPatch;
use crate::state::{AppStateDto, GameProfile, SharedState};

#[derive(Serialize)]
pub(crate) struct V2HomeStateDto {
    pub(crate) game_name: Option<String>,
    pub(crate) thumbnail_url: Option<String>,
    pub(crate) roblox_version: Option<String>,
    pub(crate) a7mc_version: &'static str,
}

#[derive(Deserialize)]
struct RobloxGamesResponse {
    data: Vec<RobloxGame>,
}

#[derive(Deserialize)]
struct RobloxGame {
    name: String,
}

#[derive(Deserialize)]
struct RobloxThumbnailsResponse {
    data: Vec<RobloxThumbnail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RobloxThumbnail {
    image_url: String,
}

#[tauri::command]
pub(crate) fn finish_v2_loading(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
) -> Result<(), String> {
    super::windows::drop_v2_dock(window, dock_state.inner())
}

#[tauri::command]
pub(crate) fn get_app_state(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    Ok(state.snapshot())
}

#[tauri::command]
pub(crate) async fn get_v2_home_state(
    state: tauri::State<'_, SharedState>,
) -> Result<V2HomeStateDto, String> {
    let snapshot = state.snapshot();
    let fallback_name = snapshot.selected_game.map(game_label).map(str::to_string);
    let Some(universe_id) = snapshot.target_universe_id else {
        return Ok(V2HomeStateDto {
            game_name: fallback_name,
            thumbnail_url: None,
            roblox_version: snapshot.target_version,
            a7mc_version: env!("CARGO_PKG_VERSION"),
        });
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|error| error.to_string())?;
    let games_url = format!("https://games.roblox.com/v1/games?universeIds={universe_id}");
    let thumbnails_url = format!(
        "https://thumbnails.roblox.com/v1/games/icons?universeIds={universe_id}&returnPolicy=PlaceHolder&size=512x512&format=Png&isCircular=false"
    );
    let game_name = match client.get(games_url).send().await {
        Ok(response) => response
            .json::<RobloxGamesResponse>()
            .await
            .ok()
            .and_then(|response| response.data.into_iter().next())
            .map(|game| game.name)
            .or(fallback_name),
        Err(_) => fallback_name,
    };
    let thumbnail_url = match client.get(thumbnails_url).send().await {
        Ok(response) => response
            .json::<RobloxThumbnailsResponse>()
            .await
            .ok()
            .and_then(|response| response.data.into_iter().next())
            .map(|thumbnail| thumbnail.image_url),
        Err(_) => None,
    };
    Ok(V2HomeStateDto {
        game_name,
        thumbnail_url,
        roblox_version: snapshot.target_version,
        a7mc_version: env!("CARGO_PKG_VERSION"),
    })
}

fn game_label(profile: GameProfile) -> &'static str {
    match profile {
        GameProfile::BladeBall => "Blade Ball",
        GameProfile::Hypershoot => "Hypershoot",
        GameProfile::Universal => "Universal",
        GameProfile::ViolenceDistrict => "Violence District",
    }
}

#[tauri::command]
pub(crate) fn get_auth_state(auth: tauri::State<'_, AuthControl>) -> AuthStateDto {
    auth.snapshot()
}

#[tauri::command]
pub(crate) fn sign_out(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> AuthStateDto {
    let snapshot = service.sign_out(&app);
    let _ = runtime.eject_game();
    debug_assert_eq!(snapshot, auth.snapshot());
    snapshot
}

#[tauri::command]
pub(crate) async fn login_with_license(
    app: tauri::AppHandle,
    service: tauri::State<'_, AuthService>,
    license: String,
) -> Result<AuthStateDto, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.login(&app, license))
        .await
        .map_err(|_| "Authentication worker failed.".to_string())?
}

#[tauri::command]
pub(crate) fn update_settings(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: SettingsPatch,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let (streamproof_changed, stealth_changed) = state.update(|current| {
        let previous = current.settings.misc.stream_proof;
        let previous_stealth = current.settings.misc.stealth_mode;
        current.settings.apply(patch)?;
        Ok::<(bool, bool), String>((
            previous != current.settings.misc.stream_proof,
            previous_stealth != current.settings.misc.stealth_mode,
        ))
    })?;
    if streamproof_changed {
        crate::apply_streamproof(&app, &state);
    }
    if stealth_changed {
        crate::apply_stealth(&state);
    }
    let snapshot = state.snapshot();
    snapshot.settings.save()?;
    if streamproof_changed {
        app.emit("app://state", &snapshot)
            .map_err(|error| error.to_string())?;
    }
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn set_menu_open(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    open: bool,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    state.update(|current| current.menu_open = open);
    if !open && let Some(window) = app.get_webview_window("main") {
        window
            .set_ignore_cursor_events(true)
            .map_err(|error| error.to_string())?;
        window.hide().map_err(|error| error.to_string())?;
    }
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn scan_workspace(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<WorkspaceScanDto, String> {
    runtime.scan_workspace()
}

#[tauri::command]
pub(crate) fn rescan_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.rescan_game()
}

#[tauri::command]
pub(crate) fn select_game_profile(
    runtime: tauri::State<'_, RuntimeControl>,
    profile: Option<GameProfile>,
) -> Result<AppStateDto, String> {
    runtime.select_game_profile(profile)
}

#[tauri::command]
pub(crate) fn list_game_profiles(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Vec<GameProfileDescriptorDto>, String> {
    auth.require_active()?;
    Ok(runtime::list_profiles())
}

#[tauri::command]
pub(crate) fn eject_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.eject_game()
}

#[tauri::command]
pub(crate) fn list_configs(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Vec<ConfigEntryDto>, String> {
    auth.require_active()?;
    configs::list()
}

#[tauri::command]
pub(crate) fn save_config(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
) -> Result<(), String> {
    auth.require_active()?;
    let snapshot = state.snapshot();
    let profile = snapshot
        .selected_game
        .ok_or_else(|| "select a game profile before saving a config".to_string())?;
    configs::save(&name, profile, &snapshot.settings)
}

#[tauri::command]
pub(crate) fn load_config(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let selected = state.read(|current| current.selected_game);
    let profile =
        selected.ok_or_else(|| "select a game profile before loading a config".to_string())?;
    let loaded = configs::load(&name, profile)?;
    let mut settings = state.read(|current| current.settings.clone());
    loaded.apply_to(&mut settings);
    settings.save()?;
    state.update(|current| current.settings = settings);
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn delete_config(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
) -> Result<(), String> {
    auth.require_active()?;
    let profile = state
        .read(|current| current.selected_game)
        .ok_or_else(|| "select a game profile before deleting a config".to_string())?;
    configs::delete(&name, profile)
}

#[tauri::command]
pub(crate) fn set_config_auto_load(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: Option<String>,
) -> Result<(), String> {
    auth.require_active()?;
    let profile = state
        .read(|current| current.selected_game)
        .ok_or_else(|| "select a game profile before changing auto load".to_string())?;
    configs::set_auto_load(name.as_deref(), profile)
}

#[tauri::command]
pub(crate) fn get_workspace_nodes(
    runtime: tauri::State<'_, RuntimeControl>,
    generation: u64,
    parent_id: Option<String>,
    query: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<WorkspacePageDto, String> {
    runtime.get_workspace_nodes(
        generation,
        parent_id.as_deref(),
        query.as_deref(),
        offset,
        limit,
    )
}

#[tauri::command]
pub(crate) fn export_workspace_dump(
    runtime: tauri::State<'_, RuntimeControl>,
    generation: u64,
) -> Result<String, String> {
    runtime.export_workspace_dump(generation)
}

#[tauri::command]
pub(crate) fn start_gameplay_recording(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.start_gameplay_recording()
}

#[tauri::command]
pub(crate) fn stop_gameplay_recording(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.stop_gameplay_recording()
}

#[tauri::command]
pub(crate) fn get_gameplay_recorder_state(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.get_gameplay_recorder_state()
}

#[tauri::command]
pub(crate) fn shutdown(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) {
    state.cancel();
    runtime.stop();
    app.exit(0);
}

#[tauri::command]
pub(crate) fn take_test_notifications(
    queue: tauri::State<'_, NotificationQueue>,
) -> Vec<TestNotificationDto> {
    std::mem::take(&mut *queue.0.lock())
}
