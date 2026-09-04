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
