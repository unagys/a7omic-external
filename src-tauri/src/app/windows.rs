use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Manager, WebviewWindow};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Console::GetConsoleWindow;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use crate::state::{AffinityStatus, SharedState};

const __V2_DOCK_TITLE: &str = "Fatomic v2 beta";
const __V2_FOCUS_GRACE: Duration = Duration::from_millis(150);
const __V2_DROP_DURATION: Duration = Duration::from_millis(230);
const __V2_SURFACE_HEIGHT: i32 = 176;

#[derive(Clone, Default)]
pub(crate) struct V2DockState {
    boot_complete: Arc<AtomicBool>,
    drop_started: Arc<AtomicBool>,
}

pub(crate) struct SingleInstance(usize);

impl SingleInstance {
    pub(crate) fn acquire() -> Option<Self> {
        let handle = unsafe {
            CreateMutexW(
                None,
                true,
                windows::core::w!("Local\\Fatomic.AutoParry.SingleInstance"),
            )
            .ok()?
        };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return None;
        }
        Some(Self(handle.0 as usize))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(HANDLE(self.0 as *mut _));
        }
    }
}

pub(crate) fn is_v2_dock(window: &WebviewWindow) -> bool {
    window.title().is_ok_and(|title| title == __V2_DOCK_TITLE)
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
            let mut visible = false;
            let mut armed = false;
            let mut focus_lost_at = None;
            let mut last_target = None;

            while !state.is_cancelled() {
                let now = Instant::now();
                let target = crate::platform::process::target_foreground_window();
                let target_focused = target.is_some();
                let app_focused = is_app_focused();

                if target_focused {
                    last_target = target;
                }

                if target_focused {
                    armed = true;
                    focus_lost_at = None;
                } else if app_focused && armed {
                    focus_lost_at = None;
                } else if armed {
                    let lost_at = focus_lost_at.get_or_insert(now);
                    if now.duration_since(*lost_at) >= __V2_FOCUS_GRACE {
                        armed = false;
                        focus_lost_at = None;
                    }
                }

                let capture_ready = state.read(|current| {
                    !current.streamproof.menu.requested && current.streamproof.menu.applied
                });
                let should_show = (target_focused || armed) && capture_ready;

                if should_show != visible {
                    let result = if should_show {
                        target
                            .or(last_target)
                            .map(|target| {
                                if dock_state.boot_complete.load(Ordering::Acquire) {
                                    position_v2_dock(&window, target)
                                } else {
                                    position_v2_loading(&window, target)
                                }
                            })
                            .transpose()
                            .and_then(|_| {
                                if dock_state.boot_complete.load(Ordering::Acquire) {
                                    window.eval(
                                        "window.__A7MC_V2_SHOW__ = true; window.__A7MC_V2_DOCKED__ = true; window.dispatchEvent(new Event('a7mc:v2-docked'));",
                                    )?;
                                } else {
                                    window.eval(
                                        "window.__A7MC_V2_SHOW__ = true; window.dispatchEvent(new Event('a7mc:v2-show'));",
                                    )?;
                                }
                                Ok(())
                            })
                            .and_then(|_| window.set_ignore_cursor_events(false))
                            .and_then(|_| show_without_focus(&window))
                    } else {
                        window
                            .set_ignore_cursor_events(true)
                            .and_then(|_| window.hide())
                    };

                    if result.is_ok() {
                        visible = should_show;
                    }
                }

                thread::sleep(Duration::from_millis(16));
            }
        });
}

fn is_app_focused() -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, Some(&mut pid));
    }
    pid == std::process::id()
}

fn position_v2_dock(window: &WebviewWindow, target: HWND) -> tauri::Result<()> {
    let info = v2_monitor(target)?;
    let work_width = info.rcWork.right - info.rcWork.left;
    let y = info.rcWork.bottom - __V2_SURFACE_HEIGHT;
    place_v2(window, info.rcWork.left, y, work_width, __V2_SURFACE_HEIGHT)
}

fn position_v2_loading(window: &WebviewWindow, target: HWND) -> tauri::Result<()> {
    let info = v2_monitor(target)?;
    let work_width = info.rcWork.right - info.rcWork.left;
    let work_height = info.rcWork.bottom - info.rcWork.top;
    let y = info.rcWork.top + (work_height - __V2_SURFACE_HEIGHT) / 2;
    place_v2(window, info.rcWork.left, y, work_width, __V2_SURFACE_HEIGHT)
}

fn drop_v2_window(window: &WebviewWindow, state: &V2DockState) -> tauri::Result<()> {
    let info = v2_monitor(window.hwnd()?)?;
    let x = info.rcWork.left;
    let start_y = window.outer_position()?.y;
    let end_y = info.rcWork.bottom - __V2_SURFACE_HEIGHT;
    let started_at = Instant::now();

    while started_at.elapsed() < __V2_DROP_DURATION {
        let progress = started_at.elapsed().as_secs_f64() / __V2_DROP_DURATION.as_secs_f64();
        let progress = bezier_ease(progress, 0.4, 0.0, 0.6, 1.0);
        let y = start_y as f64 + (end_y - start_y) as f64 * progress;
        move_v2(window, x, y.round() as i32)?;
        thread::sleep(Duration::from_millis(4));
    }

    move_v2(window, x, end_y)?;
    state.boot_complete.store(true, Ordering::Release);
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

fn move_v2(window: &WebviewWindow, x: i32, y: i32) -> tauri::Result<()> {
    unsafe {
        SetWindowPos(
            window.hwnd()?,
            None,
            x,
            y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSIZE | SWP_NOZORDER,
        )
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    Ok(())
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

fn bezier_ease(progress: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let target = progress.clamp(0.0, 1.0);
    let mut point = target;

    for _ in 0..6 {
        let value = cubic_point(point, x1, x2) - target;
        let slope = cubic_slope(point, x1, x2);
        if slope.abs() < f64::EPSILON {
            break;
        }
        point = (point - value / slope).clamp(0.0, 1.0);
    }

    cubic_point(point, y1, y2)
}

fn cubic_point(point: f64, first: f64, second: f64) -> f64 {
    let inverse = 1.0 - point;
    3.0 * inverse * inverse * point * first
        + 3.0 * inverse * point * point * second
        + point * point * point
}

fn cubic_slope(point: f64, first: f64, second: f64) -> f64 {
    let inverse = 1.0 - point;
    3.0 * inverse * inverse * first
        + 6.0 * inverse * point * (second - first)
        + 3.0 * point * point * (1.0 - second)
}

fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

pub(crate) fn apply_streamproof(app: &tauri::AppHandle, state: &SharedState) {
    let requested = state.read(|current| current.settings.misc.stream_proof);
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
    state.update(|current| {
        current.streamproof.menu = menu;
        current.streamproof.overlay = overlay;
    });
}

pub(crate) fn apply_stealth(state: &SharedState) {
    let hidden = state.read(|current| current.settings.misc.stealth_mode);
    let console = unsafe { GetConsoleWindow() };
    if !console.is_invalid() {
        unsafe {
            let _ = ShowWindow(console, if hidden { SW_HIDE } else { SW_SHOW });
        }
    }
}
