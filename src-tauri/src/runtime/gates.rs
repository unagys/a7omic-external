use super::*;

pub(crate) fn bound_feature_active(
    settings: &mut BoundFeatureSettings,
    previous_down: &mut bool,
    label: &'static str,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
) -> bool {
    keyed_feature_active(
        &mut settings.enabled,
        settings.keybind,
        settings.mode,
        previous_down,
        settings.notify,
        label,
        notices,
        state_changed,
    )
}

pub(crate) fn ui_toggle_active(enabled: bool, previous_down: &mut bool) -> bool {
    *previous_down = false;
    enabled
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn keyed_feature_active(
    enabled: &mut bool,
    keybind: u16,
    mode: FeatureMode,
    previous_down: &mut bool,
    notify: bool,
    label: &'static str,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
) -> bool {
    if keybind == 0 {
        *previous_down = false;
        return *enabled;
    }
    feature_active(
        enabled,
        mode,
        key_down(keybind),
        previous_down,
        notify,
        label,
        notices,
        state_changed,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn feature_active(
    enabled: &mut bool,
    mode: FeatureMode,
    down: bool,
    previous_down: &mut bool,
    notify: bool,
    label: &'static str,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
) -> bool {
    let pressed = down && !*previous_down;
    let released = !down && *previous_down;
    *previous_down = down;
    match mode {
        FeatureMode::Toggle => {
            if pressed {
                *enabled = !*enabled;
                *state_changed = true;
                if notify {
                    notices.push(FeatureNoticeDto {
                        label: label.to_string(),
                        enabled: *enabled,
                    });
                }
            }
            *enabled
        }
        FeatureMode::Hold => {
            let active = *enabled && down;
            if notify && *enabled && (pressed || released) {
                notices.push(FeatureNoticeDto {
                    label: label.to_string(),
                    enabled: active,
                });
            }
            active
        }
    }
}

pub(crate) fn key_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}

pub(crate) fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn combat_error_key(result: Option<&str>) -> Option<String> {
    result
        .filter(|value| !value.starts_with("sent ") && !value.starts_with("batch "))
        .map(str::to_string)
}

pub(crate) fn recording_activity(
    requested: CombatActivity,
    recording: bool,
) -> (CombatActivity, bool) {
    if !recording {
        return (requested, false);
    }
    let live_input = requested.auto_parry
        || requested.triggerbot
        || requested.ability_triggerbot
        || requested.auto_spam
        || requested.manual_spam;
    if live_input {
        return (requested, true);
    }
    (
        CombatActivity {
            auto_parry: true,
            humanizer: requested.humanizer,
            ..Default::default()
        },
        false,
    )
}

pub(crate) fn reset_combat_event(
    app: &AppHandle,
    state: &mut CombatStateDto,
    emitted_owner: &mut CombatOwner,
    emitted_error: &mut Option<String>,
) {
    if state.owner == CombatOwner::None
        && state.activity == CombatActivity::default()
        && state.detector_state == "idle"
        && state.last_input_result.is_none()
    {
        return;
    }
    *state = CombatStateDto::default();
    *emitted_owner = CombatOwner::None;
    *emitted_error = None;
    let _ = app.emit("app://combat-state", &*state);
}
