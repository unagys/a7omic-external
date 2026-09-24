use super::*;

pub(crate) fn cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {
    if let Some((revision, settings)) = state.read(|current| {
        (keys.settings_revision != Some(current.settings_revision)).then(|| {
            (
                current.settings_revision,
                Arc::new(current.settings.clone()),
            )
        })
    }) {
        keys.settings_revision = Some(revision);
        keys.settings = Some(settings);
    }
    keys.settings
        .get_or_insert_with(|| Arc::new(AppSettings::default()))
        .clone()
}

fn take_cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {
    drop(cached_settings(state, keys));
    keys.settings
        .take()
        .unwrap_or_else(|| Arc::new(AppSettings::default()))
}

pub(crate) fn update_recorder_key(
    app: &AppHandle,
    session: &EngineSession,
    target_focused: bool,
    recorder: &mut GameplayRecorder,
    key: &mut RecorderKey,
) {
    let down = key_down(0x77);
    let pressed = down && !key.down;
    key.down = down;
    if !pressed || !target_focused {
        return;
    }
    if recorder.is_recording() {
        let _ = recorder.stop(Some(session));
    } else {
        if let Err(error) = recorder.start(session) {
            recorder.set_error(error);
        }
    }
    let _ = app.emit("app://recorder-state", recorder.state());
}

#[path = "universal_keys.rs"]
mod universal_keys;
pub(crate) use universal_keys::update_universal_keys;
#[path = "violence_district_keys.rs"]
mod violence_district_keys;
pub(crate) use violence_district_keys::update_violence_district_keys;

fn player_mods_active(
    current: &mut AppSettings,
    keys: &mut FeatureKeys,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
) -> PlayerModsSettings {
    let walkspeed = current.player_bindings.walkspeed.clone();
    let jump_power = current.player_bindings.jump_power.clone();
    let camera_fov = current.player_bindings.camera_fov.clone();
    let noclip = current.player_bindings.noclip.clone();
    let fly = current.player_bindings.fly.clone();
    let spinbot = current.player_bindings.spinbot.clone();
    let walkspeed_active = keyed_feature_active(
        &mut current.player_mods.walkspeed_enabled,
        walkspeed.keybind,
        walkspeed.mode,
        &mut keys.blade_walkspeed,
        walkspeed.notify,
        "Blade Ball Walkspeed",
        notices,
        state_changed,
    );
    let jump_power_active = keyed_feature_active(
        &mut current.player_mods.jump_power_enabled,
        jump_power.keybind,
        jump_power.mode,
        &mut keys.blade_jump_power,
        jump_power.notify,
        "Blade Ball Jump Power",
        notices,
        state_changed,
    );
    let camera_fov_active = keyed_feature_active(
        &mut current.player_mods.camera_fov_enabled,
        camera_fov.keybind,
        camera_fov.mode,
        &mut keys.blade_camera_fov,
        camera_fov.notify,
        "Blade Ball Camera FOV",
        notices,
        state_changed,
    );
    let noclip_active = keyed_feature_active(
        &mut current.player_mods.noclip_enabled,
        noclip.keybind,
        noclip.mode,
        &mut keys.blade_noclip,
        noclip.notify,
        "Blade Ball Noclip",
        notices,
        state_changed,
    );
    let fly_active = keyed_feature_active(
        &mut current.player_mods.fly_enabled,
        fly.keybind,
        fly.mode,
        &mut keys.blade_fly,
        fly.notify,
        "Blade Ball Fly",
        notices,
        state_changed,
    );
    let spinbot_active = keyed_feature_active(
        &mut current.player_mods.spinbot_enabled,
        spinbot.keybind,
        spinbot.mode,
        &mut keys.blade_spinbot,
        spinbot.notify,
        "Blade Ball Spinbot",
        notices,
        state_changed,
    );
    let mut settings = current.player_mods.clone();

    settings.walkspeed_enabled = walkspeed_active;
    settings.jump_power_enabled = jump_power_active;
    settings.camera_fov_enabled = camera_fov_active;
    settings.noclip_enabled = noclip_active;
    settings.fly_enabled = fly_active;
    settings.spinbot_enabled = spinbot_active;
    settings
}

pub(crate) fn update_feature_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (CombatActivity, CombatGuards, bool, Arc<AppSettings>) {
    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let activity = {
        let current = Arc::make_mut(&mut settings_snapshot);
        let auto_parry_down = key_down(current.auto_parry.keybind);
        let humanizer_down = key_down(current.auto_parry.humanizer_keybind);
        let auto_curve_down = key_down(current.auto_parry.auto_curve_keybind);
        let triggerbot_down = key_down(current.triggerbot.keybind);
        let ability_triggerbot_down = key_down(current.ability_triggerbot.keybind);
        let auto_spam_down = key_down(current.auto_spam.keybind);
        let manual_spam_down = key_down(current.manual_spam.keybind);
        let auto_parry = {
            let settings = &mut current.auto_parry;
            feature_active(
                &mut settings.enabled,
                settings.mode,
                auto_parry_down,
                &mut keys.auto_parry,
                settings.notify,
                "Auto Parry",
                &mut notices,
                &mut state_changed,
            )
        };
        let humanizer = {
            let settings = &mut current.auto_parry;
            feature_active(
                &mut settings.humanizer_enabled,
                settings.humanizer_mode,
                humanizer_down,
                &mut keys.humanizer,
                settings.humanizer_notify,
                "Humanized Parry Timing",
                &mut notices,
                &mut state_changed,
            )
        };
        let auto_curve = {
            let settings = &mut current.auto_parry;
            if settings.hotkey_mode {
                feature_active(
                    &mut settings.auto_curve_enabled,
                    settings.auto_curve_mode,
                    auto_curve_down,
                    &mut keys.auto_curve,
                    settings.auto_curve_notify,
                    "Auto Curve",
                    &mut notices,
                    &mut state_changed,
                )
            } else {
                keys.auto_curve = auto_curve_down;
                settings.auto_curve_enabled
            }
        };
        let triggerbot = {
            let settings = &mut current.triggerbot;
            feature_active(
                &mut settings.enabled,
                settings.mode,
                triggerbot_down,
                &mut keys.triggerbot,
                settings.notify,
                "Triggerbot",
                &mut notices,
                &mut state_changed,
            )
        };
        let ability_triggerbot = {
            let settings = &mut current.ability_triggerbot;
            feature_active(
                &mut settings.enabled,
                settings.mode,
                ability_triggerbot_down,
                &mut keys.ability_triggerbot,
                settings.notify,
                "Ability Triggerbot",
                &mut notices,
                &mut state_changed,
            )
        };
        let auto_spam = {
            let settings = &mut current.auto_spam;
            feature_active(
                &mut settings.enabled,
                settings.mode,
                auto_spam_down,
                &mut keys.auto_spam,
                settings.notify,
                "Auto Spam",
                &mut notices,
                &mut state_changed,
            )
        };
        let manual_spam = {
            let settings = &mut current.manual_spam;
            feature_active(
                &mut settings.enabled,
                settings.mode,
                manual_spam_down,
                &mut keys.manual_spam,
                settings.notify,
                "Manual Spam",
                &mut notices,
                &mut state_changed,
            )
        };
        let auto_parry_guards = {
            let settings = &mut current.auto_parry;
            AutoParryGuards {
                singularity_check: bound_feature_active(
                    &mut settings.singularity_check,
                    &mut keys.auto_parry_singularity,
                    "Singularity Check",
                    &mut notices,
                    &mut state_changed,
                ),
                cooldown_protection: bound_feature_active(
                    &mut settings.cooldown_protection,
                    &mut keys.cooldown_protection,
                    "Cooldown Protection",
                    &mut notices,
                    &mut state_changed,
                ),
                randomized_curve_multiplier: bound_feature_active(
                    &mut settings.randomized_curve_multiplier,
                    &mut keys.randomized_curve_multiplier,
                    "Randomized Curve Multiplier",
                    &mut notices,
                    &mut state_changed,
                ),
                dribble_detection: false,
                bounty_detection: false,
                aerodynamic_slash_detection: bound_feature_active(
                    &mut settings.aerodynamic_slash_detection,
                    &mut keys.aerodynamic_slash_detection,
                    "Aerodynamic Slash Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                telekinesis_detection: false,
                freeze_detection: false,
                martyrdom_detection: false,
                anti_phantom: bound_feature_active(
                    &mut settings.anti_phantom,
                    &mut keys.anti_phantom,
                    "Anti Phantom",
                    &mut notices,
                    &mut state_changed,
                ),
            }
        };
        let triggerbot_guards = {
            let settings = &mut current.triggerbot;
            TriggerbotGuards {
                singularity_detection: bound_feature_active(
                    &mut settings.singularity_detection,
                    &mut keys.triggerbot_singularity,
                    "Triggerbot Singularity Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                dribble_detection: false,
            }
        };
        let ability_triggerbot_guards = {
            let settings = &mut current.ability_triggerbot;
            TriggerbotGuards {
                singularity_detection: bound_feature_active(
                    &mut settings.singularity_detection,
                    &mut keys.ability_triggerbot_singularity,
                    "Ability Triggerbot Singularity Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                dribble_detection: false,
            }
        };
        let auto_spam_guards = {
            let settings = &mut current.auto_spam;
            AutoSpamGuards {
                singularity_check: bound_feature_active(
                    &mut settings.singularity_check,
                    &mut keys.auto_spam_singularity,
                    "Auto Spam Singularity Check",
                    &mut notices,
                    &mut state_changed,
                ),
                dribble_detection: false,
                pulse_detection: bound_feature_active(
                    &mut settings.pulse_detection,
                    &mut keys.auto_spam_pulse,
                    "Pulse Detection",
                    &mut notices,
                    &mut state_changed,
                ),
            }
        };
        let ability_esp = if current.esp.enabled {
            let keybind = current.esp.ability_esp_keybind;
            let mode = current.esp.ability_esp_mode;
            let notify = current.esp.ability_esp_notify;
            keyed_feature_active(
                &mut current.esp.ability_esp,
                keybind,
                mode,
                &mut keys.ability_esp,
                notify,
                "Blade Ball Ability ESP",
                &mut notices,
                &mut state_changed,
            )
        } else {
            keys.ability_esp = false;
            false
        };
        let player_mods = player_mods_active(current, keys, &mut notices, &mut state_changed);
        let activity = (
            CombatActivity {
                auto_parry,
                triggerbot,
                ability_triggerbot,
                auto_spam,
                manual_spam,
                humanizer,
                auto_curve,
            },
            CombatGuards {
                auto_parry: auto_parry_guards,
                triggerbot: triggerbot_guards,
                ability_triggerbot: ability_triggerbot_guards,
                auto_spam: auto_spam_guards,
            },
            ability_esp,
            player_mods,
        );
        (activity.0, activity.1, activity.2, activity.3)
    };
    if state_changed {
        let revision = state.replace_settings((*settings_snapshot).clone());
        keys.settings_revision = Some(revision);
        if let Err(error) = settings_snapshot.save() {
            state.update(|current| {
                current.error = Some(format!("failed to save feature toggle: {error}"));
            });
        }
        emit(app, state);
    }
    keys.settings = Some(settings_snapshot.clone());
    for notice in notices {
        emit_feature_notice(app, state, notice);
    }
    let mut runtime_settings = (*settings_snapshot).clone();

    runtime_settings.player_mods = activity.3;
    (
        activity.0,
        activity.1,
        activity.2,
        Arc::new(runtime_settings),
    )
}
