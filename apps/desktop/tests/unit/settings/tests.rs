use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dribble_shadow_is_backward_compatible_and_protection_is_opt_in() {

        let old: AutoParrySettings = serde_json::from_str("{}").unwrap();
        assert!(!old.preparry_enabled);
        assert_eq!(old.dribble_mode, DribbleMode::Shadow);

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    dribble_mode: Some(DribbleMode::Disabled),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.auto_parry.dribble_mode, DribbleMode::Disabled);

        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    dribble_mode: Some(DribbleMode::HeuristicOnly),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.auto_parry.dribble_mode, DribbleMode::HeuristicOnly);

        let unsupported = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch {
                dribble_mode: Some(DribbleMode::ValidatedBinding),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(
            unsupported.unwrap_err(),
            "dribble mode requires a validated runtime binding"
        );
        assert_eq!(settings.auto_parry.dribble_mode, DribbleMode::HeuristicOnly);

        let legacy = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch {
                dribble_detection: Some(BoundFeaturePatch { enabled: Some(true), ..Default::default() }),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(
            legacy.unwrap_err(),
            "legacy dribble detection is unavailable; use dribble mode"
        );

    }

    #[test]
    fn debug_target_is_opt_in_and_independent_from_esp() {

        let old: BallStatsSettings = serde_json::from_str("{}").unwrap();
        assert!(!old.debug_target);
        let mut settings = AppSettings::default();
        settings.esp.enabled = false;
        settings
            .apply(SettingsPatch {
                ball_stats: Some(BallStatsPatch { debug_target: Some(true), ..Default::default() }),
                ..Default::default()
            })
            .unwrap();
        assert!(settings.ball_stats.debug_target);
        assert!(!settings.esp.enabled);

    }

    #[test]
    fn parry_visualizer_is_opt_in_and_independent_from_esp() {

        let old: BallStatsSettings = serde_json::from_str("{}").unwrap();
        assert!(!old.parry_visualizer);
        let mut settings = AppSettings::default();
        settings.esp.enabled = false;
        settings
            .apply(SettingsPatch {
                ball_stats: Some(BallStatsPatch { parry_visualizer: Some(true), ..Default::default() }),
                ..Default::default()
            })
            .unwrap();
        assert!(settings.ball_stats.parry_visualizer);
        assert!(!settings.esp.enabled);

    }

    #[test]
    fn applies_valid_patch() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                esp: Some(EspPatch {
                    enabled: Some(true),
                    ability_esp: Some(true),
                    ability_esp_color: Some("#ff6b6b".to_string()),
                    ..Default::default()
                }),
                misc: Some(MiscPatch {
                    display_fps: Some(true),
                    display_ping: Some(true),
                    ..Default::default()
                }),
                ball_stats: Some(BallStatsPatch {
                    speed: Some(true),
                    curve_check: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(settings.esp.enabled);
        assert!(settings.esp.ability_esp);
        assert_eq!(settings.esp.ability_esp_color, "#FF6B6B");
        assert!(settings.application.preferences.behavior.display_fps);
        assert!(settings.application.preferences.behavior.display_ping);
        assert!(settings.ball_stats.speed);
        assert!(settings.ball_stats.curve_check);

    }

    #[test]
    fn rejects_invalid_color_patch() {

        let mut settings = AppSettings::default();
        let result = settings.apply(SettingsPatch {
            esp: Some(EspPatch {
                ability_esp_color: Some("white".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings.esp.ability_esp_color, "#FFFFFF");

    }

    #[test]
    fn enables_streamproof_by_default() {

        assert!(AppSettings::default().application.security.stream_proof);

    }

    #[test]
    fn migrates_legacy_anti_phantom_modes() {

        assert_eq!(
            serde_json::from_str::<AntiPhantomMode>(r#""delay""#).unwrap(),
            AntiPhantomMode::Teleport
        );
        assert_eq!(
            serde_json::from_str::<AntiPhantomMode>(r#""suppress""#).unwrap(),
            AntiPhantomMode::UseAbility
        );
        assert_eq!(
            serde_json::to_string(&AntiPhantomMode::Teleport).unwrap(),
            r#""teleport""#
        );
        assert_eq!(
            serde_json::to_string(&AntiPhantomMode::UseAbility).unwrap(),
            r#""use_ability""#
        );

    }

    #[test]
    fn migrates_legacy_misc_into_canonical_application_settings() {

        let settings: AppSettings = serde_json::from_str(
            r#"{
                "misc": {
                    "display_fps": true,
                    "display_ping": true,
                    "stream_proof": false,
                    "stealth_mode": true,
                    "fast_loading": false,
                    "auto_select_game": true,
                    "menu_key_enabled": false,
                    "menu_keybind": 46,
                    "menu_key_mode": "hold",
                    "menu_key_notify": true,
                    "staff_detection": true
                }
            }"#,
        )
        .unwrap();

        assert!(settings.application.preferences.behavior.display_fps);
        assert!(settings.application.preferences.behavior.display_ping);
        assert!(settings.application.preferences.behavior.auto_reconnect);
        assert!(!settings.application.preferences.behavior.fast_loading);
        assert!(settings.application.preferences.behavior.staff_detection);
        assert!(!settings.application.preferences.keybinds.menu_key_enabled);
        assert_eq!(settings.application.preferences.keybinds.menu_keybind, 46);
        assert_eq!(
            settings.application.preferences.keybinds.menu_key_mode,
            FeatureMode::Hold
        );
        assert!(settings.application.preferences.keybinds.menu_key_notify);
        assert!(!settings.application.security.stream_proof);
        assert!(settings.application.security.stealth_mode);

        let saved = serde_json::to_value(settings).unwrap();
        assert!(saved.get("application").is_some());
        assert!(saved.get("misc").is_none());

    }

    #[test]
    fn combat_features_use_expected_defaults() {

        let settings = AppSettings::default();
        assert_eq!(settings.combat_logic_mode, CombatLogicMode::Modern);
        assert_eq!(settings.triggerbot.keybind, 86);
        assert_eq!(settings.triggerbot.mode, FeatureMode::Hold);
        assert!(!settings.triggerbot.notify);
        assert_eq!(settings.triggerbot.minimum_speed, 10.0);
        assert!(settings.triggerbot.auto_turn_off_auto_parry);
        assert!(!settings.auto_parry.kill_pre_parry);
        assert_eq!(settings.auto_parry.kill_pre_parry_minimum_speed, 150.0);
        assert_eq!(settings.auto_spam.keybind, 121);
        assert_eq!(settings.auto_spam.rps, 300);
        assert!(settings.auto_spam.slashes_fury);
        assert_eq!(settings.auto_spam.slashes_fury_rps, 500);
        assert_eq!(settings.manual_spam.keybind, 122);
        assert_eq!(settings.manual_spam.mode, FeatureMode::Hold);
        assert_eq!(settings.manual_spam.target_cps, 300);
        assert_eq!(settings.ability_triggerbot.keybind, 66);
        assert_eq!(settings.ability_triggerbot.mode, FeatureMode::Hold);
        assert_eq!(settings.esp.layout, EspLayout::Combined);
        assert_eq!(settings.player_mods, PlayerModsSettings::default());
        assert_eq!(settings.player_bindings, PlayerBindingsSettings::default());
        assert_eq!(settings.fastflags, FastFlagSettings::default());
        assert_eq!(settings.ranked_tracker, RankedTrackerSettings::default());

    }

    #[test]
    fn old_settings_gain_combat_defaults_without_losing_values() {

        let settings: AppSettings = serde_json::from_str(
            r##"{
                "team_check": true,
                "auto_parry": {
                    "enabled": true,
                    "keybind": 65,
                    "accuracy": 73,
                    "game_parry_key": 71
                },
                "esp": { "enabled": true, "names_color": "#123456" },
                "misc": { "stream_proof": false }
            }"##,
        )
        .unwrap();

        assert!(settings.team_check);
        assert!(settings.auto_parry.enabled);
        assert_eq!(settings.auto_parry.keybind, 65);
        assert!((settings.auto_parry.accuracy - 0.955_252_5).abs() < 0.000_1);
        assert_eq!(settings.auto_parry.game_parry_key, 71);
        assert!(!settings.auto_parry.kill_pre_parry);
        assert_eq!(settings.auto_parry.kill_pre_parry_minimum_speed, 150.0);
        assert!(settings.esp.enabled);
        assert_eq!(settings.esp.names_color, "#123456");
        assert!(!settings.application.security.stream_proof);
        assert_eq!(settings.triggerbot, TriggerbotSettings::default());
        assert_eq!(
            settings.ability_triggerbot,
            AbilityTriggerbotSettings::default()
        );
        assert_eq!(settings.auto_spam, AutoSpamSettings::default());
        assert_eq!(settings.manual_spam, ManualSpamSettings::default());
        assert_eq!(settings.player_mods, PlayerModsSettings::default());
        assert_eq!(settings.player_bindings, PlayerBindingsSettings::default());
        assert_eq!(settings.fastflags, FastFlagSettings::default());
        assert_eq!(settings.ranked_tracker, RankedTrackerSettings::default());

    }

    #[test]
    fn validates_spam_rps_transactionally() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_spam: Some(AutoSpamPatch {
                    rps: Some(1_000),
                    slashes_fury: Some(false),
                    slashes_fury_rps: Some(500),
                    ..Default::default()
                }),
                manual_spam: Some(ManualSpamPatch { target_cps: Some(50), ..Default::default() }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.auto_spam.rps, 1_000);
        assert!(!settings.auto_spam.slashes_fury);
        assert_eq!(settings.auto_spam.slashes_fury_rps, 500);
        assert_eq!(settings.manual_spam.target_cps, 50);

        let result = settings.apply(SettingsPatch {
            auto_spam: Some(AutoSpamPatch { rps: Some(49), ..Default::default() }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_spam.rps, 1_000);

        let result = settings.apply(SettingsPatch {
            auto_spam: Some(AutoSpamPatch { slashes_fury_rps: Some(49), ..Default::default() }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_spam.slashes_fury_rps, 500);

        let result = settings.apply(SettingsPatch {
            auto_spam: Some(AutoSpamPatch { slashes_fury_rps: Some(501), ..Default::default() }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_spam.slashes_fury_rps, 500);

    }

    #[test]
    fn rejects_the_removed_nested_blade_ball_patch_contract() {

        let patch = serde_json::from_value::<SettingsPatch>(serde_json::json!({
            "blade_ball": {
                "auto_parry": { "enabled": true }
            }
        }));

        assert!(patch.is_err());

    }

    #[test]
    fn applies_player_bindings_transactionally() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                player_mods: Some(PlayerModsPatch {
                    walkspeed_enabled: Some(true),
                    walkspeed: Some(1_000.0),
                    ..Default::default()
                }),
                player_bindings: Some(PlayerBindingsPatch {
                    walkspeed: Some(FeatureBindingPatch {
                        keybind: Some(75),
                        mode: Some(FeatureMode::Hold),
                        notify: Some(true),
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(settings.player_mods.walkspeed_enabled);
        assert_eq!(settings.player_mods.walkspeed, 1_000.0);
        assert_eq!(settings.player_bindings.walkspeed.keybind, 75);
        assert_eq!(settings.player_bindings.walkspeed.mode, FeatureMode::Hold);
        assert!(settings.player_bindings.walkspeed.notify);

        let result = settings.apply(SettingsPatch {
            player_mods: Some(PlayerModsPatch { walkspeed: Some(64.0), ..Default::default() }),
            player_bindings: Some(PlayerBindingsPatch {
                walkspeed: Some(FeatureBindingPatch { keybind: Some(255), ..Default::default() }),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings.player_mods.walkspeed, 1_000.0);
        assert_eq!(settings.player_bindings.walkspeed.keybind, 75);

    }

    #[test]
    fn validates_auto_parry_as_one_patch() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    enabled: Some(true),
                    preparry_enabled: Some(true),
                    kill_pre_parry: Some(true),
                    kill_pre_parry_minimum_speed: Some(325.0),
                    humanizer_enabled: Some(true),
                    humanizer_distance_min: Some(-6),
                    humanizer_distance_max: Some(9),
                    auto_curve_enabled: Some(true),
                    curve_mode: Some(CurveMode::Accelerated),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(settings.auto_parry.enabled);
        assert!(settings.auto_parry.preparry_enabled);
        let saved = serde_json::to_string(&settings).unwrap();
        let restored: AppSettings = serde_json::from_str(&saved).unwrap();
        assert!(restored.auto_parry.preparry_enabled);
        assert!(settings.auto_parry.kill_pre_parry);
        assert_eq!(settings.auto_parry.kill_pre_parry_minimum_speed, 325.0);
        assert!(settings.auto_parry.humanizer_enabled);
        assert_eq!(settings.auto_parry.humanizer_distance_min, -6);
        assert_eq!(settings.auto_parry.humanizer_distance_max, 9);
        assert_eq!(settings.auto_parry.curve_mode, CurveMode::Accelerated);

        let result = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch {
                humanizer_distance_min: Some(12),
                humanizer_distance_max: Some(-4),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_parry.humanizer_distance_min, -6);

        let result = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch {
                kill_pre_parry_minimum_speed: Some(5_001.0),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_parry.kill_pre_parry_minimum_speed, 325.0);

    }

    #[test]
    fn migrates_manual_spam_rps_to_target_cps() {

        let settings: AppSettings = serde_json::from_str(
            r##"{
                "manual_spam": {
                    "enabled": true,
                    "keybind": 77,
                    "mode": "hold",
                    "notify": false,
                    "rps": 246
                }
            }"##,
        )
        .unwrap();

        assert!(settings.manual_spam.enabled);
        assert_eq!(settings.manual_spam.keybind, 77);
        assert_eq!(settings.manual_spam.target_cps, 246);

    }

    #[test]
    fn spam_kps_reads_old_rates_and_saves_new_keys() {

        let mut settings: AppSettings = serde_json::from_value(serde_json::json!({
            "auto_spam": { "rps": 321, "slashes_fury_rps": 400 },
            "manual_spam": { "target_cps": 246 }
        }))
        .unwrap();
        assert_eq!(settings.auto_spam.rps, 321);
        assert_eq!(settings.auto_spam.slashes_fury_rps, 400);
        assert_eq!(settings.manual_spam.target_cps, 246);

        let patch: SettingsPatch = serde_json::from_value(serde_json::json!({
            "auto_spam": { "kps": 350, "slashes_fury_kps": 450, "parry_type": "mouse" },
            "manual_spam": { "kps": 250, "parry_type": "mouse" }
        }))
        .unwrap();
        settings.apply(patch).unwrap();
        assert_eq!(settings.auto_spam.parry_type, ParryType::Keyboard);
        assert_eq!(settings.manual_spam.parry_type, ParryType::Keyboard);

        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(saved["auto_spam"]["kps"], 350);
        assert_eq!(saved["auto_spam"]["slashes_fury_kps"], 450);
        assert_eq!(saved["manual_spam"]["kps"], 250);
        assert!(saved["auto_spam"].get("rps").is_none());
        assert!(saved["manual_spam"].get("target_cps").is_none());

    }

    #[test]
    fn validates_reference_combat_settings_transactionally() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    curve_multiplier: Some(1.25),
                    randomized_curve_multiplier: Some(BoundFeaturePatch { enabled: Some(true), ..Default::default() }),
                    min_curve_multiplier: Some(0.61),
                    max_curve_multiplier: Some(1.46),
                    ..Default::default()
                }),
                triggerbot: Some(TriggerbotPatch {
                    minimum_speed: Some(10.0),
                    randomized_reaction_time: Some(true),
                    min_reaction_time_ms: Some(0),
                    max_reaction_time_ms: Some(100),
                    ..Default::default()
                }),
                auto_spam: Some(AutoSpamPatch {
                    spam_threshold: Some(1.5),
                    min_spam_distance_speed_divisor: Some(6.0),
                    min_spam_distance: Some(95.0),
                    max_speed_divisor: Some(5.0),
                    max_spam_distance: Some(30.0),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert_eq!(settings.auto_parry.curve_multiplier, 1.25);
        assert!(settings.auto_parry.randomized_curve_multiplier.enabled);
        assert!(settings.triggerbot.randomized_reaction_time);
        assert_eq!(settings.auto_spam.spam_threshold, 1.5);

        let result = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch {
                min_curve_multiplier: Some(2.0),
                max_curve_multiplier: Some(1.0),
                ..Default::default()
            }),
            misc: Some(MiscPatch { display_fps: Some(true), ..Default::default() }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert!(!settings.application.preferences.behavior.display_fps);
        assert_eq!(settings.auto_parry.min_curve_multiplier, 0.61);

    }

    #[test]
    fn applies_external2_features_and_rejects_invalid_cross_feature_patch() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                combat_logic_mode: Some(CombatLogicMode::External2),
                ability_triggerbot: Some(AbilityTriggerbotPatch {
                    enabled: Some(true),
                    randomized_reaction_time: Some(true),
                    min_reaction_time_ms: Some(12),
                    max_reaction_time_ms: Some(48),
                    ..Default::default()
                }),
                esp: Some(EspPatch { layout: Some(EspLayout::External2), ..Default::default() }),
                player_mods: Some(PlayerModsPatch {
                    walkspeed_enabled: Some(true),
                    walkspeed: Some(64.0),
                    fly_speed: Some(75.0),
                    ..Default::default()
                }),
                fastflags: Some(FastFlagPatch { fps_boost: Some(true), ..Default::default() }),
                ranked_tracker: Some(RankedTrackerPatch {
                    enabled: Some(true),
                    webhook_url: Some(" https://example.test/webhook ".to_string()),
                }),
                ..Default::default()
            })
            .unwrap();

        assert_eq!(settings.combat_logic_mode, CombatLogicMode::External2);
        assert!(settings.ability_triggerbot.enabled);
        assert_eq!(settings.ability_triggerbot.min_reaction_time_ms, 12);
        assert_eq!(settings.esp.layout, EspLayout::External2);
        assert_eq!(settings.player_mods.walkspeed, 64.0);
        assert!(settings.fastflags.fps_boost);
        assert_eq!(
            settings.ranked_tracker.webhook_url,
            "https://example.test/webhook"
        );

        let result = settings.apply(SettingsPatch {
            player_mods: Some(PlayerModsPatch { walkspeed: Some(1_001.0), ..Default::default() }),
            fastflags: Some(FastFlagPatch {
                fps_boost: Some(false),
                gray_sky: Some(true),
                ..Default::default()
            }),
            ranked_tracker: Some(RankedTrackerPatch {
                webhook_url: Some("http://example.test/webhook".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings.player_mods.walkspeed, 64.0);
        assert!(settings.fastflags.fps_boost);
        assert!(!settings.fastflags.gray_sky);
        assert_eq!(
            settings.ranked_tracker.webhook_url,
            "https://example.test/webhook"
        );

    }

    #[test]
    fn applies_simple_universal_esp_settings() {

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    esp: Some(UniversalEspPatch {
                        wallcheck: Some(true),
                        display_name: Some(true),
                        tracers: Some(true),
                        visible_color: Some("#202122".to_string()),
                        text_color: Some("#FFFFFF".to_string()),
                        not_visible_color: Some("#F8F8F8".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(settings.universal.esp.wallcheck);
        assert!(settings.universal.esp.display_name);
        assert!(settings.universal.esp.tracers);
        assert_eq!(settings.universal.esp.visible_color, "#202122");
        assert_eq!(settings.universal.esp.text_color, "#FFFFFF");
        assert_eq!(settings.universal.esp.not_visible_color, "#F8F8F8");

    }

    #[test]
    fn multiplier_timing_range_is_explicit_and_legacy_settings_stay_legacy() {

        let legacy: AutoParrySettings = serde_json::from_str(
            r#"{"accuracy":0.98,"humanizer_enabled":true,"humanizer_distance_min":-2,"humanizer_distance_max":2}"#,
        )
        .unwrap();
        assert!(!legacy.multiplier_timing);
        assert_eq!(legacy.randomized_accuracy_min, 1.5);
        assert_eq!(legacy.randomized_accuracy_max, 2.0);

        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    multiplier_timing: Some(true),
                    randomized_accuracy_min: Some(0.8),
                    randomized_accuracy_max: Some(1.2),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert!(settings.auto_parry.multiplier_timing);
        assert_eq!(settings.auto_parry.randomized_accuracy_min, 0.8);
        assert_eq!(settings.auto_parry.randomized_accuracy_max, 1.2);
        let invalid = settings.apply(SettingsPatch {
            auto_parry: Some(AutoParryPatch { randomized_accuracy_min: Some(1.4), ..Default::default() }),
            ..Default::default()
        });
        assert!(invalid.is_err());
        assert_eq!(settings.auto_parry.randomized_accuracy_min, 0.8);

    }

    #[test]
    fn universal_utilities_patch_preserves_other_flags() {

        let mut settings = AppSettings::default();
        settings.universal.utilities.music_player_enabled = true;
        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    utilities: Some(UniversalUtilitiesPatch {
                        target_hud_enabled: Some(true),
                        damage_reticles_enabled: Some(true),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(settings.universal.utilities.target_hud_enabled);
        assert!(settings.universal.utilities.damage_reticles_enabled);
        assert!(settings.universal.utilities.music_player_enabled);
        assert!(!settings.universal.utilities.array_list_enabled);

    }

    #[test]
    fn universal_combat_defaults_and_patch_are_safe() {

        let mut settings = AppSettings::default();

        assert!(settings.universal.aimbot.health_check);
        assert!(settings.universal.aimbot.smoothing_enabled);
        assert_eq!(settings.universal.aimbot.smoothness_y, 0.8);
        assert_eq!(settings.universal.aimbot.sensitivity, 1.0);
        assert_eq!(
            settings.universal.aimbot.output_mode,
            UniversalOutputMode::Mouse
        );
        assert!(!settings.universal.silent_aim.enabled);
        assert_eq!(settings.universal.silent_aim.keybind, 69);
        assert!(settings.universal.silent_aim.health_check);
        assert_eq!(settings.universal.silent_aim.redirect_hold_ms, 16);
        assert_eq!(settings.universal.triggerbot.hitbox_multiplier, 1.0);
        assert_eq!(settings.universal.triggerbot.release_ms, 0);

        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    aimbot: Some(UniversalAimbotPatch {
                        health_check: Some(false),
                        smoothness_y: Some(0.35),
                        sensitivity: Some(1.4),
                        output_mode: Some(UniversalOutputMode::CameraSnap),
                        ..Default::default()
                    }),
                    silent_aim: Some(UniversalSilentAimPatch {
                        enabled: Some(true),
                        redirect_hold_ms: Some(24),
                        ..Default::default()
                    }),
                    triggerbot: Some(UniversalTriggerbotPatch {
                        hitbox_multiplier: Some(1.5),
                        release_ms: Some(30),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert!(!settings.universal.aimbot.health_check);
        assert_eq!(settings.universal.aimbot.smoothness_y, 0.35);
        assert_eq!(settings.universal.aimbot.sensitivity, 1.4);
        assert_eq!(
            settings.universal.aimbot.output_mode,
            UniversalOutputMode::CameraSnap
        );
        assert!(settings.universal.silent_aim.enabled);
        assert_eq!(settings.universal.silent_aim.redirect_hold_ms, 24);
        assert_eq!(settings.universal.triggerbot.hitbox_multiplier, 1.5);
        assert_eq!(settings.universal.triggerbot.release_ms, 30);

        let before = settings.clone();
        let result = settings.apply(SettingsPatch {
            universal: Some(UniversalPatch {
                triggerbot: Some(UniversalTriggerbotPatch { release_ms: Some(251), ..Default::default() }),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings, before);

    }

    #[test]
    fn universal_combat_migrates_legacy_aim_values() {

        let raw = serde_json::json!({
            "universal": {
                "aimbot": {
                    "aiming_method": "memory",
                    "smoothness": 0.42,
                    "smoothness_multiplier": 1.7
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);

        assert_eq!(settings.universal.aimbot.smoothness_y, 0.42);
        assert_eq!(settings.universal.aimbot.sensitivity, 1.7);
        assert_eq!(
            settings.universal.aimbot.output_mode,
            UniversalOutputMode::CameraSmooth
        );

    }

    #[test]
    fn universal_combat_migration_prefers_canonical_values_and_legacy_rage() {

        let raw = serde_json::json!({
            "universal": {
                "aimbot": {
                    "output_mode": "camera_smooth",
                    "rage_method_enabled": true,
                    "aiming_method": "mouse",
                    "smoothness": 0.25,
                    "smoothness_y": 0.4,
                    "sensitivity": 2.0,
                    "smoothness_multiplier": 4.0
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);

        assert_eq!(settings.universal.aimbot.smoothness_y, 0.4);
        assert_eq!(settings.universal.aimbot.sensitivity, 2.0);
        assert_eq!(
            settings.universal.aimbot.output_mode,
            UniversalOutputMode::CameraSmooth
        );

        let legacy = serde_json::json!({
            "universal": { "aimbot": { "rage_method_enabled": true } }
        });
        let mut settings = serde_json::from_value::<AppSettings>(legacy.clone()).unwrap();
        settings.universal.migrate_legacy(&legacy);
        assert_eq!(
            settings.universal.aimbot.output_mode,
            UniversalOutputMode::CameraSnap
        );

    }

    #[test]
    fn universal_combat_v2_defaults_are_real_backend_contracts() {

        let settings = AppSettings::default();
        let combat = &settings.universal.combat_v2;

        assert_eq!(combat.schema_version, 2);
        assert_eq!(combat.runtime_mode, UniversalCombatRuntimeMode::Shadow);
        assert_eq!(
            combat.aimbot.targeting.priority,
            UniversalTargetPriority::ClosestToCrosshair
        );
        assert_eq!(combat.aimbot.targeting.fov.unit, UniversalFovUnit::Pixels);
        assert_eq!(combat.aimbot.targeting.fov.anchor, UniversalFovAnchor::Auto);
        assert!(combat.aimbot.targeting.fov.gate_enabled);
        assert!(combat.aimbot.targeting.fov.circle_visible);
        assert_eq!(
            combat.aimbot.targeting.prediction.motion_model,
            UniversalMotionModel::ConstantVelocity
        );
        assert_eq!(
            combat.aimbot.targeting.prediction.lead_mode,
            UniversalLeadMode::AutoLatency
        );
        assert_eq!(
            combat.aimbot.output.mode,
            UniversalCombatOutputMode::MouseRelative
        );
        assert_eq!(
            combat.aimbot.output.smoothing.method,
            UniversalSmoothingMethod::Exponential
        );
        assert_eq!(combat.aimbot.output.smoothing.response_x_ms, 90.0);
        assert_eq!(combat.aimbot.output.smoothing.response_y_ms, 110.0);
        assert_eq!(
            combat.trigger.hit_test,
            UniversalTriggerHitTest::SelectedPart
        );
        assert_eq!(
            combat.silent.method,
            UniversalSilentMethod::PrimitiveClickRedirect
        );

    }

    #[test]
    fn universal_combat_v2_matches_the_shared_contract_fixture() {

        let fixture = serde_json::from_str::<serde_json::Value>(include_str!(
            "../../../../../contracts/universal_combat_v2.json"
        ))
        .unwrap();
        let encoded = serde_json::to_value(&AppSettings::default().universal.combat_v2).unwrap();
        let decoded = serde_json::from_value::<UniversalCombatSettingsV2>(fixture.clone()).unwrap();
        let canonical_fixture = serde_json::to_value(&decoded).unwrap();

        assert_eq!(encoded, canonical_fixture);
        assert_eq!(decoded, AppSettings::default().universal.combat_v2);

    }

    #[test]
    fn universal_combat_v2_patch_is_atomic_and_round_trips_real_methods() {

        let mut settings = AppSettings::default();

        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    combat_v2: Some(UniversalCombatV2Patch {
                        runtime_mode: Some(UniversalCombatRuntimeMode::V2),
                        aimbot: Some(UniversalAimbotV2Patch {
                            targeting: Some(UniversalTargetingPatch {
                                priority: Some(UniversalTargetPriority::Composite),
                                fov: Some(UniversalFovPatch {
                                    unit: Some(UniversalFovUnit::Degrees),
                                    radius: Some(12.0),
                                    anchor: Some(UniversalFovAnchor::Crosshair),
                                    ..Default::default()
                                }),
                                prediction: Some(UniversalPredictionPatch {
                                    enabled: Some(true),
                                    motion_model: Some(UniversalMotionModel::ConstantAcceleration),
                                    lead_mode: Some(UniversalLeadMode::ManualTime),
                                    manual_horizontal_ms: Some(200.0),
                                    manual_vertical_ms: Some(150.0),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            }),
                            output: Some(UniversalOutputPatch {
                                mode: Some(UniversalCombatOutputMode::CameraSmooth),
                                smoothing: Some(UniversalSmoothingPatch {
                                    method: Some(UniversalSmoothingMethod::CriticalSpring),
                                    response_x_ms: Some(120.0),
                                    response_y_ms: Some(140.0),
                                    ..Default::default()
                                }),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        let encoded = serde_json::to_value(&settings.universal.combat_v2).unwrap();
        let decoded = serde_json::from_value::<UniversalCombatSettingsV2>(encoded).unwrap();

        assert_eq!(decoded, settings.universal.combat_v2);
        assert_eq!(decoded.runtime_mode, UniversalCombatRuntimeMode::V2);
        assert_eq!(decoded.aimbot.targeting.fov.unit, UniversalFovUnit::Degrees);
        assert_eq!(
            decoded.aimbot.output.smoothing.method,
            UniversalSmoothingMethod::CriticalSpring
        );

        let before = settings.clone();
        let result = settings.apply(SettingsPatch {
            universal: Some(UniversalPatch {
                combat_v2: Some(UniversalCombatV2Patch {
                    aimbot: Some(UniversalAimbotV2Patch {
                        targeting: Some(UniversalTargetingPatch {
                            prediction: Some(UniversalPredictionPatch {
                                manual_horizontal_ms: Some(251.0),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings, before);

    }

    #[test]
    fn universal_combat_v2_legacy_migration_is_idempotent() {

        let raw = serde_json::json!({
            "universal": {
                "aimbot": {
                    "enabled": true,
                    "aiming_method": "memory",
                    "rage_method_enabled": true,
                    "show_fov_circle": false,
                    "fov": 175.0,
                    "resolver": true,
                    "prediction_enabled": true,
                    "prediction_type": "linear",
                    "prediction_math_mode": "divide",
                    "prediction_time_x": 10.0,
                    "prediction_time_y": 10.0,
                    "smoothness": 0.8,
                    "smoothness_y": 0.75
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);
        let once = serde_json::to_value(&settings.universal.combat_v2).unwrap();
        settings.universal.migrate_legacy(&raw);
        let twice = serde_json::to_value(&settings.universal.combat_v2).unwrap();

        assert_eq!(once, twice);
        assert_eq!(
            settings.universal.combat_v2.runtime_mode,
            UniversalCombatRuntimeMode::Shadow
        );
        assert!(settings.universal.combat_v2.aimbot.binding.enabled);
        assert_eq!(
            settings.universal.combat_v2.aimbot.output.mode,
            UniversalCombatOutputMode::CameraSnap
        );
        assert!(
            !settings
                .universal
                .combat_v2
                .aimbot
                .targeting
                .fov
                .circle_visible
        );
        assert_eq!(
            settings.universal.combat_v2.aimbot.targeting.fov.radius,
            175.0
        );
        assert_eq!(
            settings.universal.combat_v2.aimbot.targeting.motion.source,
            UniversalMotionSource::AutoResolver
        );
        assert_eq!(
            settings
                .universal
                .combat_v2
                .aimbot
                .targeting
                .prediction
                .lead_mode,
            UniversalLeadMode::AutoLatency
        );
        assert_eq!(
            settings.universal.combat_v2.migration_notice,
            Some(UniversalMigrationNotice::LegacyLeadOutOfRange)
        );

    }

    #[test]
    fn universal_combat_v2_migrates_each_legacy_prediction_formula_exactly() {

        let cases = [
            ("multiply", "linear", 20.0, 200.0),
            ("divide", "linear", 500.0, 200.0),
            ("multiply", "exponential", 20.0, 40.0),
            ("divide", "exponential", 2_000.0, 2.5),
        ];

        for (math, prediction_type, value, expected_ms) in cases {

            let raw = serde_json::json!({
                "universal": {
                    "aimbot": {
                        "prediction_enabled": true,
                        "prediction_math_mode": math,
                        "prediction_type": prediction_type,
                        "prediction_time_x": value,
                        "prediction_time_y": value
                    }
                }
            });
            let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

            settings.universal.migrate_legacy(&raw);

            let prediction = &settings.universal.combat_v2.aimbot.targeting.prediction;
            assert_eq!(prediction.lead_mode, UniversalLeadMode::ManualTime);
            assert!((prediction.manual_horizontal_ms - expected_ms).abs() < 0.001);
            assert!((prediction.manual_vertical_ms - expected_ms).abs() < 0.001);

        }

    }

    #[test]
    fn universal_combat_v2_migration_separates_trigger_gate_from_circle_visibility() {

        let raw = serde_json::json!({
            "universal": {
                "triggerbot": {
                    "enabled": true,
                    "keybind": 81,
                    "fov_check": false,
                    "fov": 88.0,
                    "prediction_point_color": "#12ABEF"
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);

        let trigger = &settings.universal.combat_v2.trigger;
        assert!(trigger.binding.enabled);
        assert_eq!(trigger.binding.keybind, 81);
        assert!(!trigger.targeting.fov.gate_enabled);
        assert!(trigger.targeting.fov.circle_visible);
        assert_eq!(trigger.targeting.fov.radius, 88.0);
        assert_eq!(trigger.targeting.prediction.debug_point_color, "#12ABEF");

    }

    #[test]
    fn universal_combat_v2_migration_uses_the_exact_legacy_response_factor() {

        let raw = serde_json::json!({
            "universal": {
                "aimbot": {
                    "smoothing_enabled": true,
                    "smoothness": 0.8,
                    "smoothness_y": 0.6,
                    "sensitivity": 1.5
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);

        let smoothing = &settings.universal.combat_v2.aimbot.output.smoothing;
        let expected_x = -4.0 / (1.0_f32 - 0.03).ln();
        let expected_y = -4.0 / (1.0_f32 - 0.06).ln();
        assert!((smoothing.response_x_ms - expected_x).abs() < 0.001);
        assert!((smoothing.response_y_ms - expected_y).abs() < 0.001);

    }

    #[test]
    fn universal_combat_v2_invalid_or_partial_legacy_lead_fails_to_auto_latency() {

        let raw = serde_json::json!({
            "universal": {
                "aimbot": {
                    "prediction_enabled": true,
                    "prediction_math_mode": "multiply",
                    "prediction_time_x": -1.0,
                    "prediction_time_y": 20.0,
                    "fall_multiplier_enabled": true
                }
            }
        });
        let mut settings = serde_json::from_value::<AppSettings>(raw.clone()).unwrap();

        settings.universal.migrate_legacy(&raw);

        let prediction = &settings.universal.combat_v2.aimbot.targeting.prediction;
        assert_eq!(prediction.lead_mode, UniversalLeadMode::AutoLatency);
        assert_eq!(prediction.manual_horizontal_ms, 0.0);
        assert_eq!(prediction.manual_vertical_ms, 0.0);
        assert_eq!(
            settings.universal.combat_v2.migration_notice,
            Some(UniversalMigrationNotice::LegacyFallModelRemoved)
        );

    }
}
