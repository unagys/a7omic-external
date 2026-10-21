use super::*;
use super::player_mods::player_mods_active;
use super::toggle_delta::BladeBallToggles;

pub(super) fn update_feature_keys_inner(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
    retry: bool,
) -> (CombatActivity, CombatGuards, bool, Arc<AppSettings>) {

    let mut notices = Vec::new();
    let mut state_changed = false;
    let mut settings_snapshot = take_cached_settings(state, keys);
    let base_revision = keys.settings_revision;
    let before = BladeBallToggles::capture(&settings_snapshot);
    let activity = {

        let current = Arc::make_mut(&mut settings_snapshot);
        let auto_parry_down = key_down(current.auto_parry.keybind);
        let humanizer_down = key_down(current.auto_parry.humanizer_keybind);
        let auto_curve_down = key_down(current.auto_parry.auto_curve_keybind);
        let triggerbot_down = key_down(current.triggerbot.keybind);
        let ability_triggerbot_down = key_down(current.ability_triggerbot.keybind);
        let auto_spam_down = key_down(current.auto_spam.keybind);
        let manual_spam_down = key_down(current.manual_spam.keybind);

        let assist = bound_feature_active(
            &mut current.assist.binding,
            &mut keys.assist,
            "Assist",
            &mut notices,
            &mut state_changed,
        );
        let auto_parry = if current.assist.binding.enabled {

            keys.auto_parry = auto_parry_down;
            false

        } else {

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
        let auto_curve = if current.assist.binding.enabled {

            keys.auto_curve = auto_curve_down;
            false

        } else {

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
        let triggerbot = if current.assist.binding.enabled {

            keys.triggerbot = triggerbot_down;
            false

        } else {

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
        let ability_triggerbot = if current.assist.binding.enabled {

            keys.ability_triggerbot = ability_triggerbot_down;
            false

        } else {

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
        let auto_spam = if current.assist.binding.enabled {

            keys.auto_spam = auto_spam_down;
            false

        } else {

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
        let manual_spam = if current.assist.binding.enabled {

            keys.manual_spam = manual_spam_down;
            false

        } else {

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
                bounty_detection: bound_feature_active(
                    &mut settings.bounty_detection,
                    &mut keys.bounty_detection,
                    "Bounty Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                aerodynamic_slash_detection: bound_feature_active(
                    &mut settings.aerodynamic_slash_detection,
                    &mut keys.aerodynamic_slash_detection,
                    "Aerodynamic Slash Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                telekinesis_detection: bound_feature_active(
                    &mut settings.telekinesis_detection,
                    &mut keys.telekinesis_detection,
                    "Telekinesis Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                freeze_detection: bound_feature_active(
                    &mut settings.freeze_detection,
                    &mut keys.freeze_detection,
                    "Freeze Detection",
                    &mut notices,
                    &mut state_changed,
                ),
                martyrdom_detection: bound_feature_active(
                    &mut settings.martyrdom_detection,
                    &mut keys.martyrdom_detection,
                    "Martyrdom Detection",
                    &mut notices,
                    &mut state_changed,
                ),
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
        let manual_only = current.assist.binding.enabled;
        if manual_only {
            state_changed |= current.disable_automatic_input();
        }
        let activity = (
            CombatActivity {
                assist,
                auto_parry: auto_parry && !manual_only,
                triggerbot: triggerbot && !manual_only,
                ability_triggerbot: ability_triggerbot && !manual_only,
                auto_spam: auto_spam && !manual_only,
                manual_spam: manual_spam && !manual_only,
                humanizer: humanizer && !manual_only,
                auto_curve: auto_curve && !manual_only,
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

        let (conflicted, revision) = state
            .edit_settings(|current, _, revision| {

                before.apply(&settings_snapshot, current);
                if current.assist.binding.enabled {
                    current.disable_automatic_input();
                }
                Ok(base_revision != Some(revision))

            })
            .expect("feature toggle cannot fail");
        let (latest_revision, latest_settings) =
            state.read(|current| (current.settings_revision, current.settings.clone()));
        keys.settings_revision = Some(latest_revision);
        settings_snapshot = Arc::new(latest_settings);
        emit(app, state);

        if conflicted || latest_revision != revision {

            keys.settings = Some(settings_snapshot.clone());
            if retry {
                return update_feature_keys_inner(app, state, keys, false);
            }
            return (CombatActivity::default(), CombatGuards::default(), false, settings_snapshot);

        }

    }
    keys.settings = Some(settings_snapshot.clone());
    for notice in notices {
        emit_feature_notice(app, state, notice);
    }

    if settings_snapshot.player_mods == activity.3 {
        return (activity.0, activity.1, activity.2, settings_snapshot);
    }

    let mut runtime_settings = (*settings_snapshot).clone();

    runtime_settings.player_mods = activity.3;
    (activity.0, activity.1, activity.2, Arc::new(runtime_settings))

}
