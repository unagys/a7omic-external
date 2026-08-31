use super::*;
use crate::settings::UniversalCombatRuntimeMode;

pub(crate) fn update_universal_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
    universal_tools: bool,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {
    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    if !universal_tools {
        keys.settings = Some(settings_snapshot.clone());
        return (
            UniversalActivity::default(),
            PlayerModsSettings::default(),
            settings_snapshot,
        );
    }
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
            current
                .universal
                .combat_v2
                .aimbot
                .targeting
                .prediction
                .enabled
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
            current
                .universal
                .combat_v2
                .silent
                .targeting
                .prediction
                .enabled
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
            current
                .universal
                .combat_v2
                .trigger
                .targeting
                .prediction
                .enabled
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
            jump: if jump_power {
                crate::settings::PlayerJump::Power(settings.jump_power.value)
            } else {
                crate::settings::PlayerJump::Disabled
            },
            clear_stun: false,
            fall_guard_enabled: false,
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
        let settings = (*settings_snapshot).clone();
        match state.commit_settings(keys.settings_revision, |_| Ok((settings, ()))) {
            Ok((revision, ())) => {
                keys.settings_revision = Some(revision);
            }
            Err(error) => {
                state.update(|current| {
                    current.error =
                        Some(format!("failed to save Universal feature toggle: {error}"));
                });
                let current = state.snapshot();
                settings_snapshot = Arc::new(current.settings);
                keys.settings_revision = Some(current.settings_revision);
                keys.settings = Some(settings_snapshot.clone());
                emit(app, state);
                return (
                    UniversalActivity::default(),
                    PlayerModsSettings::default(),
                    settings_snapshot,
                );
            }
        }
        emit(app, state);
    }
    keys.settings = Some(settings_snapshot.clone());
    for notice in notices {
        emit_feature_notice(app, state, notice);
    }
    (result.0, result.1, settings_snapshot)
}
