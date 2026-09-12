#[path = "__radar_commands.rs"]
mod commands;
pub(crate) use commands::*;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{
    Emitter, Listener, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetPhysicalCursorPos, SW_SHOWNOACTIVATE, ShowWindow,
};

use super::v2_window_native::{mouse_button_down, set_v2_cursor_ignore};

use crate::auth_services::AuthControl;
use crate::runtime::radar as __radar;
use crate::settings::{
    SettingsPatch, UniversalPatch, ViolenceDistrictRadarPatch, ViolenceDistrictRadarSettings,
};
use crate::state::{AffinityStatus, GameProfile, SharedState};

const __label: &str = "universal-radar";

#[derive(Clone, PartialEq)]
struct Request {
    settings: ViolenceDistrictRadarSettings,
    visible: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Status {
    pub visible: bool,
    pub capture: AffinityStatus,
    pub error: Option<String>,
}

#[derive(Default)]
struct WindowState {
    focused: AtomicBool,
    request: Mutex<Option<Request>>,
    applied: Mutex<Option<Request>>,
    status: Mutex<Status>,
    queued: AtomicBool,
    applying: AtomicBool,
    metrics: Mutex<Option<Metrics>>,
    layout: Mutex<Option<ViolenceDistrictRadarPatch>>,
    saving_layout: AtomicBool,
    cursor_ignored: AtomicBool,
    cursor_requested: AtomicBool,
    cursor_queued: AtomicBool,
    hwnd: AtomicIsize,
    scale: AtomicU64,
}

pub(crate) fn install(app: &tauri::AppHandle) -> Result<(), String> {
    let state = Arc::new(WindowState::default());
    app.manage(Arc::clone(&state));
    let window = WebviewWindowBuilder::new(
        app,
        __label,
        WebviewUrl::App("index.html?view=universal-radar".into()),
    )
    .title("A7OMIC Radar")
    .inner_size(360.0, 400.0)
    .min_inner_size(240.0, 280.0)
    .max_inner_size(1_200.0, 1_200.0)
    .decorations(false)
    .transparent(true)
    .background_color(tauri::webview::Color(0, 0, 0, 0))
    .always_on_top(true)
    .focusable(false)
    .skip_taskbar(true)
    .shadow(false)
    .visible(false)
    .build()
    .map_err(|error| error.to_string())?;
    window
        .set_ignore_cursor_events(true)
        .map_err(|error| error.to_string())?;
    state.hwnd.store(
        window.hwnd().map_err(|error| error.to_string())?.0 as isize,
        Ordering::Release,
    );
    state.scale.store(
        window
            .scale_factor()
            .map_err(|error| error.to_string())?
            .to_bits(),
        Ordering::Release,
    );
    state.cursor_ignored.store(true, Ordering::Release);
    state.cursor_requested.store(true, Ordering::Release);
    state.status.lock().capture = crate::platform::streamproof::apply(&window, true);
    let event_window = window.clone();
    window.on_window_event(move |event| {
        let app = event_window.app_handle();
        let state = app.state::<Arc<WindowState>>();
        match event {
            tauri::WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                state.scale.store(scale_factor.to_bits(), Ordering::Release);
            }
            tauri::WindowEvent::Destroyed => {
                // the cadence must never reuse this owned hwnd after teardown.
                state.hwnd.store(0, Ordering::Release);
            }
            _ => {}
        }
        if state.applying.load(Ordering::Acquire) {
            return;
        }
        match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                change_layout(app, |settings| settings.enabled = false);
            }
            tauri::WindowEvent::Moved(position) => {
                let position = *position;
                if !app
                    .state::<SharedState>()
                    .read(|current| current.settings.universal.radar.locked)
                {
                    let mut layout = state.layout.lock();
                    let patch = layout.get_or_insert_with(Default::default);
                    patch.x = Some(position.x);
                    patch.y = Some(position.y);
                } else {
                    *state.request.lock() = None;
                    queue(app);
                }
            }
            tauri::WindowEvent::Resized(size) => {
                if let Ok(scale) = event_window.scale_factor() {
                    let size = size.to_logical::<f64>(scale);
                    if !app
                        .state::<SharedState>()
                        .read(|current| current.settings.universal.radar.locked)
                    {
                        let mut layout = state.layout.lock();
                        let patch = layout.get_or_insert_with(Default::default);
                        patch.width = Some(size.width.round().clamp(240.0, 1_200.0) as u16);
                        patch.height = Some(size.height.round().clamp(280.0, 1_200.0) as u16);
                    }
                }
            }
            tauri::WindowEvent::ScaleFactorChanged { .. } => {
                *state.request.lock() = None;
                queue(app);
            }
            _ => {}
        }
    });
    let listener_app = app.clone();
    app.listen("app://state", move |_| queue(&listener_app));
    queue(app);
    Ok(())
}

fn change_layout(
    app: &tauri::AppHandle,
    update: impl FnOnce(&mut ViolenceDistrictRadarSettings) + Send + 'static,
) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SharedState>();
        let previous = state.read(|current| current.settings.universal.radar.clone());
        let mut next = previous.clone();
        update(&mut next);
        if previous == next {
            return;
        }
        match state.commit_settings(None, |current| {
            let mut settings = current.settings.clone();
            if settings.universal.radar != previous {
                return Err("Radar layout changed during the window event".into());
            }
            settings.universal.radar = next;
            Ok((settings, ()))
        }) {
            Ok(_) => {
                let _ = app.emit("app://state", state.snapshot());
            }
            Err(error) => {
                app.state::<Arc<WindowState>>().status.lock().error = Some(error.to_string());
            }
        }
    });
}

pub(crate) fn queue(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<Arc<WindowState>>() else {
        return;
    };
    flush_layout(app, state.inner());
    let auth = app.state::<AuthControl>().require_active().is_ok();
    let request = app.state::<SharedState>().read(|current| Request {
        settings: current.settings.universal.radar.clone(),
        visible: radar_requested_visible(
            auth,
            state.focused.load(Ordering::Acquire),
            current.target_identity_verified,
            current.target_pid.is_some(),
            current.settings.universal.radar.enabled,
            current
                .selected_game
                .is_some_and(GameProfile::uses_universal_runtime),
            current.panic_stopped,
        ),
    });
    if !request.visible {
        __radar::clear();
    }
    let mut previous = state.request.lock();
    if previous.as_ref() == Some(&request) {
        return;
    }
    *previous = Some(request.clone());
    drop(previous);
    if state.queued.swap(true, Ordering::AcqRel) {
        return;
    }
    let state = Arc::clone(state.inner());
    let queued_state = Arc::clone(&state);
    let app_handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || {
        queued_state.queued.store(false, Ordering::Release);
        let Some(request) = queued_state.request.lock().clone() else {
            return;
        };
        queued_state.applying.store(true, Ordering::Release);
        let result = apply(&app_handle, request, &queued_state);
        queued_state.applying.store(false, Ordering::Release);
        if let Err(error) = result {
            if let Some(window) = app_handle.get_webview_window(__label) {
                let _ = window.hide();
            }
            let mut status = queued_state.status.lock();
            status.visible = false;
            status.error = Some(error);
        }
    }) {
        state.queued.store(false, Ordering::Release);
        state.status.lock().error = Some(error.to_string());
    }
}

pub(crate) fn sync_focus(app: &tauri::AppHandle, focused: bool) {
    let Some(state) = app.try_state::<Arc<WindowState>>() else {
        return;
    };
    let focus_changed = state.focused.swap(focused, Ordering::AcqRel) != focused;
    if focus_changed {
        queue(app);
    }
    if let Err(error) = sync_cursor(app, state.inner()) {
        let error = format!("Radar cursor routing failed: {error}");
        let mut status = state.status.lock();
        if status.error.as_deref() != Some(error.as_str()) {
            status.error = Some(error);
        }
    }
}

fn radar_requested_visible(
    auth: bool,
    focused: bool,
    target_verified: bool,
    target_attached: bool,
    enabled: bool,
    profile_selected: bool,
    panic_stopped: bool,
) -> bool {
    auth && focused
        && target_verified
        && target_attached
        && enabled
        && profile_selected
        && !panic_stopped
}

fn sync_cursor(app: &tauri::AppHandle, state: &Arc<WindowState>) -> Result<(), String> {
    let raw_hwnd = state.hwnd.load(Ordering::Acquire);
    if raw_hwnd == 0 {
        return Ok(());
    }
    let hwnd = HWND(raw_hwnd as *mut _);
    let scale = f64::from_bits(state.scale.load(Ordering::Acquire));
    let (requested_visible, locked) = state
        .request
        .lock()
        .as_ref()
        .map(|request| (request.visible, request.settings.locked))
        .unwrap_or((false, true));
    let visible = requested_visible && state.status.lock().visible;
    let hits_button = visible && locked && cursor_hits_button(hwnd, scale)?;
    let current = state.cursor_ignored.load(Ordering::Acquire);
    let next = next_cursor_ignore(
        Some(current),
        visible,
        locked,
        mouse_button_down(),
        hits_button,
    );
    request_cursor_ignore(app, state, next)
}

fn request_cursor_ignore(
    app: &tauri::AppHandle,
    state: &Arc<WindowState>,
    ignore: bool,
) -> Result<(), String> {
    state.cursor_requested.store(ignore, Ordering::Release);
    if state.cursor_ignored.load(Ordering::Acquire) == ignore {
        return Ok(());
    }
    queue_cursor(app, state)
}

fn queue_cursor(app: &tauri::AppHandle, state: &Arc<WindowState>) -> Result<(), String> {
    if state.cursor_queued.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let app_handle = app.clone();
    let state = Arc::clone(state);
    let queued_state = Arc::clone(&state);
    if let Err(error) = app.run_on_main_thread(move || {
        let result = apply_requested_cursor(&app_handle, &queued_state);
        queued_state.cursor_queued.store(false, Ordering::Release);
        if let Err(error) = result {
            let error = format!("Radar cursor routing failed: {error}");
            let mut status = queued_state.status.lock();
            if status.error.as_deref() != Some(error.as_str()) {
                status.error = Some(error);
            }
            return;
        }
        if queued_state.cursor_requested.load(Ordering::Acquire)
            != queued_state.cursor_ignored.load(Ordering::Acquire)
        {
            let _ = queue_cursor(&app_handle, &queued_state);
        }
    }) {
        state.cursor_queued.store(false, Ordering::Release);
        return Err(error.to_string());
    }
    Ok(())
}

fn apply_requested_cursor(app: &tauri::AppHandle, state: &WindowState) -> Result<(), String> {
    let ignore = state.cursor_requested.load(Ordering::Acquire);
    if state.cursor_ignored.load(Ordering::Acquire) == ignore {
        return Ok(());
    }
    let window = app
        .get_webview_window(__label)
        .ok_or("Radar window is unavailable")?;
    set_cursor_ignore(&window, state, ignore)
}

fn set_cursor_ignore(
    window: &WebviewWindow,
    state: &WindowState,
    ignore: bool,
) -> Result<(), String> {
    if state.cursor_ignored.load(Ordering::Acquire) == ignore {
        return Ok(());
    }
    set_v2_cursor_ignore(window, ignore).map_err(|error| error.to_string())?;
    state.cursor_ignored.store(ignore, Ordering::Release);
    Ok(())
}

fn cursor_hits_button(hwnd: HWND, scale: f64) -> Result<bool, String> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Radar window scale is invalid".into());
    }
    let mut cursor = POINT::default();
    let mut origin = POINT::default();
    let mut bounds = RECT::default();
    unsafe {
        GetPhysicalCursorPos(&mut cursor).map_err(|error| error.to_string())?;
        GetClientRect(hwnd, &mut bounds).map_err(|error| error.to_string())?;
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return Err(windows::core::Error::from_win32().to_string());
        }
    }
    let width = (f64::from(bounds.right) - f64::from(bounds.left)) / scale;
    let height = (f64::from(bounds.bottom) - f64::from(bounds.top)) / scale;
    let x = (f64::from(cursor.x) - f64::from(origin.x)) / scale;
    let y = (f64::from(cursor.y) - f64::from(origin.y)) / scale;
    Ok(button_hit(width, height, x, y))
}

fn button_hit(width: f64, height: f64, x: f64, y: f64) -> bool {
    if [width, height, x, y].iter().any(|value| !value.is_finite()) {
        return false;
    }
    let radius = ((width - 88.0).min(height) - 10.0) * 0.5;
    if radius <= 0.0 {
        return false;
    }
    let dx = x - width * 0.5;
    let dy = y - height * 0.5;
    let distance = dx.hypot(dy);
    if distance < radius + 3.0 || distance > radius + 36.0 {
        return false;
    }
    let angle = dy.atan2(dx.abs()).to_degrees();
    [(-50.0, -18.0), (-16.0, 16.0), (18.0, 50.0)]
        .into_iter()
        .any(|(start, end)| (start..=end).contains(&angle))
}

fn next_cursor_ignore(
    current: Option<bool>,
    visible: bool,
    locked: bool,
    button_down: bool,
    hits_button: bool,
) -> bool {
    if !visible {
        return true;
    }
    if !locked {
        return false;
    }
    if button_down {
        return current.unwrap_or(true);
    }
    !hits_button
}

fn flush_layout(app: &tauri::AppHandle, state: &Arc<WindowState>) {
    if state.layout.lock().is_none() || state.saving_layout.load(Ordering::Acquire) {
        return;
    }
    // disk persistence waits for the resize or drag to release its mouse button.
    if unsafe { GetAsyncKeyState(0x01) } < 0 {
        return;
    }
    if state.saving_layout.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(patch) = state.layout.lock().take() else {
        state.saving_layout.store(false, Ordering::Release);
        return;
    };
    let app = app.clone();
    let window_state = Arc::clone(state);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SharedState>();
        let result = state.commit_settings(None, |current| {
            let mut settings = current.settings.clone();
            settings.apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    radar: Some(patch),
                    ..Default::default()
                }),
                ..Default::default()
            })?;
            Ok((settings, ()))
        });
        window_state.saving_layout.store(false, Ordering::Release);
        match result {
            Ok(_) => {
                let _ = app.emit("app://state", state.snapshot());
            }
            Err(error) => {
                window_state.status.lock().error = Some(error.to_string());
            }
        }
    });
}

fn apply(app: &tauri::AppHandle, request: Request, state: &WindowState) -> Result<(), String> {
    let window = app
        .get_webview_window(__label)
        .ok_or("Radar window is unavailable")?;
    let previous = state.applied.lock().clone();
    if !request.visible {
        state.cursor_requested.store(true, Ordering::Release);
        set_cursor_ignore(&window, state, true)?;
        window.hide().map_err(|error| error.to_string())?;
        state.status.lock().visible = false;
        *state.applied.lock() = Some(request);
        return Ok(());
    }
    let settings = &request.settings;
    let old_capture = state.status.lock().capture.clone();
    let capture = if old_capture.requested != settings.protected || !old_capture.applied {
        window.hide().map_err(|error| error.to_string())?;
        crate::platform::streamproof::apply(&window, settings.protected)
    } else {
        old_capture
    };
    state.status.lock().capture = capture.clone();
    if !capture.applied {
        return Err(capture
            .error
            .unwrap_or_else(|| "Radar capture policy was rejected".into()));
    }
    let new_lock = previous
        .is_none_or(|previous| previous.settings.locked != settings.locked || !previous.visible);
    if new_lock {
        window
            .set_focusable(false)
            .map_err(|error| error.to_string())?;
        if !settings.locked {
            state.cursor_requested.store(false, Ordering::Release);
            set_cursor_ignore(&window, state, false)?;
        }
        window
            .set_resizable(!settings.locked)
            .map_err(|error| error.to_string())?;
    }
    if state.layout.lock().is_none() && !state.saving_layout.load(Ordering::Acquire) {
        place(&window, settings)?;
    }
    if !window.is_visible().map_err(|error| error.to_string())? {
        let hwnd = window.hwnd().map_err(|error| error.to_string())?;
        // tauri owns this live window; showing it must not activate the game panel.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    let visible = window.is_visible().map_err(|error| error.to_string())?;
    if !visible {
        return Err("Radar window did not become visible".into());
    }
    *state.status.lock() = Status {
        visible,
        capture,
        error: None,
    };
    *state.applied.lock() = Some(request);
    Ok(())
}

fn place(window: &WebviewWindow, settings: &ViolenceDistrictRadarSettings) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let size = tauri::LogicalSize::new(f64::from(settings.width), f64::from(settings.height));
    if window.inner_size().map_err(|error| error.to_string())? != size.to_physical::<u32>(scale) {
        window.set_size(size).map_err(|error| error.to_string())?;
    }
    let mut position = PhysicalPosition::new(settings.x, settings.y);
    let monitors = window
        .available_monitors()
        .map_err(|error| error.to_string())?;
    if !monitors.iter().any(|monitor| {
        let bounds = monitor.work_area();
        position.x >= bounds.position.x
            && position.y >= bounds.position.y
            && i64::from(position.x) + 80
                < i64::from(bounds.position.x) + i64::from(bounds.size.width)
            && i64::from(position.y) + 80
                < i64::from(bounds.position.y) + i64::from(bounds.size.height)
    }) && let Some(monitor) = window
        .primary_monitor()
        .map_err(|error| error.to_string())?
        .or_else(|| monitors.first().cloned())
    {
        let origin = monitor.work_area().position;
        position = PhysicalPosition::new(origin.x + 24, origin.y + 80);
    }
    if window.outer_position().map_err(|error| error.to_string())? != position {
        window
            .set_position(position)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(width: f64, height: f64, angle: f64, offset: f64) -> (f64, f64) {
        let radius = ((width - 88.0).min(height) - 10.0) * 0.5 + offset;
        let angle = angle.to_radians();
        (
            width * 0.5 + radius * angle.cos(),
            height * 0.5 + radius * angle.sin(),
        )
    }

    #[test]
    fn locked_radar_only_captures_the_six_ring_buttons() {
        let (width, height) = (360.0, 400.0);
        for angle in [-34.0, 0.0, 34.0, -146.0, -180.0, -214.0] {
            let (x, y) = point(width, height, angle, 18.0);
            assert!(
                button_hit(width, height, x, y),
                "missed {angle} degree button"
            );
        }
        for angle in [-17.0, 17.0, -163.0, -197.0] {
            let (x, y) = point(width, height, angle, 18.0);
            assert!(
                !button_hit(width, height, x, y),
                "captured {angle} degree gap"
            );
        }
        assert!(!button_hit(width, height, width * 0.5, height * 0.5));
        let (x, y) = point(width, height, 0.0, 2.9);
        assert!(!button_hit(width, height, x, y));
        let (x, y) = point(width, height, 0.0, 36.1);
        assert!(!button_hit(width, height, x, y));
    }

    #[test]
    fn locked_button_capture_latches_until_mouse_release() {
        assert!(!next_cursor_ignore(Some(true), true, true, false, true));
        assert!(!next_cursor_ignore(Some(false), true, true, true, false));
        assert!(next_cursor_ignore(Some(false), true, true, false, false));
        assert!(!next_cursor_ignore(Some(true), true, false, false, false));
        assert!(next_cursor_ignore(Some(false), false, false, false, true));
    }

    #[test]
    fn enabled_attached_radar_stays_visible_while_map_geometry_refreshes() {
        assert!(radar_requested_visible(
            true, true, true, true, true, true, false
        ));
    }

    #[test]
    fn radar_capability_grants_window_drag() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../../capabilities/radar.json"))
                .expect("radar capability must be valid json");
        let windows = capability["windows"]
            .as_array()
            .expect("radar capability must target a window");

        assert!(
            windows
                .iter()
                .any(|window| window.as_str() == Some(__label)),
            "radar capability must target the actual radar window label"
        );
    }
}
