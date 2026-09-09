use super::*;

pub(crate) fn poll_runtime_menu(manage_menu: bool, poll: impl FnOnce() -> Option<bool>) -> bool {
    manage_menu.then(poll).flatten().unwrap_or(false)
}

pub(crate) fn toggle_menu(
    app: &AppHandle,
    state: &SharedState,
    allowed: bool,
    settings: &AppSettings,
    sample: HotkeySample,
) -> Option<bool> {
    let keybinds = &settings.application.preferences.keybinds;
    if !allowed
        || state.input_captured()
        || !keybinds.global_shortcuts
        || !keybinds.menu_key_enabled
    {
        return None;
    }
    let open = match keybinds.menu_key_mode {
        FeatureMode::Toggle if sample.menu_pressed => state.update(|current| {
            current.menu_open = !current.menu_open;
            current.menu_open
        }),
        FeatureMode::Hold => {
            let changed = state.update(|current| {
                let changed = current.menu_open != sample.menu_down;
                current.menu_open = sample.menu_down;
                changed
            });
            if !changed {
                return None;
            }
            sample.menu_down
        }
        FeatureMode::Toggle => return None,
    };
    emit(app, state);
    if keybinds.menu_key_notify {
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
        if now.duration_since(*lost_at) >= __focus_grace {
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
        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        }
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
    renderer_ready: bool,
    visible: &mut bool,
) {
    let capture_ready = state.read(|current| {
        let requested = current.settings.application.security.stream_proof;
        capture_ready(requested, &current.streamproof.overlay)
    });
    let should_show = should_show_overlay_surface(requested_visible, capture_ready, renderer_ready);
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

fn should_show_overlay_surface(
    requested_visible: bool,
    capture_ready: bool,
    renderer_ready: bool,
) -> bool {
    requested_visible && capture_ready && renderer_ready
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
                    current.connection != ConnectionStatus::Attached || current.error.is_some();
                current.connection = ConnectionStatus::Attached;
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

pub(crate) fn emit_player_mods(app: &AppHandle, receipt: &PlayerModsStateDto) {
    let state = app.state::<SharedState>();
    let changed = state.update(|current| {
        let mut comparable = receipt.clone();
        comparable.updated_at_ms = current.player_mods_state.updated_at_ms;
        let changed = current.player_mods_state != comparable;
        if !changed {
            return false;
        }
        current.player_mods_state.clone_from(receipt);
        true
    });
    if changed {
        emit(app, &state);
    }
    let _ = app.emit("app://player-mods-state", receipt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_window_does_not_compete_for_the_menu_key() {
        let mut polls = 0;

        let focused = poll_runtime_menu(false, || {
            polls += 1;
            Some(true)
        });

        assert!(!focused);
        assert_eq!(polls, 0);

        let mut settings = AppSettings::default();
        let keybinds = &mut settings.application.preferences.keybinds;
        keybinds.menu_keybind = 45;
        keybinds.panic_keybind = 46;
        let mut hotkeys = HotkeyState::default();
        let mut keys = Vec::new();

        let first = hotkeys.sample_with(&settings, false, |key| {
            keys.push(key);
            false
        });
        assert_eq!(keys, vec![46]);
        assert!(!first.menu_pressed);
        assert!(!first.panic_pressed);

        let pressed = hotkeys.sample_with(&settings, false, |key| {
            keys.push(key);
            key == 46
        });

        assert_eq!(keys, vec![46, 46]);
        assert!(!pressed.menu_pressed);
        assert!(pressed.panic_pressed);
    }

    #[test]
    fn v2_owned_menu_still_samples_a_matching_panic_key() {
        let mut settings = AppSettings::default();
        let keybinds = &mut settings.application.preferences.keybinds;
        keybinds.menu_keybind = 45;
        keybinds.panic_keybind = 45;
        let mut hotkeys = HotkeyState::default();
        let mut polls = 0;

        hotkeys.sample_with(&settings, false, |_| {
            polls += 1;
            false
        });
        let pressed = hotkeys.sample_with(&settings, false, |_| {
            polls += 1;
            true
        });

        assert_eq!(polls, 2);
        assert!(!pressed.menu_pressed);
        assert!(pressed.panic_pressed);
    }

    #[test]
    fn overlay_stays_hidden_until_a_matching_frame_was_presented() {
        assert!(!should_show_overlay_surface(true, true, false));
        assert!(!should_show_overlay_surface(true, false, true));
        assert!(should_show_overlay_surface(true, true, true));
        assert!(!should_show_overlay_surface(false, true, true));
    }
}
