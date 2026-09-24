use std::mem::size_of;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    SetWindowPos, ShowWindow,
};

use crate::state::SharedState;

use super::v2_window_native::{
    cursor_hits_frame, focus_menu, is_app_focused, mouse_button_down, release_cursor,
    set_v2_cursor_ignore, set_v2_topmost,
};
pub(crate) use super::v2_window_state::{V2DockState, V2HitRegion};
use super::v2_window_state::{
    V2WindowMode, can_toggle_v2_shell, compact_bounds, current_visibility, next_cursor_ignore,
    next_v2_shell_state, requested_v2_shell_state, should_close_v2_shell, should_show_v2_window,
    should_sync_bounds, should_sync_visibility, should_topmost_v2_window, target_surface_bounds,
    update_v2_focus_gate, work_area_bounds,
};

const __v2_dock_title: &str = "A7OMIC External";
const __v2_focus_grace: Duration = Duration::from_millis(500);

mod __security {

    use tauri::Manager;
    use windows::Win32::System::Console::GetConsoleWindow;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOW, ShowWindow};

    use crate::state::{AffinityStatus, SharedState};

    use super::is_v2_dock;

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
}
pub(crate) use __security::{apply_stealth, apply_streamproof};
mod __cadence {

    use std::thread;
    use std::time::{Duration, Instant};

    use crate::shared::timer::HighResolutionTimer;

    const __refresh_interval: Duration = Duration::from_secs(1);

    pub(super) struct V2Cadence {
        deadline: Instant,
        interval: Duration,
        refreshed_at: Instant,
        timer: Option<HighResolutionTimer>,
    }

    impl V2Cadence {
        pub(super) fn new() -> Self {
            let now = Instant::now();
            Self {
                deadline: now,
                interval: crate::runtime::display_frame_interval(),
                refreshed_at: now,
                timer: HighResolutionTimer::new(),
            }
        }

        pub(super) fn wait(&mut self) {
            let now = Instant::now();
            if now.duration_since(self.refreshed_at) >= __refresh_interval {
                self.refreshed_at = now;
                let interval = crate::runtime::display_frame_interval();
                if interval != self.interval {
                    self.interval = interval;
                    self.deadline = now;
                }
            }
            self.deadline += self.interval;
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.deadline = Instant::now();
            } else if let Some(timer) = self.timer.as_ref() {
                timer.wait(remaining);
            } else {
                thread::sleep(remaining);
            }
        }
    }
}

pub(crate) fn is_v2_dock(window: &WebviewWindow) -> bool {
    window.title().is_ok_and(|title| title == __v2_dock_title)
}

pub(crate) fn sync_v2_window(
    window: &WebviewWindow,
    dock_state: &V2DockState,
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
    let (x, y, width, height) = compact_bounds(&info, requested_width, requested_height);

    let login_locked = mode == V2WindowMode::Login;

    dock_state.set_compact(mode);
    window
        .set_closable(!login_locked)
        .map_err(|error| error.to_string())?;
    window
        .set_always_on_top(login_locked)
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
        .name("a7omic-v2-drop".to_string())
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
        .name("a7omic-v2-ui".to_string())
        .spawn(move || {
            let mut visible = None;
            let mut cursor_ignored = None;
            let mut armed = false;
            let mut focus_lost_at = None;
            let mut last_target = None;
            let mut placed_bounds = None;
            let mut shell_open = state.read(|current| current.menu_open);
            let mut focus_shell = shell_open;
            let mut sampled_menu_key = 0;
            let mut menu_key_was_down = false;
            let mut minimize_on_ready = state.read(|current| current.settings.application.preferences.behavior.start_minimized);
            let mut applied_topmost = None;
            let mut cadence = __cadence::V2Cadence::new();

            while !state.is_cancelled() {
                let now = Instant::now();
                let boot_complete = dock_state.boot_complete.load(Ordering::Acquire);
                if minimize_on_ready && boot_complete {
                    minimize_on_ready = false;
                    match set_v2_shell(&window, false).and_then(|_| window.minimize()) {
                        Ok(()) => {
                            shell_open = false;
                            focus_shell = false;
                            state.update(|current| current.menu_open = false);
                        }
                        Err(error) => eprintln!("start minimized failed: {error}"),
                    }
                }
                let mut minimized = window.is_minimized().unwrap_or(false);
                let target = crate::platform::process::target_foreground_window();
                let target_focused = target.is_some();
                super::radar_window::sync_focus(window.app_handle(), target_focused);
                let app_focused = is_app_focused(&window);

                if target_focused {
                    last_target = target;
                }
                let hits_frame = cursor_hits_frame(&window, &dock_state).unwrap_or(false);
                let focus_allowed = update_v2_focus_gate(
                    target_focused,
                    app_focused,
                    now,
                    __v2_focus_grace,
                    &mut armed,
                    &mut focus_lost_at,
                );

                let input_captured = state.input_captured();
                let (capture_ready, menu_open, menu_key, menu_mode, menu_notify, always_on_top) = state.read(|current| {
                    let keybinds = &current.settings.application.preferences.keybinds;

                    (
                        !current.streamproof.menu.requested && current.streamproof.menu.applied,
                        current.menu_open,
                        if keybinds.global_shortcuts && keybinds.menu_key_enabled {
                            keybinds.menu_keybind
                        } else {
                            0
                        },
                        keybinds.menu_key_mode,
                        keybinds.menu_key_notify,
                        current.settings.application.preferences.interface.always_on_top,
                    )
                });
                let menu_key_state = if menu_key == 0 {
                    0
                } else {
                    unsafe { GetAsyncKeyState(menu_key as i32) as u16 }
                };
                let menu_key_down = menu_key_state & 0x8000 != 0;
                let menu_key_changed = sampled_menu_key != menu_key;
                if menu_key_changed {
                    sampled_menu_key = menu_key;
                    menu_key_was_down = menu_key_down;
                }
                let menu_key_pressed = !menu_key_changed && menu_key_state & 0x0001 != 0;
                let compact = dock_state.is_compact();
                let login_locked = dock_state.locks_login_window();
                let boot_complete = dock_state.boot_complete.load(Ordering::Acquire);
                let topmost = should_topmost_v2_window(login_locked, boot_complete);

                if shell_open
                    && (!menu_open || should_close_v2_shell(compact, shell_open, focus_allowed))
                    && set_v2_shell(&window, false).is_ok()
                {
                    shell_open = false;
                    focus_shell = false;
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
                let toggle_allowed = can_toggle_v2_shell(compact, focus_allowed, capture_ready);

                if let Some(next_open) = next_v2_shell_state(
                    shell_open,
                    menu_key_down,
                    menu_key_pressed,
                    menu_mode,
                    toggle_allowed,
                    &mut menu_key_was_down,
                ) && set_v2_shell(&window, next_open).is_ok()
                {
                    shell_open = next_open;
                    focus_shell = next_open;
                    state.update(|current| current.menu_open = next_open);
                    let _ = window.app_handle().emit("app://state", state.snapshot());
                    if menu_notify {
                        crate::runtime::emit_menu_notice(window.app_handle(), &state, next_open);
                    }
                    if next_open {
                        visible = None;
                        minimized = false;
                    }
                }
                let should_show =
                    !minimized && should_show_v2_window(compact, shell_open, focus_allowed, capture_ready);
                let next_bounds = if should_show {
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
                            .and_then(|_| set_v2_topmost(&window, false))
                            .and_then(|_| if minimized { Ok(()) } else { window.hide() })
                    };

                    if result.is_ok() {
                        if visibility_changed || !should_show {
                            applied_topmost = Some(should_show && topmost);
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

                if should_show {
                    if focus_shell && visible == Some(true) {
                        focus_shell = false;
                        match focus_menu(&window) {
                            Ok(()) => cursor_ignored = Some(false),
                            Err(error) => eprintln!("v2 menu cursor release failed: {error}"),
                        }
                    }
                    if applied_topmost != Some(topmost) && set_v2_topmost(&window, topmost).is_ok() {
                        applied_topmost = Some(topmost);
                    }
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

                cadence.wait();
            }
        });
}

fn set_v2_shell(window: &WebviewWindow, open: bool) -> tauri::Result<()> {
    if open && window.is_minimized()? {
        window.unminimize()?;
    }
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
    window.set_closable(true)?;
    let always_on_top = window.app_handle().state::<SharedState>().read(|current| {
        current
            .settings
            .application
            .preferences
            .interface
            .always_on_top
    });
    set_v2_topmost(window, always_on_top)?;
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
