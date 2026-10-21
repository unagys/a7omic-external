use serde::Serialize;

use super::*;
use crate::runtime::RuntimePerfDto;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2OverlayDataDto {
    product: &'static str,
    target_generation: String,
    profile: &'static str,
    username: String,
    display_name: String,
    place_id: String,
    job_id: Option<String>,
    session_started_at_ms: u64,
    session_elapsed_ms: u64,
    player_count: usize,
    ping_ms: Option<f32>,
    roblox_fps: Option<f32>,
    present_fps: Option<f32>,
    refresh_hz: Option<f32>,
    updated_at_ms: u64,
}

#[tauri::command]
pub(crate) fn get_v2_overlay_data(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<V2OverlayDataDto, String> {

    auth.require_active()?;
    let before = state.snapshot();
    let target_generation = before.target_generation.clone().ok_or_else(|| "game is not attached".to_string())?;
    let profile = before
        .selected_game
        .filter(|profile| profile.uses_universal_runtime())
        .ok_or_else(|| "select Universal before loading overlay data".to_string())?;
    let home = runtime.home_snapshot()?;
    let performance = runtime.get_runtime_performance()?;
    let after = state.snapshot();
    if after.target_generation.as_deref() != Some(target_generation.as_str()) || after.selected_game != Some(profile) {
        return Err("target session changed; refresh overlay data".to_string());
    }

    overlay_data(target_generation, profile, home, performance)

}

fn overlay_data(
    target_generation: String,
    profile: GameProfile,
    home: HomeSnapshot,
    performance: RuntimePerfDto,
) -> Result<V2OverlayDataDto, String> {

    let place_id = home
        .place_id
        .filter(|value| *value != 0)
        .ok_or_else(|| "current Roblox Place ID is unavailable".to_string())?;

    Ok(V2OverlayDataDto {
        product: "A7OMIC",
        target_generation,
        profile: crate::games::profile_label(profile),
        username: home.name,
        display_name: home.display_name,
        place_id: place_id.to_string(),
        job_id: home.job_id,
        session_started_at_ms: home.session_started_at_ms,
        session_elapsed_ms: home.session_elapsed_ms,
        player_count: home.player_count,
        ping_ms: finite_positive(home.ping_ms),
        roblox_fps: finite_positive(performance.roblox_fps),
        present_fps: finite_positive(Some(performance.present_fps)),
        refresh_hz: finite_positive(Some(performance.refresh_hz)),
        updated_at_ms: performance.updated_at_ms,
    })

}

fn finite_positive(value: Option<f32>) -> Option<f32> {

    value.filter(|value| value.is_finite() && *value > 0.0)

}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/overlay_data/inline_tests.rs"]
mod tests;
