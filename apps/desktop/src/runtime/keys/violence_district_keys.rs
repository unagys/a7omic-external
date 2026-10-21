use super::*;
use super::toggle_delta::ViolenceDistrictToggles;

pub(crate) fn update_violence_district_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {

    update_violence_district_keys_inner(app, state, keys, true)

}

fn update_violence_district_keys_inner(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
    retry: bool,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {

    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let base_revision = keys.settings_revision;
    let before = ViolenceDistrictToggles::capture(&settings_snapshot);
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

        let (conflicted, revision) = state
            .edit_settings(|current, _, current_revision| {

                before.apply(&settings_snapshot, current);
                Ok(base_revision != Some(current_revision))

            })
            .expect("Violence District toggle cannot fail");
        let (latest_revision, latest_settings) =
            state.read(|current| (current.settings_revision, current.settings.clone()));
        keys.settings_revision = Some(latest_revision);
        settings_snapshot = Arc::new(latest_settings);
        emit(app, state);

        if conflicted || latest_revision != revision {

            keys.settings = Some(settings_snapshot.clone());
            if retry {
                return update_violence_district_keys_inner(app, state, keys, false);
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
