use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Manager, Webview, WebviewWindow};
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};

use crate::shared::timer::HighResolutionTimer;
use crate::state::SharedState;

use super::placement::{place_v2, show_without_focus, v2_target_bounds};
use super::super::v2_window_native::{
    cursor_hits_frame, is_app_focused, is_parent_focused, keep_v2_above_overlay, mouse_button_down, release_cursor,
    set_v2_cursor_ignore,
};
use super::super::v2_window_state::{
    V2DockState, can_toggle_v2_shell, current_visibility, next_cursor_ignore, requested_v2_shell_state,
    should_close_v2_shell, should_show_v2_window, should_sync_bounds, should_sync_visibility, should_topmost_v2_window,
    update_v2_focus_gate,
};

const v2_focus_grace: Duration = Duration::from_millis(500);
const v2_cadence_refresh_interval: Duration = Duration::from_secs(1);
const v2_cancel_check_interval: Duration = Duration::from_millis(8);

pub(crate) fn start_v2_dock_visibility(
    window: WebviewWindow,
    state: SharedState,
    dock_state: V2DockState,
) -> Result<(), String> {

    let focus_window = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(true))
            && let Ok(hwnd) = focus_window.hwnd()
            && unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() }
            && is_parent_focused(hwnd)
        {

            // the event thread hands off before queued keyboard input can reach the parent.
            let webview: &Webview = focus_window.as_ref();
            if let Err(error) = webview.set_focus() {
                eprintln!("v2 webview focus failed: {error}");
            }

        }
    });

    thread::Builder::new()
        .name("fatomic-v2-ui".to_string())
        .spawn(move || {

            let Ok(hwnd) = window.hwnd() else {
                return;
            };
            let webview: &Webview = window.as_ref();
            let overlay = window.app_handle().get_window("overlay").and_then(|overlay| overlay.hwnd().ok());
            let mut observed_order = None;
            let mut visible = None;
            let mut webview_visible = None;
            let mut parent_focus_seen = false;
            let mut cursor_ignored = None;
            let mut armed = false;
            let mut focus_lost_at = None;

            let mut last_target = None;
            let mut placed_bounds = None;
            let mut shell_open = state.read(|current| current.menu_open);
            let mut menu_key = crate::runtime::MenuKey::default();
            let mut applied_topmost = None;

            let timer = HighResolutionTimer::new();
            let mut frame_interval = crate::runtime::display_frame_interval();
            let mut frame_deadline = Instant::now();
            let mut last_cadence_refresh = frame_deadline;

            while !state.is_cancelled() {

                let now = Instant::now();
                let target = crate::platform::process::target_foreground_window();
                let target_focused = target.is_some();
                let app_focused = is_app_focused(hwnd);

                if target_focused {
                    last_target = target;
                }
                let focus_allowed = update_v2_focus_gate(
                    target_focused,
                    app_focused,
                    now,
                    v2_focus_grace,
                    &mut armed,
                    &mut focus_lost_at,
                );

                let capture_ready = state.read(|current| !current.streamproof.menu.requested && current.streamproof.menu.applied);
                let compact = dock_state.is_compact();
                let login_locked = dock_state.locks_login_window();
                let boot_complete = dock_state.boot_complete.load(Ordering::Acquire);
                let preferred_topmost = state.read(|current| current.settings.application.preferences.interface.always_on_top);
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
                let current_visible = current_visibility(visible, Some(unsafe { IsWindowVisible(hwnd).as_bool() }));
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

                            observed_order = None;
                            visible = Some(should_show);
                            if !should_show {
                                cursor_ignored = Some(true);
                            }

                        }

                    }

                }

                // hiding the parent does not update the webview2 controller's visibility.
                let should_show_webview = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
                if webview_visible != Some(should_show_webview) {

                    let result = if should_show_webview { webview.show() } else { webview.hide() };
                    if result.is_ok() {
                        webview_visible = Some(should_show_webview);
                    }

                }

                let parent_focused = should_show_webview && is_parent_focused(hwnd);
                if parent_focused && !parent_focus_seen {

                    // raw parent activation can leave keyboard input outside the webview.
                    let _ = webview.set_focus();

                }
                parent_focus_seen = parent_focused;

                if should_show && applied_topmost != Some(topmost)
                    && window.set_always_on_top(topmost).is_ok()
                {
                    applied_topmost = Some(topmost);
                }

                if should_show {

                    if let Ok(hits_frame) = cursor_hits_frame(hwnd, &dock_state) {

                        let should_ignore = next_cursor_ignore(cursor_ignored, mouse_button_down(), hits_frame);
                        if cursor_ignored != Some(should_ignore) && set_v2_cursor_ignore(&window, should_ignore).is_ok() {

                            // hover only changes hit testing; the foreground game still owns cursor confinement.
                            cursor_ignored = Some(should_ignore);

                        }

                    }

                    if topmost && let Some(overlay) = overlay {
                        let _ = keep_v2_above_overlay(hwnd, overlay, &mut observed_order);
                    }

                }

                let now = Instant::now();
                if now.duration_since(last_cadence_refresh) >= v2_cadence_refresh_interval {

                    last_cadence_refresh = now;
                    let next_interval = crate::runtime::display_frame_interval();
                    if next_interval != frame_interval {

                        frame_interval = next_interval;
                        frame_deadline = now;

                    }

                }
                frame_deadline += frame_interval;
                let now = Instant::now();
                if frame_deadline < now {

                    // skip missed slots without queueing catch-up polls.
                    let interval_ns = frame_interval.as_nanos();
                    let overdue_ns = now.duration_since(frame_deadline).as_nanos();
                    let until_next_ns = interval_ns - overdue_ns % interval_ns;
                    frame_deadline = now + Duration::from_nanos(until_next_ns as u64);

                }
                loop {

                    if state.is_cancelled() {
                        break;
                    }
                    let remaining = frame_deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    let duration = remaining.min(v2_cancel_check_interval);
                    if let Some(timer) = timer.as_ref() {
                        timer.wait(duration);
                    } else {
                        thread::sleep(duration);
                    }

                }

            }

        })
        .map_err(|error| format!("v2 dock worker start failed: {error}"))?;
    Ok(())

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
