use crate::app::windows::{self, V2DockState, V2HitRegion};
use crate::state::SharedState;

#[tauri::command]
pub(crate) async fn finish_v2_loading(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, V2DockState>,
) -> Result<(), String> {

    let dock_state = dock_state.inner().clone();

    tauri::async_runtime::spawn_blocking(move || windows::drop_v2_dock(window, &dock_state))
        .await
        .map_err(|_| "V2 dock worker failed".to_string())?

}

#[tauri::command]
pub(crate) fn sync_v2_window(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, V2DockState>,
    state: tauri::State<'_, SharedState>,
    mode: String,
    width: f64,
    height: f64,
) -> Result<(), String> {

    windows::sync_v2_window(&window, dock_state.inner(), state.inner(), &mode, width, height)

}

#[tauri::command]
pub(crate) fn sync_v2_hit_regions(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, V2DockState>,
    regions: Vec<V2HitRegion>,
) -> Result<(), String> {

    windows::sync_v2_hit_regions(&window, dock_state.inner(), regions)

}
