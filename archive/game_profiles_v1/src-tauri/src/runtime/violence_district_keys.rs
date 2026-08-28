use super::*;

pub(crate) fn update_violence_district_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {
    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let result = {
        let current = Arc::make_mut(&mut settings_snapshot);
        let settings = &mut current.violence_district;
        let aimbot = keyed_feature_active(
            &mut settings.aim.enabled,
            settings.aim.keybind,
            settings.aim.mode,
            &mut keys.universal_aimbot,
            settings.aim.notify,
            "Violence District Aimbot",
            &mut notices,
            &mut state_changed,
        );
        let prediction = keyed_feature_active(
            &mut settings.aim.prediction_enabled,
            settings.aim.prediction_keybind,
            settings.aim.prediction_mode,
            &mut keys.universal_aimbot_prediction,
            settings.aim.prediction_notify,
            "Violence District Prediction",
            &mut notices,
            &mut state_changed,
        );
        let (walkspeed, jump_power, camera_fov, noclip, fly, spinbot) = {
            let player = &mut settings.player_mods;
            (
                bound_feature_active(
                    &mut player.walkspeed.binding,
                    &mut keys.universal_walkspeed,
                    "VD Walkspeed",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut player.jump_power.binding,
                    &mut keys.universal_jump_power,
                    "VD Jump Power",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut player.camera_fov.binding,
                    &mut keys.universal_camera_fov,
                    "VD Camera FOV",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut player.noclip,
                    &mut keys.universal_noclip,
                    "VD Noclip",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut player.fly.binding,
                    &mut keys.universal_fly,
                    "VD Fly",
                    &mut notices,
                    &mut state_changed,
                ),
                bound_feature_active(
                    &mut player.spinbot.binding,
                    &mut keys.universal_spinbot,
                    "VD Spinbot",
                    &mut notices,
                    &mut state_changed,
                ),
            )
        };
        let player = &settings.player_mods;
        let mods = PlayerModsSettings {
            walkspeed_enabled: walkspeed,
            walkspeed: player.walkspeed.value,
            jump_power_enabled: jump_power,
            jump_power: player.jump_power.value,
            camera_fov_enabled: camera_fov,
            camera_fov_degrees: player.camera_fov.value,
            noclip_enabled: noclip,
            fly_enabled: fly,
            fly_speed: player.fly.value,
            spinbot_enabled: spinbot,
            spinbot_speed: player.spinbot.value,
        };
        (
            UniversalActivity {
                aimbot,
                aimbot_prediction: prediction,
                aimbot_shake: false,
                silent_aim: false,
                silent_aim_prediction: false,
                triggerbot: false,
                triggerbot_prediction: false,
            },
            mods,
        )
    };
    if state_changed {
        let revision = state.replace_settings((*settings_snapshot).clone());
        keys.settings_revision = Some(revision);
        if let Err(error) = settings_snapshot.save() {
            state.update(|current| {
                current.error = Some(format!("failed to save Violence District toggle: {error}"));
            });
        }
        emit(app, state);
    }
    keys.settings = Some(settings_snapshot.clone());
    for notice in notices {
        emit_feature_notice(app, state, notice);
    }
    (result.0, result.1, settings_snapshot)
}
