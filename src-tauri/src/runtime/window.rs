use super::*;

pub(crate) fn create_overlay_renderer(
    app: &AppHandle,
    state: &SharedState,
    overlay: Arc<Window>,
) -> Option<OverlayRenderer> {
    match pollster::block_on(OverlayRenderer::new(overlay)) {
        Ok(renderer) => Some(renderer),
        Err(error) => {
            state.update(|current| {
                current.error = Some(format!("overlay initialization failed: {error}"));
            });
            emit(app, state);
            None
        }
    }
}

pub(crate) fn toggle_menu(
    app: &AppHandle,
    state: &SharedState,
    allowed: bool,
    key: &mut MenuKey,
) -> Option<bool> {
    let (enabled, keybind, mode, notify) = state.read(|current| {
        (
            current.settings.misc.menu_key_enabled,
            current.settings.misc.menu_keybind,
            current.settings.misc.menu_key_mode,
            current.settings.misc.menu_key_notify,
        )
    });
    if key.keybind != keybind {
        key.keybind = keybind;
        key.down = false;
    }
    let down = enabled && keybind != 0 && key_down(keybind);
    let pressed = down && !key.down;
    key.down = down;
    if !allowed || !enabled {
        return None;
    }
    let open = match mode {
        FeatureMode::Toggle if pressed => state.update(|current| {
            current.menu_open = !current.menu_open;
            current.menu_open
        }),
        FeatureMode::Hold => {
            let changed = state.update(|current| {
                let changed = current.menu_open != down;
                current.menu_open = down;
                changed
            });
            if !changed {
                return None;
            }
            down
        }
        FeatureMode::Toggle => return None,
    };
    emit(app, state);
    if notify {
        let _ = app.emit(
            "app://feature-notice",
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
            let requested = current.settings.misc.stream_proof;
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
            let requested = current.settings.misc.stream_proof;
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
        let _ = app.emit(
            "app://feature-notice",
            FeatureNoticeDto {
                label: format!("Staff signal detected: {name}"),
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
