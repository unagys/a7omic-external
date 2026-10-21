use std::io::Write as _;

use super::*;

mod publication;

pub(crate) use publication::{emit, record_runtime_result, sync_staff_notices};

pub(crate) fn poll_runtime_menu(manage_menu: bool, poll: impl FnOnce() -> Option<bool>) -> bool {

    manage_menu.then(poll).flatten().unwrap_or(false)

}

pub(crate) fn toggle_menu(app: &AppHandle, state: &SharedState, allowed: bool, key: &mut MenuKey) -> Option<bool> {

    let (settings, open) =
        state.read(|current| (current.settings.application.preferences.keybinds.clone(), current.menu_open));

    let captured = crate::app::shortcut_capture::input_captured() && is_app_focused();
    let allowed = allowed && !captured;

    if key.poll_panic(&settings, allowed, key_down) {

        let app = app.clone();
        let state = state.clone();
        let notify = settings.panic_key_notify;
        let was_active =
            state.read(|current| current.connection == ConnectionStatus::Attached || current.selected_game.is_some());

        let _ = std::thread::Builder::new().name("fatomic-panic-stop".to_string()).spawn(move || {

            if app.state::<AuthControl>().require_active().is_err() {
                return;
            }
            if app.state::<RuntimeControl>().eject_game().is_ok() {

                crate::app::commands::confirm_panic_stop(&app, &state, was_active);
                if notify {
                    emit_feature_notice(
                        &app,
                        &state,
                        FeatureNoticeDto { label: "Panic stop".to_string(), enabled: false },
                    );
                }

            }

        });

    }

    let open = key.poll(&settings, open, allowed, key_down)?;

    state.update(|current| current.menu_open = open);
    emit(app, state);

    if settings.menu_key_notify {
        emit_feature_notice(app, state, FeatureNoticeDto { label: "Menu".to_string(), enabled: open });
    }

    Some(open)

}

impl MenuKey {
    fn poll(
        &mut self,
        settings: &crate::settings::KeybindSettings,
        open: bool,
        allowed: bool,
        read_key: impl FnOnce(u16) -> bool,
    ) -> Option<bool> {

        if self.keybind != settings.menu_keybind {

            self.keybind = settings.menu_keybind;
            self.down = false;

        }

        let enabled = settings.global_shortcuts && settings.menu_key_enabled && self.keybind != 0;
        let down = enabled && read_key(self.keybind);
        let pressed = down && !self.down;

        self.down = down;

        if !allowed || !enabled {
            return None;
        }

        match settings.menu_key_mode {

            FeatureMode::Toggle => pressed.then_some(!open),
            FeatureMode::Hold => (open != down).then_some(down),

        }

    }

    fn poll_panic(
        &mut self,
        settings: &crate::settings::KeybindSettings,
        allowed: bool,
        read_key: impl FnOnce(u16) -> bool,
    ) -> bool {

        if self.panic_keybind != settings.panic_keybind {

            self.panic_keybind = settings.panic_keybind;
            self.panic_down = false;

        }

        let enabled = settings.global_shortcuts && settings.panic_key_enabled && self.panic_keybind != 0;
        let down = enabled && read_key(self.panic_keybind);
        let pressed = down && !self.panic_down;

        self.panic_down = down;

        allowed && pressed

    }
}

pub(crate) fn is_app_focused() -> bool {

    let foreground = unsafe { GetForegroundWindow() };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, Some(&mut pid));
    }

    pid == std::process::id()

}

pub(crate) fn update_focus_gate(
    target_focused: bool,
    menu_focused: bool,
    now: Instant,
    armed: &mut bool,
    focus_lost_at: &mut Option<Instant>,
) -> bool {

    if target_focused {

        *armed = true;
        *focus_lost_at = None;

    } else if menu_focused && *armed {
        *focus_lost_at = None;
    } else if *armed {

        let lost_at = focus_lost_at.get_or_insert(now);
        if now.duration_since(*lost_at) >= focus_grace {

            *armed = false;
            *focus_lost_at = None;

        }

    }

    target_focused || *armed

}

pub(crate) fn sync_menu_visibility(
    window: Option<&WebviewWindow>,
    state: &SharedState,
    allowed: bool,
    focus: bool,
    target: Option<HWND>,
    visible: &mut bool,
) {

    let should_show = allowed
        && state.read(|current| {

            let requested = current.settings.application.security.stream_proof;
            current.menu_open && capture_ready(requested, &current.streamproof.menu)

        });

    let Some(window) = window else {

        *visible = false;
        return;

    };

    if !should_show && !*visible && is_app_focused() {

        let _ = window.set_ignore_cursor_events(true);
        if let Some(target) = target {
            restore_game_focus(target);
        }
        return;

    }

    if should_show != *visible {

        let result = if should_show {
            window.set_ignore_cursor_events(false).and_then(|_| show_menu(window, focus))
        } else {
            window.set_ignore_cursor_events(true).and_then(|_| window.hide())
        };
        if result.is_ok() {

            *visible = should_show;
            if !should_show && let Some(target) = target {
                restore_game_focus(target);
            }

        }

    }

    if should_show && focus {

        let _ = window.set_focus();
        release_cursor();

    }

}

pub(crate) fn restore_game_focus(target: HWND) {

    unsafe {

        let _ = ShowWindow(target, SW_RESTORE);
        let _ = SetForegroundWindow(target);

    }

}

pub(crate) fn release_cursor() {

    // safety: a null rectangle releases the clip and borrows no memory.
    if let Err(error) = unsafe { ClipCursor(None) } {
        let _ = writeln!(std::io::stderr().lock(), "runtime cursor release failed: {error}");
    }

}

pub(crate) fn show_menu(window: &WebviewWindow, focus: bool) -> tauri::Result<()> {

    if focus {
        return window.show();
    }

    let hwnd = window.hwnd()?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    Ok(())

}

pub(crate) fn sync_overlay_visibility(
    window: &Window,
    state: &SharedState,
    requested_visible: bool,
    visible: &mut bool,
) {

    let should_show = requested_visible
        && state.read(|current| {

            let requested = current.settings.application.security.stream_proof;
            capture_ready(requested, &current.streamproof.overlay)

        });

    if should_show == *visible {
        return;
    }

    let result = if should_show { window.show() } else { window.hide() };
    if result.is_ok() {
        *visible = should_show;
    }

}

pub(crate) fn capture_ready(requested: bool, status: &AffinityStatus) -> bool {

    !requested || (status.requested == requested && status.applied)

}

pub(crate) fn sample_fps(
    last_rendered_at: &mut Option<Instant>,
    smoothed_fps: &mut Option<f32>,
    now: Instant,
) -> Option<f32> {

    let previous = last_rendered_at.replace(now)?;
    let elapsed = now.duration_since(previous).as_secs_f32();
    if !(0.001..=0.25).contains(&elapsed) {

        *smoothed_fps = None;
        return None;

    }

    let current = (1.0 / elapsed).clamp(1.0, 1000.0);
    let next = smoothed_fps.map(|average| average * 0.85 + current * 0.15).unwrap_or(current);
    *smoothed_fps = Some(next);

    Some(next)

}

#[cfg(test)]
#[path = "../../tests/unit/runtime/window/inline_tests.rs"]
mod tests;
