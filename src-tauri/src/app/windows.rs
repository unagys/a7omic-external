use std::mem::size_of;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Console::GetConsoleWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use crate::state::{AffinityStatus, SharedState};

use super::v2_window_native::{
    cursor_hits_frame, is_app_focused, keep_v2_above_overlay, mouse_button_down, release_cursor,
    set_v2_cursor_ignore,
};
pub(crate) use super::v2_window_state::{V2DockState, V2HitRegion};
use super::v2_window_state::{
    V2WindowMode, can_toggle_v2_shell, compact_bounds, current_visibility, next_cursor_ignore,
    requested_v2_shell_state, should_close_v2_shell, should_show_v2_window, should_sync_bounds,
    should_sync_visibility, should_topmost_v2_window, target_surface_bounds, update_v2_focus_gate,
    work_area_bounds,
};

const __V2_DOCK_TITLE: &str = "Atomic External";
const __V2_FOCUS_GRACE: Duration = Duration::from_millis(500);

pub(crate) fn is_v2_dock(window: &WebviewWindow) -> bool {
    window.title().is_ok_and(|title| title == __V2_DOCK_TITLE)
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
    if !logical_width.is_finite()
        || !logical_height.is_finite()
        || logical_width < 1.0
        || logical_height < 1.0
    {
        return Err("v2 window size must be finite and positive".to_string());
    }

    let mode = V2WindowMode::parse(mode)?;
    let login_locked = mode.is_compact();
    let info = v2_monitor(window.hwnd().map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?;
    let requested_width = logical_width.ceil().min(i32::MAX as f64) as i32;
    let requested_height = logical_height.ceil().min(i32::MAX as f64) as i32;
    let (x, y, width, height) = compact_bounds(&info, mode, requested_width, requested_height);

    dock_state.set_compact(mode);
    window
        .set_closable(!login_locked)
        .map_err(|error| error.to_string())?;
    let preferred_topmost = state.read(|current| {
        current.settings.application.preferences.interface.always_on_top
    });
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
            .eval(
                "window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));",
            )
            .map_err(|error| error.to_string())?;
        return Ok(());
    }
    if dock_state.drop_started.swap(true, Ordering::AcqRel) {
        return Ok(());
    }

    let state = dock_state.clone();
    thread::Builder::new()
        .name("fatomic-v2-drop".to_string())
        .spawn(move || {
            if drop_v2_window(&window, &state).is_err() {
                state.drop_started.store(false, Ordering::Release);
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub(crate) fn start_v2_dock_visibility(
    window: WebviewWindow,
    state: SharedState,
    dock_state: V2DockState,
) {
    let _ = thread::Builder::new()
        .name("fatomic-v2-ui".to_string())
        .spawn(move || {
            let mut visible = None;
            let mut cursor_ignored = None;
            let mut armed = false;
            let mut focus_lost_at = None;
            let mut last_target = None;
            let mut placed_bounds = None;
            let mut shell_open = state.read(|current| current.menu_open);
            let mut menu_key = crate::runtime::MenuKey::default();
            let mut applied_topmost = None;

            while !state.is_cancelled() {
                let now = Instant::now();
                let target = crate::platform::process::target_foreground_window();
                let target_focused = target.is_some();
                let app_focused = is_app_focused(&window);

                if target_focused {
                    last_target = target;
                }
                let hits_frame = cursor_hits_frame(&window, &dock_state).unwrap_or(false);
                let focus_allowed = update_v2_focus_gate(
                    target_focused,
                    app_focused,
                    now,
                    __V2_FOCUS_GRACE,
                    &mut armed,
                    &mut focus_lost_at,
                );

                let capture_ready = state.read(|current| {
                    !current.streamproof.menu.requested && current.streamproof.menu.applied
                });
                let compact = dock_state.is_compact();
                let login_locked = dock_state.locks_login_window();
                let boot_complete = dock_state.boot_complete.load(Ordering::Acquire);
                let preferred_topmost = state.read(|current| {
                    current.settings.application.preferences.interface.always_on_top
                });
                let topmost = should_topmost_v2_window(login_locked, boot_complete)
                    && (login_locked || preferred_topmost);
                let toggle_allowed = can_toggle_v2_shell(compact, focus_allowed, capture_ready);

                crate::runtime::toggle_menu(window.app_handle(), &state, toggle_allowed, &mut menu_key);
                let menu_open = state.read(|current| current.menu_open);

                if shell_open
                    && (!menu_open || should_close_v2_shell(compact, shell_open, focus_allowed))
                    && set_v2_shell(&window, false).is_ok()
                {
                    shell_open = false;
                    state.update(|current| current.menu_open = false);
                }
                if let Some(next_open) = requested_v2_shell_state(
                    shell_open,
                    menu_open,
                    compact,
                    focus_allowed,
                    capture_ready,
                ) && set_v2_shell(&window, next_open).is_ok()
                {
                    shell_open = next_open;
                    if next_open {
                        release_cursor();
                    }
                }
                let should_show =
                    should_show_v2_window(compact, shell_open, focus_allowed, capture_ready);
                let next_bounds = if should_show && !compact {
                    target.or(last_target).and_then(|target| v2_target_bounds(target).ok())
                } else {
                    None
                };
                let current_visible = current_visibility(visible, window.is_visible().ok());
                let visibility_changed = should_sync_visibility(current_visible, should_show);

                if should_sync_bounds(current_visible, should_show, placed_bounds, next_bounds) {
                    let result = if should_show {
                        next_bounds
                            .map(|(x, y, width, height)| place_v2(&window, x, y, width, height))
                            .transpose()
                            .and_then(|_| {
                                if visibility_changed {
                                    window.set_always_on_top(topmost)
                                } else {
                                    Ok(())
                                }
                            })
                            .and_then(|_| {
                                if visibility_changed {
                                    if boot_complete {
                                        window.eval(
                                            "window.__A7MC_V2_SHOW__ = true; window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));",
                                        )?;
                                    } else {
                                        window.eval(
                                            "window.__A7MC_V2_SHOW__ = true; window.dispatchEvent(new Event('a7mc:v2-show'));",
                                        )?;
                                    }
                                    set_v2_shell(&window, shell_open)?;
                                }
                                Ok(())
                            })
                            .and_then(|_| {
                                if visibility_changed {
                                    show_without_focus(&window)
                                } else {
                                    Ok(())
                                }
                            })
                    } else {
                        set_v2_cursor_ignore(&window, true)
                            .and_then(|_| window.set_always_on_top(false))
                            .and_then(|_| window.hide())
                    };

                    if result.is_ok() {
                        if visibility_changed || !should_show {
                            applied_topmost = Some(if should_show { topmost } else { false });
                        }
                        if let Some(bounds) = next_bounds {
                            placed_bounds = Some(bounds);
                        }
                        if visibility_changed {
                            visible = Some(should_show);
                            if !should_show {
                                cursor_ignored = Some(true);
                            }
                        }
                    }
                }

                if should_show && applied_topmost != Some(topmost)
                    && window.set_always_on_top(topmost).is_ok()
                {
                    applied_topmost = Some(topmost);
                }

                if should_show {
                    let should_ignore = next_cursor_ignore(
                        cursor_ignored,
                        mouse_button_down(),
                        hits_frame,
                    );

                    if cursor_ignored != Some(should_ignore) {
                        if set_v2_cursor_ignore(&window, should_ignore).is_ok() {
                            cursor_ignored = Some(should_ignore);
                            if !should_ignore {
                                release_cursor();
                            }
                        }
                    }
                    if topmost {
                        let _ = keep_v2_above_overlay(&window);
                    }
                }

                thread::sleep(Duration::from_millis(16));
            }
        });
}

fn set_v2_shell(window: &WebviewWindow, open: bool) -> tauri::Result<()> {
    let event = if open {
        "a7mc:v2-shell-open"
    } else {
        "a7mc:v2-shell-close"
    };
    let script = format!(
        "window.__A7MC_V2_SHELL_OPEN__ = {open}; window.dispatchEvent(new Event('{event}'));"
    );

    window.eval(&script)
}

fn v2_target_bounds(target: HWND) -> tauri::Result<(i32, i32, i32, i32)> {
    let info = v2_monitor(target)?;
    let mut target_rect = Default::default();
    unsafe {
        GetWindowRect(target, &mut target_rect)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(target_surface_bounds(&info, &target_rect))
}

fn drop_v2_window(window: &WebviewWindow, state: &V2DockState) -> tauri::Result<()> {
    let info = v2_monitor(window.hwnd()?)?;
    let (x, y, width, height) = work_area_bounds(&info);

    place_v2(window, x, y, width, height)?;
    window.set_closable(true)?;
    state.set_docked();
    let preferred_topmost = window.app_handle().state::<SharedState>().read(|current| {
        current.settings.application.preferences.interface.always_on_top
    });
    window.set_always_on_top(preferred_topmost)?;
    window.eval(
        "window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));",
    )
}

fn v2_monitor(target: HWND) -> tauri::Result<MONITORINFO> {
    let monitor = unsafe { MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(monitor, &mut info)
            .ok()
            .map_err(|error| std::io::Error::other(error.to_string()))?;
    }

    Ok(info)
}

fn place_v2(window: &WebviewWindow, x: i32, y: i32, width: i32, height: i32) -> tauri::Result<()> {
    unsafe {
        SetWindowPos(
            window.hwnd()?,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    Ok(())
}

fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

pub(crate) fn apply_streamproof(app: &tauri::AppHandle, state: &SharedState) {
    let requested = state.read(|current| current.settings.application.security.stream_proof);
    let menu = app
        .get_webview_window("main")
        .map(|window| {
            let menu_requested = requested && !is_v2_dock(&window);
            crate::platform::streamproof::apply(&window, menu_requested)
        })
        .unwrap_or_else(|| AffinityStatus {
            requested,
            applied: false,
            affinity: 0,
            error: Some("menu window is unavailable".to_string()),
        });
    let overlay = app
        .get_window("overlay")
        .map(|window| crate::platform::streamproof::apply(&window, requested))
        .unwrap_or_else(|| AffinityStatus {
            requested,
            applied: false,
            affinity: 0,
            error: Some("overlay window is unavailable".to_string()),
        });
    let notifications = app
        .get_webview_window("notifications")
        .map(|window| crate::platform::streamproof::apply(&window, requested))
        .unwrap_or_else(|| AffinityStatus {
            requested,
            applied: false,
            affinity: 0,
            error: Some("notification window is unavailable".to_string()),
        });
    state.update(|current| {
        current.streamproof.menu = menu;
        current.streamproof.notifications = notifications;
        current.streamproof.overlay = overlay;
    });
}

pub(crate) fn apply_stealth(state: &SharedState) {
    let hidden = state.read(|current| current.settings.application.security.stealth_mode);
    let console = unsafe { GetConsoleWindow() };
    if !console.is_invalid() {
        unsafe {
            let _ = ShowWindow(console, if hidden { SW_HIDE } else { SW_SHOW });
        }
    }
}
