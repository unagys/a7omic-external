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
