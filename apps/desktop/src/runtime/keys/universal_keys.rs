use super::*;
use super::toggle_delta::UniversalToggles;
use crate::settings::UniversalCombatRuntimeMode;

pub(crate) fn update_universal_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {

    update_universal_keys_inner(app, state, keys, true)

}

fn update_universal_keys_inner(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
    retry: bool,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {

    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let base_revision = keys.settings_revision;
    let before = UniversalToggles::capture(&settings_snapshot);
    let result = {

        let current = Arc::make_mut(&mut settings_snapshot);
        let use_v2 = current.universal.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2;
        let aimbot = if use_v2 {

            let settings = &mut current.universal.combat_v2.aimbot.binding;
            bound_feature_active(
                settings,
                &mut keys.universal_aimbot,
                "Universal Aimbot",
                &mut notices,
                &mut state_changed,
            )

        } else {

            let settings = &mut current.universal.aimbot;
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
        let aimbot_prediction = if use_v2 {
            current.universal.combat_v2.aimbot.targeting.prediction.enabled
        } else {

            let settings = &mut current.universal.aimbot;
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
        let aimbot_shake = if use_v2 {
            current.universal.combat_v2.aimbot.output.shake_enabled
        } else {

            let settings = &mut current.universal.aimbot;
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
        let silent_aim = if use_v2 {

            let settings = &mut current.universal.combat_v2.silent.binding;
            bound_feature_active(
                settings,
                &mut keys.universal_silent_aim,
                "Universal Silent Aim",
                &mut notices,
                &mut state_changed,
            )

        } else {

            let settings = &mut current.universal.silent_aim;
            keyed_feature_active(
                &mut settings.enabled,
                settings.keybind,
                settings.mode,
                &mut keys.universal_silent_aim,
                settings.notify,
                "Universal Silent Aim",
                &mut notices,
                &mut state_changed,
            )

        };
        let silent_aim_prediction = if use_v2 {
            current.universal.combat_v2.silent.targeting.prediction.enabled
        } else {
            current.universal.silent_aim.prediction_enabled
        };
        let triggerbot = if use_v2 {

            let settings = &mut current.universal.combat_v2.trigger.binding;
            bound_feature_active(
                settings,
                &mut keys.universal_triggerbot,
                "Universal Triggerbot",
                &mut notices,
                &mut state_changed,
            )

        } else {

            let settings = &mut current.universal.triggerbot;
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
        let triggerbot_prediction = if use_v2 {
            current.universal.combat_v2.trigger.targeting.prediction.enabled
        } else {

            let settings = &mut current.universal.triggerbot;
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

            let settings = &mut current.universal.player_mods;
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
        let settings = &current.universal.player_mods;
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
                silent_aim,
                silent_aim_prediction,
                triggerbot,
                triggerbot_prediction,
            },
            player_mods,
        )

    };
    if state_changed {

        let (conflicted, revision) = state
            .edit_settings(|current, _, current_revision| {

                before.apply(&settings_snapshot, current);
                Ok(base_revision != Some(current_revision))

            })
            .expect("Universal toggle cannot fail");
        let (latest_revision, latest_settings) =
            state.read(|current| (current.settings_revision, current.settings.clone()));
        keys.settings_revision = Some(latest_revision);
        settings_snapshot = Arc::new(latest_settings);
        emit(app, state);

        if conflicted || latest_revision != revision {

            keys.settings = Some(settings_snapshot.clone());
            if retry {
                return update_universal_keys_inner(app, state, keys, false);
            }
            return (UniversalActivity::default(), PlayerModsSettings::default(), settings_snapshot);

        }

    }
    keys.settings = Some(settings_snapshot.clone());
    for notice in notices {
        emit_feature_notice(app, state, notice);
    }
    (result.0, result.1, settings_snapshot)

}
