use super::*;

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(settings.misc.display_fps);
        assert!(settings.misc.display_ping);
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
        assert!(AppSettings::default().misc.stream_proof);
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
        assert_eq!(settings.auto_spam.keybind, 121);
        assert_eq!(settings.auto_spam.rps, 300);
        assert_eq!(settings.manual_spam.keybind, 122);
        assert_eq!(settings.manual_spam.mode, FeatureMode::Hold);
        assert_eq!(settings.manual_spam.target_cps, 300);
        assert_eq!(settings.ability_triggerbot.keybind, 66);
        assert_eq!(settings.ability_triggerbot.mode, FeatureMode::Hold);
        assert_eq!(settings.esp.layout, EspLayout::Combined);
        assert_eq!(settings.player_mods, PlayerModsSettings::default());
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
        assert_eq!(settings.auto_parry.accuracy, 73);
        assert_eq!(settings.auto_parry.game_parry_key, 71);
        assert!(settings.esp.enabled);
        assert_eq!(settings.esp.names_color, "#123456");
        assert!(!settings.misc.stream_proof);
        assert_eq!(settings.triggerbot, TriggerbotSettings::default());
        assert_eq!(
            settings.ability_triggerbot,
            AbilityTriggerbotSettings::default()
        );
        assert_eq!(settings.auto_spam, AutoSpamSettings::default());
        assert_eq!(settings.manual_spam, ManualSpamSettings::default());
        assert_eq!(settings.player_mods, PlayerModsSettings::default());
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
                    ..Default::default()
                }),
                manual_spam: Some(ManualSpamPatch {
                    target_cps: Some(50),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.auto_spam.rps, 1_000);
        assert_eq!(settings.manual_spam.target_cps, 50);

        let result = settings.apply(SettingsPatch {
            auto_spam: Some(AutoSpamPatch {
                rps: Some(49),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(result.is_err());
        assert_eq!(settings.auto_spam.rps, 1_000);
    }

    #[test]
    fn validates_auto_parry_as_one_patch() {
        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    enabled: Some(true),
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
    fn validates_reference_combat_settings_transactionally() {
        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                auto_parry: Some(AutoParryPatch {
                    curve_multiplier: Some(1.25),
                    randomized_curve_multiplier: Some(BoundFeaturePatch {
                        enabled: Some(true),
                        ..Default::default()
                    }),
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
            misc: Some(MiscPatch {
                display_fps: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert!(!settings.misc.display_fps);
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
                esp: Some(EspPatch {
                    layout: Some(EspLayout::External2),
                    ..Default::default()
                }),
                player_mods: Some(PlayerModsPatch {
                    walkspeed_enabled: Some(true),
                    walkspeed: Some(64.0),
                    fly_speed: Some(75.0),
                    ..Default::default()
                }),
                fastflags: Some(FastFlagPatch {
                    fps_boost: Some(true),
                    ..Default::default()
                }),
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
            player_mods: Some(PlayerModsPatch {
                walkspeed: Some(900.0),
                ..Default::default()
            }),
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
    fn external2_names_match_the_frontend_and_accept_legacy_settings() {
        assert_eq!(
            serde_json::to_string(&CombatLogicMode::External2).unwrap(),
            "\"external_2\""
        );
        assert_eq!(
            serde_json::to_string(&EspLayout::External2).unwrap(),
            "\"external_2\""
        );
        assert_eq!(
            serde_json::from_str::<CombatLogicMode>("\"external2\"").unwrap(),
            CombatLogicMode::External2
        );
        assert_eq!(
            serde_json::from_str::<EspLayout>("\"external2\"").unwrap(),
            EspLayout::External2
        );
    }

    #[test]
    fn applies_universal_external2_style_and_colors() {
        let mut settings = AppSettings::default();
        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    esp: Some(UniversalEspPatch {
                        style: Some(UniversalEspStyle::External2),
                        external_2_box_color: Some("#202122".to_string()),
                        external_2_chams_color: Some("#FF5A63".to_string()),
                        external_2_glow_color: Some("#EE4A55".to_string()),
                        external_2_health_bar_color: Some("#35C56B".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        assert_eq!(settings.universal.esp.style, UniversalEspStyle::External2);
        assert_eq!(settings.universal.esp.external_2_box_color, "#202122");
        assert_eq!(settings.universal.esp.external_2_chams_color, "#FF5A63");
        assert_eq!(settings.universal.esp.external_2_glow_color, "#EE4A55");
        assert_eq!(
            settings.universal.esp.external_2_health_bar_color,
            "#35C56B"
        );
    }

    #[test]
    fn universal_external2_style_accepts_legacy_missing_fields() {
        let settings: AppSettings = serde_json::from_str(
            r##"{
                "universal": {
                    "esp": {
                        "enabled": true,
                        "style": "external2"
                    }
                }
            }"##,
        )
        .unwrap();

        assert!(settings.universal.esp.enabled);
        assert_eq!(settings.universal.esp.style, UniversalEspStyle::External2);
        assert_eq!(settings.universal.esp.external_2_box_color, "#202020");
    }
}
