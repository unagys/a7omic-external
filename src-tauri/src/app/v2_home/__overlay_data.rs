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
    let target_generation = before
        .target_generation
        .clone()
        .ok_or_else(|| "game is not attached".to_string())?;
    let profile = before
        .selected_game
        .filter(|profile| profile.uses_universal_runtime())
        .ok_or_else(|| "select Universal before loading overlay data".to_string())?;
    let home = runtime.home_snapshot()?;
    let performance = runtime.get_runtime_performance()?;
    let after = state.snapshot();
    if after.target_generation.as_deref() != Some(target_generation.as_str())
        || after.selected_game != Some(profile)
    {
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
        profile: game_label(profile),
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
mod tests {
    use super::*;

    fn home() -> HomeSnapshot {
        HomeSnapshot {
            universe_id: Some(1),
            place_id: Some(1818),
            job_id: Some("abcdef12-3456-4789-abcd-ef1234567890".to_string()),
            server_region: Some("United States".to_string()),
            session_started_at_ms: 5,
            session_elapsed_ms: 10,
            user_id: Some(245),
            name: "nova".to_string(),
            display_name: "Nova".to_string(),
            player_count: 12,
            ping_ms: Some(24.0),
            local_player: None,
            player_roster: Default::default(),
            player_actions: Default::default(),
        }
    }

    #[test]
    fn overlay_contract_uses_only_current_available_values() {
        let data = overlay_data(
            "test-session".to_string(),
            GameProfile::Universal,
            home(),
            RuntimePerfDto {
                roblox_fps: Some(237.5),
                present_fps: 239.5,
                refresh_hz: 240.0,
                updated_at_ms: 20,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(data.product, "A7OMIC");
        assert_eq!(data.target_generation, "test-session");
        assert_eq!(data.profile, "Universal");
        assert_eq!(data.username, "nova");
        assert_eq!(data.place_id, "1818");
        assert_eq!(data.player_count, 12);
        assert_eq!(data.ping_ms, Some(24.0));
        assert_eq!(data.roblox_fps, Some(237.5));
        assert_eq!(data.present_fps, Some(239.5));
        assert_eq!(data.refresh_hz, Some(240.0));
    }

    #[test]
    fn overlay_contract_omits_unusable_metrics_and_requires_a_place() {
        let mut home = home();
        home.ping_ms = Some(f32::NAN);
        let data = overlay_data(
            "test-session".to_string(),
            GameProfile::Universal,
            home.clone(),
            RuntimePerfDto {
                roblox_fps: Some(-1.0),
                present_fps: f32::INFINITY,
                refresh_hz: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(data.ping_ms, None);
        assert_eq!(data.roblox_fps, None);
        assert_eq!(data.present_fps, None);
        assert_eq!(data.refresh_hz, None);

        home.place_id = None;
        assert!(
            overlay_data(
                "test-session".to_string(),
                GameProfile::Universal,
                home,
                RuntimePerfDto::default(),
            )
            .is_err()
        );
    }
}
