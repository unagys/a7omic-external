use super::*;
use crate::settings::{FeatureMode, PlayerJump, UniversalCombatRuntimeMode};

fn district_parry_activation_key(key: u16) -> u16 {
    if key == 0x02 { 0 } else { key }
}

fn update_player_mod_keys(
    settings: &mut crate::settings::UniversalPlayerModsSettings,
    keys: &mut FeatureKeys,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
    shortcuts_allowed: bool,
) -> PlayerModsSettings {
    let walkspeed = bound_feature_active(
        &mut settings.walkspeed.binding,
        &mut keys.universal_walkspeed,
        "Universal Walkspeed",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let jump_power = bound_feature_active(
        &mut settings.jump_power.binding,
        &mut keys.universal_jump_power,
        "Universal Jump Power",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let infinite_jump = bound_feature_active(
        &mut settings.infinite_jump,
        &mut keys.universal_infinite_jump,
        "Universal Infinite Jump",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let anti_fling = bound_feature_active(
        &mut settings.anti_fling,
        &mut keys.universal_anti_fling,
        "Universal Anti-Fling",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let camera_fov = bound_feature_active(
        &mut settings.camera_fov.binding,
        &mut keys.universal_camera_fov,
        "Universal Camera FOV",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let noclip = bound_feature_active(
        &mut settings.noclip,
        &mut keys.universal_noclip,
        "Universal Noclip",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let fly = bound_feature_active(
        &mut settings.fly.binding,
        &mut keys.universal_fly,
        "Universal Fly",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let spinbot = bound_feature_active(
        &mut settings.spinbot.binding,
        &mut keys.universal_spinbot,
        "Universal Spinbot",
        notices,
        state_changed,
        shortcuts_allowed,
    );
    let float = bound_feature_active(
        &mut settings.float.binding,
        &mut keys.universal_float,
        "Universal Float",
        notices,
        state_changed,
        shortcuts_allowed,
    );

    PlayerModsSettings {
        walkspeed_enabled: walkspeed,
        walkspeed: settings.walkspeed.value,
        walkspeed_floor: false,
        jump: if jump_power {
            PlayerJump::Power(settings.jump_power.value)
        } else {
            PlayerJump::Disabled
        },
        infinite_jump_enabled: infinite_jump,
        anti_fling_enabled: anti_fling,
        clear_stun: false,
        fall_guard_enabled: false,
        camera_fov_enabled: camera_fov,
        camera_fov_degrees: settings.camera_fov.value,
        noclip_enabled: noclip,
        fly_enabled: fly,
        fly_speed: settings.fly.value,
        float_enabled: float && !fly,
        float_height: settings.float.value,
        spinbot_enabled: spinbot,
        spinbot_speed: settings.spinbot.value,
    }
}

pub(crate) fn update_universal_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
    universal_tools: bool,
    silent_aim_only: bool,
    shortcuts_allowed: bool,
    mouse_free_shortcuts_allowed: bool,
    freecam_active: bool,
) -> (UniversalActivity, PlayerModsSettings, Arc<AppSettings>) {
    let freecam_shortcuts = shortcuts_allowed;
    let shortcuts_allowed = shortcuts_allowed && !freecam_active;
    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let previous_bladeball_triggers = keys.bladeball_triggers;
    let result = {
        let current = Arc::make_mut(&mut settings_snapshot);
        let bladeball_eligible = universal_tools
            && state.read(|state| {
                state.connection == ConnectionStatus::Attached
                    && state.target_universe_id == Some(4_777_817_887)
            });
        if bladeball_eligible {
            let blade = &mut current.blade_ball;
            let previous = blade.auto_parry.enabled;
            let ordinary_auto_turn_off = keys.bladeball_triggers[0].observe_binding(
                &blade.triggerbot.binding,
                blade.triggerbot.auto_turn_off_autoparry,
                shortcuts_allowed,
                &mut blade.auto_parry.enabled,
            );
            let ability_auto_turn_off = keys.bladeball_triggers[1].observe_binding(
                &blade.ability_triggerbot.binding,
                blade.ability_triggerbot.auto_turn_off_autoparry,
                shortcuts_allowed,
                &mut blade.auto_parry.enabled,
            );
            let any_auto_turn_off = ordinary_auto_turn_off || ability_auto_turn_off;
            keys.bladeball_triggers[0]
                .restore_auto_turn_off(any_auto_turn_off, &mut blade.auto_parry.enabled);
            keys.bladeball_triggers[1]
                .restore_auto_turn_off(any_auto_turn_off, &mut blade.auto_parry.enabled);
            state_changed |= previous != blade.auto_parry.enabled;
        } else {
            let blade = &mut current.blade_ball;
            let previous = blade.auto_parry.enabled;
            keys.bladeball_triggers[0].reset_auto_turn_off(&mut blade.auto_parry.enabled);
            keys.bladeball_triggers[1].reset_auto_turn_off(&mut blade.auto_parry.enabled);
            state_changed |= previous != blade.auto_parry.enabled;
        }
        let player_mods = update_player_mod_keys(
            &mut current.universal.player_mods,
            keys,
            &mut notices,
            &mut state_changed,
            shortcuts_allowed,
        );
        if silent_aim_only {
            let parry_key =
                district_parry_activation_key(current.violence_district.combat.parry_key);
            if current.violence_district.combat.parry_key != parry_key {
                current.violence_district.combat.parry_key = parry_key;
                state_changed = true;
            }
            keyed_feature_active(
                &mut current.violence_district.combat.auto_parry,
                parry_key,
                FeatureMode::Toggle,
                &mut keys.district_auto_parry,
                false,
                "VD Auto Parry",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let mouse_free = bound_feature_active(
                &mut current.violence_district.mouse_free,
                &mut keys.district_mouse_free,
                "VD Mouse Free",
                &mut notices,
                &mut state_changed,
                mouse_free_shortcuts_allowed,
            );
            let anti_afk = bound_feature_active(
                &mut current.universal.utilities.anti_afk.binding,
                &mut keys.universal_anti_afk,
                "Anti-AFK",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let silent_aim = bound_feature_active(
                &mut current.violence_district.silent_aim.binding,
                &mut keys.district_silent_aim,
                "VD Silent Aim",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            if silent_aim
                && current.violence_district.aim.mode
                    != crate::settings::ViolenceDistrictAimMode::Off
            {
                current.violence_district.aim.mode = crate::settings::ViolenceDistrictAimMode::Off;
                state_changed = true;
            }
            if silent_aim && current.violence_district.combat.flashlight_assist {
                current.violence_district.combat.flashlight_assist = false;
                state_changed = true;
            }
            (
                UniversalActivity {
                    anti_afk,
                    mouse_free,
                    district_silent: true,
                    district_aim: Some(current.violence_district.aim),
                    district_aim_key: shortcuts_allowed
                        && current.violence_district.aim.keybind != 0
                        && key_down(current.violence_district.aim.keybind),
                    aimbot: shortcuts_allowed
                        && !silent_aim
                        && (current.violence_district.aim.mode
                            != crate::settings::ViolenceDistrictAimMode::Off
                            || current.violence_district.aim.show_prediction),
                    silent_aim,
                    silent_aim_prediction: current
                        .violence_district
                        .silent_aim
                        .targeting
                        .prediction
                        .enabled,
                    ..Default::default()
                },
                player_mods,
            )
        } else if !universal_tools {
            (UniversalActivity::default(), player_mods)
        } else {
            let use_v2 = current.universal.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2;
            let aimbot = if use_v2 {
                let settings = &mut current.universal.combat_v2.aimbot.binding;
                bound_feature_active(
                    settings,
                    &mut keys.universal_aimbot,
                    "Universal Aimbot",
                    &mut notices,
                    &mut state_changed,
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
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
                    shortcuts_allowed,
                )
            };
            let anti_afk = bound_feature_active(
                &mut current.universal.utilities.anti_afk.binding,
                &mut keys.universal_anti_afk,
                "Anti-AFK",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let auto_clicker = bound_feature_active(
                &mut current.universal.utilities.auto_clicker.binding,
                &mut keys.universal_auto_clicker,
                "Auto Clicker",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let freecam = bound_feature_active(
                &mut current.universal.utilities.freecam.binding,
                &mut keys.universal_freecam,
                "Freecam",
                &mut notices,
                &mut state_changed,
                freecam_shortcuts,
            );
            let click_tp = action_feature_pressed(
                current.universal.player_mods.click_tp.enabled,
                current.universal.player_mods.click_tp.keybind,
                &mut keys.universal_click_tp,
                shortcuts_allowed,
            );
            let backtrack = bound_feature_active(
                &mut current.universal.player_mods.backtrack.binding,
                &mut keys.universal_backtrack,
                "Universal Backtrack",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let target_hovering = bound_feature_active(
                &mut current.universal.player_mods.target_hovering.binding,
                &mut keys.universal_target_hovering,
                "Universal Target Hovering",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let desync = bound_feature_active(
                &mut current.universal.player_mods.desync.binding,
                &mut keys.universal_desync,
                "Universal Desync",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            let timer = bound_feature_active(
                &mut current.universal.player_mods.timer.binding,
                &mut keys.universal_timer,
                "Universal Timer",
                &mut notices,
                &mut state_changed,
                shortcuts_allowed,
            );
            (
                UniversalActivity {
                    mouse_free: false,
                    district_silent: false,
                    district_aim: None,
                    district_aim_key: false,
                    freecam,
                    click_tp,
                    backtrack,
                    target_hovering,
                    desync,
                    timer,
                    anti_afk,
                    auto_clicker,
                    session_input_blocked: false,
                    camera_input_blocked: false,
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
        }
    };
    if state_changed {
        let settings = (*settings_snapshot).clone();
        match state.commit_settings(keys.settings_revision, |_| Ok((settings, ()))) {
            Ok((revision, ())) => {
                keys.settings_revision = Some(revision);
            }
            Err(error) => {
                keys.bladeball_triggers = previous_bladeball_triggers;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_modifiers_resolve_without_a_universal_profile() {
        let mut settings = crate::settings::UniversalPlayerModsSettings::default();
        settings.walkspeed.binding.enabled = true;
        settings.walkspeed.value = 96.0;
        settings.jump_power.binding.enabled = true;
        settings.jump_power.value = 72.0;
        settings.infinite_jump.enabled = true;
        settings.anti_fling.enabled = true;
        settings.camera_fov.binding.enabled = true;
        settings.camera_fov.value = 108.0;
        settings.noclip.enabled = true;
        settings.fly.binding.enabled = true;
        settings.fly.value = 84.0;
        settings.spinbot.binding.enabled = true;
        settings.spinbot.value = 3.0;
        let mut keys = FeatureKeys::default();
        let mut notices = Vec::new();
        let mut changed = false;

        let resolved =
            update_player_mod_keys(&mut settings, &mut keys, &mut notices, &mut changed, false);

        assert!(resolved.walkspeed_enabled);
        assert_eq!(resolved.walkspeed, 96.0);
        assert_eq!(resolved.jump, PlayerJump::Power(72.0));
        assert!(resolved.infinite_jump_enabled);
        assert!(resolved.anti_fling_enabled);
        assert!(resolved.camera_fov_enabled);
        assert_eq!(resolved.camera_fov_degrees, 108.0);
        assert!(resolved.noclip_enabled);
        assert!(resolved.fly_enabled);
        assert_eq!(resolved.fly_speed, 84.0);
        assert!(resolved.spinbot_enabled);
        assert_eq!(resolved.spinbot_speed, 3.0);
    }

    #[test]
    fn f_activation_toggles_auto_parry_without_changing_its_binding() {
        let mut combat = crate::settings::ViolenceDistrictCombatSettings::default();
        combat.parry_key = 0x46;
        let mut down = false;
        let mut notices = Vec::new();
        let mut changed = false;

        assert!(feature_active(
            &mut combat.auto_parry,
            FeatureMode::Toggle,
            true,
            &mut down,
            false,
            "VD Auto Parry",
            &mut notices,
            &mut changed,
            true,
        ));
        assert!(combat.auto_parry);
        assert_eq!(combat.parry_key, 0x46);
        assert!(changed);
    }

    #[test]
    fn blocked_activation_does_not_replay_a_held_key_or_keep_legacy_rmb() {
        assert_eq!(district_parry_activation_key(0x02), 0);
        assert_eq!(district_parry_activation_key(0x46), 0x46);
        let mut enabled = false;
        let mut down = false;
        let mut notices = Vec::new();
        let mut changed = false;
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            true,
            &mut down,
            false,
            "VD Auto Parry",
            &mut notices,
            &mut changed,
            false,
        ));
        assert!(!feature_active(
            &mut enabled,
            FeatureMode::Toggle,
            true,
            &mut down,
            false,
            "VD Auto Parry",
            &mut notices,
            &mut changed,
            true,
        ));
        assert!(!enabled);
    }
}
