use super::*;

pub(crate) fn poll_runtime_menu(manage_menu: bool, poll: impl FnOnce() -> Option<bool>) -> bool {
    manage_menu.then(poll).flatten().unwrap_or(false)
}

pub(crate) fn toggle_menu(
    app: &AppHandle,
    state: &SharedState,
    allowed: bool,
    key: &mut MenuKey,
) -> Option<bool> {
    let (settings, open) = state.read(|current| {
        (
            current.settings.application.preferences.keybinds.clone(),
            current.menu_open,
        )
    });
    let captured = crate::app::shortcut_capture::input_captured() && is_app_focused();
    let allowed = allowed && !captured;
    if key.poll_panic(&settings, allowed, key_down) {
        let app = app.clone();
        let state = state.clone();
        let notify = settings.panic_key_notify;
        let was_active = state.read(|current| {
            current.connection == ConnectionStatus::Attached || current.selected_game.is_some()
        });
        let _ = std::thread::Builder::new()
            .name("fatomic-panic-stop".to_string())
            .spawn(move || {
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
        emit_feature_notice(
            app,
            state,
            FeatureNoticeDto {
                label: "Menu".to_string(),
                enabled: open,
            },
        );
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
        if now.duration_since(*lost_at) >= __FOCUS_GRACE {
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
            window
                .set_ignore_cursor_events(false)
                .and_then(|_| show_menu(window, focus))
        } else {
            window
                .set_ignore_cursor_events(true)
                .and_then(|_| window.hide())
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
    unsafe {
        let _ = ClipCursor(None);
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
    let result = if should_show {
        window.show()
    } else {
        window.hide()
    };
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
    let next = smoothed_fps
        .map(|average| average * 0.85 + current * 0.15)
        .unwrap_or(current);
    *smoothed_fps = Some(next);
    Some(next)
}

pub(crate) fn sync_staff_notices(
    app: &AppHandle,
    state: &SharedState,
    session: &EngineSession,
    enabled: bool,
    announced: &mut HashSet<String>,
) {
    if !enabled {
        announced.clear();
        return;
    }
    let current = session.staff_names().into_iter().collect::<HashSet<_>>();
    for name in current.difference(announced) {
        let hide_identity = state.read(|current| {
            let security = &current.settings.application.security;
            security.streamer_mode
                || security.hide_player_identity
                || !security.sensitive_notification_previews
        });
        emit_feature_notice(
            app,
            state,
            FeatureNoticeDto {
                label: if hide_identity {
                    "Staff signal detected".to_string()
                } else {
                    format!("Staff signal detected: {name}")
                },
                enabled: true,
            },
        );
    }
    *announced = current;
}

pub(crate) fn record_runtime_result(
    app: &AppHandle,
    state: &SharedState,
    result: Result<(), String>,
) {
    match result {
        Ok(()) => {
            let changed = state.update(|current| {
                let changed =
                    current.connection != ConnectionStatus::Attached || current.error.is_some() || current.panic_stopped;
                current.connection = ConnectionStatus::Attached;
                current.panic_stopped = false;
                current.error = None;
                changed
            });
            if changed {
                emit(app, state);
            }
        }
        Err(error) => {
            let changed = state.update(|current| {
                let changed = current.error.as_deref() != Some(&error);
                current.connection = ConnectionStatus::Error;
                current.error = Some(error);
                changed
            });
            if changed {
                emit(app, state);
            }
        }
    }
}

pub(crate) fn emit(app: &AppHandle, state: &SharedState) {
    let _ = app.emit("app://state", state.snapshot());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::KeybindSettings;

    #[test]
    fn menu_hotkey_uses_the_selected_key_and_toggles_once_per_press() {
        let mut key = MenuKey::default();
        let mut settings = KeybindSettings {
            menu_keybind: 0x76,
            ..Default::default()
        };
        let mut open = false;

        for (down, expected) in [
            (true, Some(true)),
            (true, None),
            (false, None),
            (true, Some(false)),
        ] {
            let next = key.poll(&settings, open, true, |keybind| {
                assert_eq!(keybind, 0x76);
                down
            });

            assert_eq!(next, expected);
            if let Some(next) = next {
                open = next;
            }
        }
        settings.menu_keybind = 6;
        assert_eq!(
            key.poll(&settings, open, true, |keybind| keybind == 6),
            Some(true)
        );
    }

    #[test]
    fn menu_hotkey_hold_closes_on_release() {
        let mut key = MenuKey::default();
        let settings = KeybindSettings {
            menu_key_mode: FeatureMode::Hold,
            ..Default::default()
        };

        assert_eq!(key.poll(&settings, false, true, |_| true), Some(true));
        assert_eq!(key.poll(&settings, true, true, |_| true), None);
        assert_eq!(key.poll(&settings, true, true, |_| false), Some(false));
    }

    #[test]
    fn disabled_or_unbound_menu_hotkeys_do_not_read_input() {
        let mut key = MenuKey::default();
        let mut settings = KeybindSettings {
            menu_key_enabled: false,
            ..Default::default()
        };

        assert_eq!(
            key.poll(&settings, true, true, |_| panic!("disabled input read")),
            None
        );
        settings.menu_key_enabled = true;
        settings.menu_keybind = 0;
        settings.menu_key_mode = FeatureMode::Hold;
        assert_eq!(
            key.poll(&settings, true, true, |_| panic!("unbound input read")),
            None
        );
    }

    #[test]
    fn a_press_outside_the_menu_focus_gate_is_not_replayed() {
        let mut key = MenuKey::default();
        let settings = KeybindSettings::default();

        assert_eq!(key.poll(&settings, false, false, |_| true), None);
        assert_eq!(key.poll(&settings, false, true, |_| true), None);
        assert_eq!(key.poll(&settings, false, true, |_| false), None);
        assert_eq!(key.poll(&settings, false, true, |_| true), Some(true));
    }

    #[test]
    fn panic_key_fires_once_per_press_and_does_not_replay_captured_input() {

        let mut key = MenuKey::default();
        let settings = crate::settings::KeybindSettings::default();

        assert!(!key.poll_panic(&settings, false, |keybind| {
            assert_eq!(keybind, 123);
            true
        }));
        assert!(!key.poll_panic(&settings, true, |_| true));
        assert!(!key.poll_panic(&settings, true, |_| false));
        assert!(key.poll_panic(&settings, true, |_| true));
        assert!(!key.poll_panic(&settings, true, |_| true));

    }

    #[test]
    fn global_shortcuts_disable_menu_and_panic_input() {

        let mut key = MenuKey::default();
        let settings = crate::settings::KeybindSettings {
            global_shortcuts: false,
            ..Default::default()
        };

        assert_eq!(key.poll(&settings, false, true, |_| panic!("menu read")), None);
        assert!(!key.poll_panic(&settings, true, |_| panic!("panic read")));

    }

    #[test]
    fn v2_window_does_not_compete_for_the_menu_key() {
        let mut polls = 0;

        let focused = poll_runtime_menu(false, || {
            polls += 1;
            Some(true)
        });

        assert!(!focused);
        assert_eq!(polls, 0);
    }
}
