#![allow(non_upper_case_globals)]

use std::sync::atomic::Ordering;

use tauri::WebviewWindow;

use crate::state::SharedState;

pub(crate) use super::v2_window_state::{V2DockState, V2HitRegion};
mod placement;
mod privacy;
mod visibility;
use placement::{drop_v2_window, place_v2, v2_monitor};
pub(crate) use privacy::{apply_stealth, apply_streamproof};
pub(crate) use visibility::start_v2_dock_visibility;
use super::v2_window_state::{V2WindowMode, compact_bounds};

const v2_dock_title: &str = "A7OMIC External";

pub(crate) fn is_v2_dock(window: &WebviewWindow) -> bool {

    window.title().is_ok_and(|title| title == v2_dock_title)

}

pub(crate) fn sync_v2_window(
    window: &WebviewWindow,
    dock_state: &V2DockState,
    state: &SharedState,
    mode: &str,
    logical_width: f64,
    logical_height: f64,
) -> Result<(), String> {

    if !is_v2_dock(window) {
        return Err("the active window is not the v2 dock".to_string());
    }
    if !logical_width.is_finite() || !logical_height.is_finite() || logical_width < 1.0 || logical_height < 1.0 {
        return Err("v2 window size must be finite and positive".to_string());
    }

    let mode = V2WindowMode::parse(mode)?;
    let login_locked = mode.is_compact();

    let info = v2_monitor(window.hwnd().map_err(|error| error.to_string())?).map_err(|error| error.to_string())?;
    let requested_width = logical_width.ceil().min(i32::MAX as f64) as i32;
    let requested_height = logical_height.ceil().min(i32::MAX as f64) as i32;
    let (x, y, width, height) = compact_bounds(&info, mode, requested_width, requested_height);

    if dock_state.set_compact(mode).is_none() {
        return Ok(());
    }
    window.set_closable(!login_locked).map_err(|error| error.to_string())?;
    let preferred_topmost = state.read(|current| current.settings.application.preferences.interface.always_on_top);
    window
        .set_always_on_top(login_locked || (dock_state.boot_complete.load(Ordering::Acquire) && preferred_topmost))
        .map_err(|error| error.to_string())?;

    place_v2(window, x, y, width, height).map_err(|error| error.to_string())

}

pub(crate) fn sync_v2_hit_regions(
    window: &WebviewWindow,
    dock_state: &V2DockState,
    regions: Vec<V2HitRegion>,
) -> Result<(), String> {

    if !is_v2_dock(window) {
        return Err("the active window is not the v2 dock".to_string());
    }

    dock_state.set_hit_regions(regions)

}

pub(crate) fn drop_v2_dock(window: WebviewWindow, dock_state: &V2DockState) -> Result<(), String> {

    if !is_v2_dock(&window) {
        return Err("the active window is not the v2 dock".to_string());
    }
    if dock_state.boot_complete.load(Ordering::Acquire) {

        window
            .eval("window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));")
            .map_err(|error| error.to_string())?;
        return Ok(());

    }
    if dock_state.drop_started.swap(true, Ordering::AcqRel) {
        return Ok(());
    }

    let result = drop_v2_window(&window, dock_state).map_err(|error| error.to_string());
    if result.is_err() {
        dock_state.drop_started.store(false, Ordering::Release);
    }
    result

}
