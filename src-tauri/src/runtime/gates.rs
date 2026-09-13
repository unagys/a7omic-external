use super::*;

pub(crate) fn bound_feature_active(
    settings: &mut BoundFeatureSettings,
    key: &mut KeyState,
    label: &'static str,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
    allowed: bool,
) -> bool {
    keyed_feature_active(
        &mut settings.enabled,
        settings.keybind,
        settings.mode,
        key,
        settings.notify,
        label,
        notices,
        state_changed,
        allowed,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn keyed_feature_active(
    enabled: &mut bool,
    keybind: u16,
    mode: FeatureMode,
    key: &mut KeyState,
    notify: bool,
    label: &'static str,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
    allowed: bool,
) -> bool {
    if keybind == 0 {
        *key = KeyState::default();
        return *enabled;
    }
    let down = key_down(keybind);
    if key.keybind != keybind {
        key.keybind = keybind;
        key.down = down;
    }
    feature_active(
        enabled,
        mode,
        down,
        &mut key.down,
        notify,
        label,
        notices,
        state_changed,
        allowed,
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
    allowed: bool,
) -> bool {
    let pressed = down && !*previous_down;
    let released = !down && *previous_down;
    *previous_down = down;
    if !allowed {
        return *enabled && mode == FeatureMode::Toggle;
    }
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

pub(crate) fn action_feature_pressed(
    enabled: bool,
    keybind: u16,
    key: &mut KeyState,
    allowed: bool,
) -> bool {
    let down = keybind != 0 && key_down(keybind);
    action_feature_edge(enabled, keybind, down, key, allowed)
}

fn action_feature_edge(
    enabled: bool,
    keybind: u16,
    down: bool,
    key: &mut KeyState,
    allowed: bool,
) -> bool {
    if key.keybind != keybind {
        key.keybind = keybind;
        key.down = down;
        return false;
    }
    let pressed = enabled && keybind != 0 && allowed && down && !key.down;
    key.down = down;
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_binding_changes_only_on_press_edges() {
        let mut enabled = false;
        let mut previous_down = false;
        let mut notices = Vec::new();
        let mut state_changed = false;
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            false,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            true,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            true,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            false,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            true,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(state_changed);
    }

    #[test]
    fn hold_binding_tracks_key_and_stops_when_shortcuts_are_blocked() {
        let mut enabled = true;
        let mut previous_down = false;
        let mut notices = Vec::new();
        let mut state_changed = false;
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Hold,
            false,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(feature_active(
            &mut enabled,
            FeatureMode::Hold,
            true,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Hold,
            true,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            false,
        ));
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Hold,
            false,
            &mut previous_down,
            false,
            "Mouse Free",
            &mut notices,
            &mut state_changed,
            true,
        ));
        assert!(enabled);
        assert!(!state_changed);
    }

    #[test]
    fn action_binding_fires_once_per_allowed_press() {
        let mut key = KeyState::default();
        assert!(!action_feature_edge(true, 0x54, false, &mut key, true));
        assert!(action_feature_edge(true, 0x54, true, &mut key, true));
        assert!(!action_feature_edge(true, 0x54, true, &mut key, true));
        assert!(!action_feature_edge(true, 0x54, false, &mut key, true));
        assert!(!action_feature_edge(true, 0x54, true, &mut key, false));
        assert!(!action_feature_edge(true, 0x54, true, &mut key, true));
        assert!(!action_feature_edge(false, 0x54, false, &mut key, true));
    }

    #[test]
    fn rebinding_while_a_key_is_down_does_not_fire() {
        let mut key = KeyState {
            down: false,
            keybind: 0x54,
        };
        assert!(!action_feature_edge(true, 0x59, true, &mut key, true));
        assert!(!action_feature_edge(true, 0x59, true, &mut key, true));
        assert!(!action_feature_edge(true, 0x59, false, &mut key, true));
        assert!(action_feature_edge(true, 0x59, true, &mut key, true));
    }
}
