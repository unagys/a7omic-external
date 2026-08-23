use super::*;

pub(crate) fn update_universal_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (UniversalActivity, PlayerModsSettings, AppSettings) {
    let mut notices = Vec::new();
    let mut state_changed = false;
    let result = state.update(|current| {
        let aimbot = {
            let settings = &mut current.settings.universal.aimbot;
            keyed_feature_active(
                &mut settings.enabled,
                settings.keybind,
                settings.mode,
                &mut keys.universal_aimbot,
                settings.notify,
                "Universal Aimbot",
                &mut notices,
                &mut state_changed,
            )
        };
        let aimbot_prediction = {
            let settings = &mut current.settings.universal.aimbot;
            keyed_feature_active(
                &mut settings.prediction_enabled,
                settings.prediction_keybind,
                settings.prediction_mode,
                &mut keys.universal_aimbot_prediction,
                settings.prediction_notify,
                "Universal Aimbot Prediction",
                &mut notices,
                &mut state_changed,
            )
        };
        let aimbot_shake = {
            let settings = &mut current.settings.universal.aimbot;
            keyed_feature_active(
                &mut settings.shake_enabled,
                settings.shake_keybind,
                settings.shake_mode,
                &mut keys.universal_aimbot_shake,
                settings.shake_notify,
                "Universal Aimbot Shake",
                &mut notices,
                &mut state_changed,
            )
        };
        let triggerbot = {
            let settings = &mut current.settings.universal.triggerbot;
            keyed_feature_active(
                &mut settings.enabled,
                settings.keybind,
                settings.mode,
                &mut keys.universal_triggerbot,
                settings.notify,
                "Universal Triggerbot",
                &mut notices,
                &mut state_changed,
            )
        };
        let triggerbot_prediction = {
            let settings = &mut current.settings.universal.triggerbot;
            keyed_feature_active(
                &mut settings.prediction_enabled,
                settings.prediction_keybind,
                settings.prediction_mode,
                &mut keys.universal_triggerbot_prediction,
                settings.prediction_notify,
                "Universal Triggerbot Prediction",
                &mut notices,
                &mut state_changed,
            )
        };
        let (walkspeed, jump_power, camera_fov, noclip, fly, spinbot) = {
            let settings = &mut current.settings.universal.player_mods;
            (
                bound_feature_active(
                    &mut settings.walkspeed.binding,
                    &mut keys.universal_walkspeed,
                    "Universal Walkspeed",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut settings.jump_power.binding,
                    &mut keys.universal_jump_power,
                    "Universal Jump Power",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut settings.camera_fov.binding,
                    &mut keys.universal_camera_fov,
                    "Universal Camera FOV",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut settings.noclip,
                    &mut keys.universal_noclip,
                    "Universal Noclip",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut settings.fly.binding,
                    &mut keys.universal_fly,
                    "Universal Fly",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut settings.spinbot.binding,
                    &mut keys.universal_spinbot,
                    "Universal Spinbot",
                    &mut notices,
                    &mut state_changed,
                ),
            )
        };
        let settings = &current.settings.universal.player_mods;
        let player_mods = PlayerModsSettings {
            walkspeed_enabled: walkspeed,
            walkspeed: settings.walkspeed.value,
            jump_power_enabled: jump_power,
            jump_power: settings.jump_power.value,
            camera_fov_enabled: camera_fov,
            camera_fov_degrees: settings.camera_fov.value,
            noclip_enabled: noclip,
            fly_enabled: fly,
            fly_speed: settings.fly.value,
            spinbot_enabled: spinbot,
            spinbot_speed: settings.spinbot.value,
        };
        (
            UniversalActivity {
                aimbot,
                aimbot_prediction,
                aimbot_shake,
                triggerbot,
                triggerbot_prediction,
            },
            player_mods,
            current.settings.clone(),
        )
    });
    if state_changed {
        if let Err(error) = result.2.save() {
            state.update(|current| {
                current.error = Some(format!("failed to save Universal feature toggle: {error}"));
            });
        }
        emit(app, state);
    }
    for notice in notices {
        let _ = app.emit("app://feature-notice", notice);
    }
    result
}
