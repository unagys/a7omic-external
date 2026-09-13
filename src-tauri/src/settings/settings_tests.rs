use super::*;

#[test]
fn vd_item_readiness_is_independent_default_off_and_persistent() {
    let old: ViolenceDistrictVisualSettings = serde_json::from_str("{}").unwrap();
    assert!(!old.item_readiness);
    let mut settings = AppSettings::default();
    let before = settings.clone();
    let patch = serde_json::from_value(serde_json::json!({
        "violence_district": { "visuals": { "item_readiness": true } }
    }))
    .unwrap();
    settings.apply(patch).unwrap();
    let restored: AppSettings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert!(restored.violence_district.visuals.item_readiness);
    settings.violence_district.visuals.item_readiness = false;
    assert_eq!(settings, before);
}

#[test]
fn vd_esp_presets_survive_save_and_old_settings_keep_detailed() {
    let old: ViolenceDistrictVisualSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(old.esp_preset, ViolenceDistrictEspPreset::Detailed);
    let mut settings = AppSettings::default();
    for (name, preset) in [
        ("minimal", ViolenceDistrictEspPreset::Minimal),
        ("contextual", ViolenceDistrictEspPreset::Contextual),
        ("focus", ViolenceDistrictEspPreset::Focus),
        ("detailed", ViolenceDistrictEspPreset::Detailed),
    ] {
        let patch = serde_json::from_value(
            serde_json::json!({ "violence_district": { "visuals": { "esp_preset": name } } }),
        )
        .unwrap();
        settings.apply(patch).unwrap();
        let restored: AppSettings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(restored.violence_district.visuals.esp_preset, preset);
        assert_eq!(restored.violence_district.visuals.esp, old.esp);
    }
    assert!(
        serde_json::from_value::<SettingsPatch>(
            serde_json::json!({ "violence_district": { "visuals": { "esp_preset": "unknown" } } })
        )
        .is_err()
    );
}

#[test]
fn nearby_alert_settings_round_trip_and_reject_invalid_ranges_atomically() {
    let mut settings = AppSettings::default();
    let patch = serde_json::from_value(serde_json::json!({
        "violence_district": { "alerts": {
            "killer_nearby": true,
            "killer_nearby_range": 35.0,
            "killer_nearby_rearm_range": 45.0
        }}
    }))
    .unwrap();
    settings.apply(patch).unwrap();
    let encoded = serde_json::to_value(&settings).unwrap();
    assert_eq!(
        encoded["violence_district"]["alerts"]["killer_nearby"],
        true
    );
    assert_eq!(
        encoded["violence_district"]["alerts"]["killer_nearby_range"],
        35.0
    );
    let restored: AppSettings = serde_json::from_value(encoded.clone()).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(), encoded);

    let invalid = serde_json::from_value(serde_json::json!({
        "violence_district": { "alerts": {
            "killer_nearby": false,
            "killer_nearby_rearm_range": 20.0
        }}
    }))
    .unwrap();
    assert!(settings.apply(invalid).is_err());
    assert_eq!(serde_json::to_value(settings).unwrap(), encoded);
}

#[test]
fn settings_payload_contains_only_v2_surfaces() {
    let value = serde_json::to_value(AppSettings::default()).unwrap();
    let object = value.as_object().unwrap();
    assert_eq!(object.len(), 4);
    assert!(object.contains_key("application"));
    assert!(object.contains_key("blade_ball"));
    assert!(object.contains_key("universal"));
    assert!(object.contains_key("violence_district"));
    assert!(
        AppSettings::default()
            .application
            .preferences
            .behavior
            .display_fps
    );
    assert!(
        AppSettings::default()
            .application
            .preferences
            .behavior
            .display_ping
    );
}

#[test]
fn application_defaults_disable_streamproof_and_use_semicolon() {
    let application = AppSettings::default().application;

    assert!(!application.security.stream_proof);
    assert_eq!(application.preferences.keybinds.menu_keybind, 0xBA);
}

#[test]
fn snow_effect_defaults_off_and_survives_settings_round_trip() {
    let old: ApplicationSettings = serde_json::from_str("{}").unwrap();
    assert!(!old.preferences.interface.snow_effect);

    let mut settings = AppSettings::default();
    let patch = serde_json::from_value(serde_json::json!({
        "application": {
            "preferences": {
                "interface": { "snow_effect": true }
            }
        }
    }))
    .unwrap();

    settings.apply(patch).unwrap();
    let restored: AppSettings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();

    assert!(restored.application.preferences.interface.snow_effect);
}

#[test]
fn applies_violence_district_visuals_without_replacing_sibling_toggles() {
    let mut settings = AppSettings::default();
    settings.violence_district.visuals.no_fog = true;

    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                visuals: Some(ViolenceDistrictVisualPatch {
                    full_bright: Some(true),
                    no_blur: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.violence_district.visuals.full_bright);
    assert!(settings.violence_district.visuals.no_fog);
    assert!(settings.violence_district.visuals.no_blur);
}

#[test]
fn applies_violence_district_player_settings_without_replacing_visuals() {
    let mut settings = AppSettings::default();
    settings.violence_district.visuals.no_fog = true;

    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                player: Some(ViolenceDistrictPlayerPatch {
                    auto_crouch: Some(true),
                    crouch_distance: Some(14.0),
                    crouch_key: Some(0x43),
                    walk_speed: Some(true),
                    speed: Some(200.0),
                    jump_mode: Some(ViolenceDistrictJumpMode::Height),
                    jump_power: Some(72.0),
                    jump_height: Some(9.5),
                    no_stun: Some(true),
                    no_fall_damage: Some(false),
                    auto_wiggle: Some(true),
                    fov_override: Some(true),
                    fov: Some(10.0),
                    no_camera_shake: Some(true),
                    third_person: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.violence_district.player.auto_crouch);
    assert_eq!(settings.violence_district.player.crouch_distance, 14.0);
    assert_eq!(settings.violence_district.player.crouch_key, 0x43);
    assert!(settings.violence_district.player.walk_speed);
    assert_eq!(settings.violence_district.player.speed, 150.0);
    assert_eq!(
        settings.violence_district.player.jump_mode,
        ViolenceDistrictJumpMode::Height
    );
    assert_eq!(settings.violence_district.player.jump_power, 72.0);
    assert_eq!(settings.violence_district.player.jump_height, 9.5);
    assert!(settings.violence_district.player.no_stun);
    assert!(!settings.violence_district.player.no_fall_damage);
    assert!(settings.violence_district.player.auto_wiggle);
    assert!(settings.violence_district.player.fov_override);
    assert_eq!(settings.violence_district.player.fov, 50.0);
    assert!(settings.violence_district.player.no_camera_shake);
    assert!(settings.violence_district.player.third_person);
    assert!(settings.violence_district.visuals.no_fog);

    let before = settings.clone();
    let result = settings.apply(SettingsPatch {
        violence_district: Some(ViolenceDistrictPatch {
            player: Some(ViolenceDistrictPlayerPatch {
                speed: Some(f32::NAN),
                fov: Some(82.0),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        result.unwrap_err(),
        "Violence District player speed must be finite"
    );
    assert_eq!(settings, before);

    let result = settings.apply(SettingsPatch {
        violence_district: Some(ViolenceDistrictPatch {
            player: Some(ViolenceDistrictPlayerPatch {
                jump_mode: Some(ViolenceDistrictJumpMode::Power),
                jump_power: Some(f32::NAN),
                fov: Some(82.0),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        result.unwrap_err(),
        "Violence District jump power must be between 0 and 1000"
    );
    assert_eq!(settings, before);

    let result = settings.apply(SettingsPatch {
        violence_district: Some(ViolenceDistrictPatch {
            player: Some(ViolenceDistrictPlayerPatch {
                crouch_distance: Some(f32::NAN),
                crouch_key: Some(0x43),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        result.unwrap_err(),
        "Violence District crouch detection distance must be between 1 and 50"
    );
    assert_eq!(settings, before);

    let result = settings.apply(SettingsPatch {
        violence_district: Some(ViolenceDistrictPatch {
            player: Some(ViolenceDistrictPlayerPatch {
                crouch_key: Some(0x01),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(
        result.unwrap_err(),
        "Violence District crouch key must be a keyboard binding"
    );
    assert_eq!(settings, before);
}

#[test]
fn auto_wiggle_restores_from_persistence() {
    let raw = serde_json::json!({
        "violence_district": {
            "player": {
                "auto_wiggle": true,
                "jump_height": 64.0,
                "jump_power": true
            }
        }
    });

    let settings = serde_json::from_value::<AppSettings>(raw).unwrap();

    assert!(settings.violence_district.player.auto_wiggle);
    assert!(!settings.violence_district.player.fov_override);
    assert_eq!(
        settings.violence_district.player.jump_mode,
        ViolenceDistrictJumpMode::Disabled
    );
    assert_eq!(settings.violence_district.player.jump_power, 50.0);
    assert_eq!(settings.violence_district.player.jump_height, 64.0);
}

#[test]
fn applies_violence_district_world_settings_atomically() {
    let mut settings = AppSettings::default();
    settings.violence_district.player.auto_wiggle = true;
    settings.violence_district.world.heal_range = 9.0;

    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                world: Some(ViolenceDistrictWorldPatch {
                    auto_generator: Some(true),
                    auto_skill_check: Some(true),
                    skill_check_delay_ms: Some(900),
                    generator_range: Some(99.0),
                    auto_heal_teammates: Some(true),
                    heal_range: Some(f32::NAN),
                    auto_unhook: Some(true),
                    auto_pallet: Some(true),
                    auto_vault: Some(true),
                    auto_open_exit_gate: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    let world = settings.violence_district.world;
    assert!(world.auto_generator);
    assert!(world.auto_skill_check);
    assert_eq!(world.skill_check_delay_ms, 500);
    assert_eq!(world.generator_range, 50.0);
    assert!(world.auto_heal_teammates);
    assert_eq!(world.heal_range, 9.0);
    assert!(world.auto_unhook);
    assert!(world.auto_pallet);
    assert!(world.auto_vault);
    assert!(world.auto_open_exit_gate);
    assert!(settings.violence_district.player.auto_wiggle);
}

#[test]
fn applies_violence_district_auto_parry_settings_atomically() {
    let mut settings = AppSettings::default();

    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                combat: Some(ViolenceDistrictCombatPatch {
                    auto_parry: Some(true),
                    parry_mode: Some(ViolenceDistrictParryMode::Aggressive),
                    parry_distance: Some(80.0),
                    reaction_delay_ms: Some(35),
                    require_facing: Some(false),
                    prediction: Some(true),
                    prediction_strength: Some(120.0),
                    parry_cooldown_ms: Some(3_000),
                    parry_key: Some(0x46),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    let combat = settings.violence_district.combat;
    assert!(combat.auto_parry);
    assert_eq!(combat.parry_mode, ViolenceDistrictParryMode::Aggressive);
    assert_eq!(combat.parry_distance, 50.0);
    assert_eq!(combat.reaction_delay_ms, 35);
    assert!(!combat.require_facing);
    assert!(combat.prediction);
    assert_eq!(combat.prediction_strength, 100.0);
    assert_eq!(combat.parry_cooldown_ms, 2_500);
    assert_eq!(combat.parry_key, 0x46);
}

#[test]
fn violence_district_parry_activation_allows_unbound_and_rejects_right_mouse() {
    let mut settings = AppSettings::default();
    assert_eq!(settings.violence_district.combat.parry_key, 0);
    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                combat: Some(ViolenceDistrictCombatPatch {
                    parry_key: Some(0x46),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(settings.violence_district.combat.parry_key, 0x46);

    let error = settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                combat: Some(ViolenceDistrictCombatPatch {
                    parry_key: Some(0x02),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap_err();
    assert!(error.contains("cannot be right mouse"));
    assert_eq!(settings.violence_district.combat.parry_key, 0x46);

    settings
        .apply(SettingsPatch {
            violence_district: Some(ViolenceDistrictPatch {
                combat: Some(ViolenceDistrictCombatPatch {
                    parry_key: Some(0),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(settings.violence_district.combat.parry_key, 0);
}

#[test]
fn applies_blade_ball_combat_and_ability_esp_atomically() {
    let mut settings = AppSettings::default();
    assert_eq!(
        settings.blade_ball.auto_parry.auto_curve.camera_sensitivity,
        0.2
    );
    assert!(!settings.blade_ball.ball_stats.targeting.enabled);
    assert!(!settings.blade_ball.ball_stats.speed.enabled);
    assert!(!settings.blade_ball.ball_stats.peak_speed.enabled);
    assert!(!settings.blade_ball.ball_stats.distance.enabled);
    assert!(!settings.blade_ball.ball_stats.dot.enabled);
    assert!(!settings.blade_ball.ball_stats.curve_check.enabled);
    assert_eq!(settings.blade_ball.ball_stats.targeting.color, "#FFFFFF");
    assert_eq!(settings.blade_ball.ball_stats.speed.color, "#FFFFFF");
    assert_eq!(settings.blade_ball.ball_stats.peak_speed.color, "#00FFFF");
    assert_eq!(settings.blade_ball.ball_stats.distance.color, "#FFFFFF");
    assert_eq!(settings.blade_ball.ball_stats.dot.color, "#FFFFFF");
    assert_eq!(settings.blade_ball.ball_stats.curve_check.color, "#FFFFFF");
    settings
        .apply(SettingsPatch {
            blade_ball: Some(BladeBallPatch {
                auto_parry: Some(BladeBallAutoParryPatch {
                    aerodynamic_slash_detection: Some(true),
                    anti_phantom: Some(BladeBallAntiPhantomPatch {
                        binding: Some(BoundFeaturePatch {
                            enabled: Some(true),
                            keybind: Some(0x77),
                            mode: Some(FeatureMode::Toggle),
                            ..Default::default()
                        }),
                        protection_type: Some(BladeBallAntiPhantomProtection::UseAbility),
                    }),
                    enabled: Some(true),
                    keybind: Some(0x75),
                    mode: Some(FeatureMode::Hold),
                    notify: Some(false),
                    parry_type: Some(BladeBallParryType::Mouse),
                    parry_key: Some(0x46),
                    curve_multiplier: Some(1.25),
                    dot_protection: Some(false),
                    stationary_ball_protection: Some(true),
                    singularity_check: Some(BoundFeaturePatch {
                        enabled: Some(true),
                        ..Default::default()
                    }),
                    cooldown_protection: Some(BoundFeaturePatch {
                        keybind: Some(0x51),
                        ..Default::default()
                    }),
                    randomized_curve_multiplier: Some(BoundFeaturePatch {
                        enabled: Some(true),
                        ..Default::default()
                    }),
                    min_curve_multiplier: Some(0.7),
                    max_curve_multiplier: Some(1.4),
                    auto_curve: Some(BladeBallAutoCurvePatch {
                        binding: Some(BoundFeaturePatch {
                            enabled: Some(true),
                            keybind: Some(0x76),
                            mode: Some(FeatureMode::Toggle),
                            ..Default::default()
                        }),
                        mode: Some(BladeBallAutoCurveMode::Randomized),
                        customize_angle: Some(true),
                        backwards_y: Some(420.0),
                        accelerated_y: Some(510.0),
                        camera_sensitivity: Some(0.75),
                    }),
                }),
                ball_stats: Some(BladeBallBallStatsPatch {
                    targeting: Some(BladeBallBallStatPatch {
                        enabled: Some(true),
                        color: Some("#123abc".to_string()),
                    }),
                    peak_speed: Some(BladeBallBallStatPatch {
                        enabled: Some(true),
                        color: Some("#00ffff".to_string()),
                    }),
                    ..Default::default()
                }),
                esp: Some(BladeBallEspPatch {
                    enabled: Some(true),
                    ability_esp: Some(true),
                    ability_esp_color: Some("#ff6b6b".to_string()),
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.blade_ball.esp.enabled);
    assert!(settings.blade_ball.esp.ability_esp);
    assert_eq!(settings.blade_ball.esp.ability_esp_color, "#FF6B6B");
    assert!(settings.blade_ball.ball_stats.targeting.enabled);
    assert_eq!(settings.blade_ball.ball_stats.targeting.color, "#123ABC");
    assert!(settings.blade_ball.ball_stats.peak_speed.enabled);
    assert_eq!(settings.blade_ball.ball_stats.peak_speed.color, "#00FFFF");
    assert!(settings.blade_ball.auto_parry.enabled);
    assert!(settings.blade_ball.auto_parry.anti_phantom.binding.enabled);
    assert_eq!(
        settings.blade_ball.auto_parry.anti_phantom.binding.keybind,
        0x77
    );
    assert_eq!(
        settings.blade_ball.auto_parry.anti_phantom.binding.mode,
        FeatureMode::Toggle
    );
    assert_eq!(
        settings.blade_ball.auto_parry.anti_phantom.protection_type,
        BladeBallAntiPhantomProtection::UseAbility
    );
    assert_eq!(settings.blade_ball.auto_parry.keybind, 0x75);
    assert_eq!(settings.blade_ball.auto_parry.mode, FeatureMode::Hold);
    assert!(!settings.blade_ball.auto_parry.notify);
    assert_eq!(
        settings.blade_ball.auto_parry.parry_type,
        BladeBallParryType::Mouse
    );
    assert_eq!(settings.blade_ball.auto_parry.parry_key, 0x46);
    assert_eq!(settings.blade_ball.auto_parry.curve_multiplier, 1.25);
    assert!(!settings.blade_ball.auto_parry.dot_protection);
    assert!(settings.blade_ball.auto_parry.stationary_ball_protection);
    assert!(settings.blade_ball.auto_parry.singularity_check.enabled);
    assert_eq!(
        settings.blade_ball.auto_parry.cooldown_protection.keybind,
        0x51
    );
    assert!(
        settings
            .blade_ball
            .auto_parry
            .randomized_curve_multiplier
            .enabled
    );
    assert_eq!(settings.blade_ball.auto_parry.min_curve_multiplier, 0.7);
    assert_eq!(settings.blade_ball.auto_parry.max_curve_multiplier, 1.4);
    assert!(settings.blade_ball.auto_parry.auto_curve.binding.enabled);
    assert_eq!(
        settings.blade_ball.auto_parry.auto_curve.binding.keybind,
        0x76
    );
    assert_eq!(
        settings.blade_ball.auto_parry.auto_curve.mode,
        BladeBallAutoCurveMode::Randomized
    );
    assert!(settings.blade_ball.auto_parry.auto_curve.customize_angle);
    assert_eq!(settings.blade_ball.auto_parry.auto_curve.backwards_y, 420.0);
    assert_eq!(
        settings.blade_ball.auto_parry.auto_curve.accelerated_y,
        510.0
    );
    assert_eq!(
        settings.blade_ball.auto_parry.auto_curve.camera_sensitivity,
        0.75
    );

    let before = settings.blade_ball.clone();
    assert!(
        settings
            .apply(SettingsPatch {
                blade_ball: Some(BladeBallPatch {
                    ball_stats: Some(BladeBallBallStatsPatch {
                        speed: Some(BladeBallBallStatPatch {
                            enabled: Some(true),
                            color: Some("invalid".to_string()),
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(settings.blade_ball, before);
}

#[test]
fn applies_universal_visual_settings_atomically() {
    let mut settings = AppSettings::default();
    settings
        .apply(SettingsPatch {
            universal: Some(UniversalPatch {
                esp: Some(UniversalEspPatch {
                    box_fill_opacity: Some(0.25),
                    box_filled: Some(true),
                    box_thickness: Some(2.5),
                    box_type: Some("cube".to_string()),
                    fixed_height: Some(120.0),
                    sizing_type: Some("fixed".to_string()),
                    chams_enabled: Some(true),
                    chams_fill_opacity: Some(0.7),
                    chams_hidden_fill_color: Some("#AA1020".to_string()),
                    chams_through_walls: Some(false),
                    enemy_esp: Some(true),
                    fade_distance: Some(600.0),
                    font: Some("inter".to_string()),
                    font_size: Some(14.0),
                    glow: Some(true),
                    glow_color: Some("#5588FF".to_string()),
                    glow_thickness: Some(4.0),
                    head_dot_glow: Some(true),
                    head_dot_glow_color: Some("#FFFFFF".to_string()),
                    head_dot_glow_size: Some(8.0),
                    health_based_color: Some(true),
                    health_high_color: Some("#22EE55".to_string()),
                    health_low_color: Some("#EE2255".to_string()),
                    health_text_position: Some("right".to_string()),
                    ignore_friends: Some(false),
                    offscreen_style: Some("avatar_chip".to_string()),
                    profile_picture: Some(true),
                    self_esp: Some(true),
                    target_highlight: Some(true),
                    team_check: Some(false),
                    team_color: Some("#3040BB".to_string()),
                    team_esp: Some(true),
                    tracer_origin: Some("mouse".to_string()),
                    tracer_thickness: Some(2.0),
                    text_background: Some(true),
                    text_background_color: Some("#101820".to_string()),
                    text_gradient: Some(true),
                    text_gradient_color: Some("#90E0FF".to_string()),
                    wallcheck: Some(true),
                    display_name: Some(true),
                    tracers: Some(true),
                    visible_color: Some("#202122".to_string()),
                    ..Default::default()
                }),
                utilities: Some(UniversalUtilitiesPatch {
                    crosshair: Some(UniversalCrosshairPatch {
                        enabled: Some(true),
                        color: Some("#DDEEFF".to_string()),
                        size: Some(8.0),
                        gap: Some(4.0),
                        dot: Some(true),
                        dot_color: Some("#12ABEF".to_string()),
                        dot_color_enabled: Some(true),
                        dot_scale: Some(1.5),
                        follow_target: Some(true),
                        lines: Some(false),
                        opacity: Some(0.75),
                        outline: Some(true),
                        outline_color: Some("#101010".to_string()),
                        outline_thickness: Some(2.0),
                        rotation: Some(45.0),
                        segments: Some(6),
                        spin_enabled: Some(true),
                        spin_speed: Some(180.0),
                        target_color: Some("#FFCC00".to_string()),
                        target_color_enabled: Some(true),
                        thickness: Some(2.0),
                        ..Default::default()
                    }),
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
    assert!(!settings.universal.esp.ignore_friends);
    assert!(settings.universal.esp.profile_picture);
    assert!(settings.universal.esp.text_background);
    assert_eq!(settings.universal.esp.text_background_color, "#101820");
    assert!(settings.universal.esp.text_gradient);
    assert_eq!(settings.universal.esp.text_gradient_color, "#90E0FF");
    assert_eq!(settings.universal.esp.offscreen_style, "avatar_chip");
    assert!(!settings.universal.esp.team_check);
    assert!(settings.universal.esp.team_esp);
    assert!(settings.universal.esp.box_filled);
    assert_eq!(settings.universal.esp.box_type, "cube");
    assert_eq!(settings.universal.esp.sizing_type, "fixed");
    assert_eq!(settings.universal.esp.fixed_height, 120.0);
    assert!(settings.universal.esp.glow);
    assert!(settings.universal.esp.head_dot_glow);
    assert!(settings.universal.esp.health_based_color);
    assert_eq!(settings.universal.esp.health_text_position, "right");
    assert!(settings.universal.esp.self_esp);
    assert_eq!(settings.universal.esp.fade_distance, 600.0);
    assert!(settings.universal.esp.chams_enabled);
    assert!(!settings.universal.esp.chams_through_walls);
    assert_eq!(settings.universal.esp.chams_hidden_fill_color, "#AA1020");
    assert_eq!(settings.universal.esp.tracer_origin, "mouse");
    assert_eq!(settings.universal.esp.visible_color, "#202122");
    assert!(settings.universal.utilities.crosshair.enabled);
    assert_eq!(settings.universal.utilities.crosshair.color, "#DDEEFF");
    assert_eq!(settings.universal.utilities.crosshair.size, 8.0);
    assert_eq!(settings.universal.utilities.crosshair.gap, 4.0);
    assert_eq!(settings.universal.utilities.crosshair.thickness, 2.0);
    assert_eq!(settings.universal.utilities.crosshair.dot_scale, 1.5);
    assert_eq!(
        settings.universal.utilities.crosshair.outline_thickness,
        2.0
    );
    assert!(settings.universal.utilities.crosshair.dot);
    assert!(settings.universal.utilities.crosshair.dot_color_enabled);
    assert_eq!(settings.universal.utilities.crosshair.dot_color, "#12ABEF");
    assert!(!settings.universal.utilities.crosshair.lines);
    assert_eq!(settings.universal.utilities.crosshair.opacity, 0.75);
    assert_eq!(settings.universal.utilities.crosshair.rotation, 45.0);
    assert!(settings.universal.utilities.crosshair.follow_target);
    assert_eq!(settings.universal.utilities.crosshair.segments, 6);
    assert!(settings.universal.utilities.crosshair.spin_enabled);
    assert_eq!(settings.universal.utilities.crosshair.spin_speed, 180.0);
    assert!(settings.universal.utilities.crosshair.target_color_enabled);

    let before = settings.universal.clone();
    assert!(
        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    utilities: Some(UniversalUtilitiesPatch {
                        crosshair: Some(UniversalCrosshairPatch {
                            size: Some(31.0),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(settings.universal, before);

    let before = settings.universal.clone();
    assert!(
        settings
            .apply(SettingsPatch {
                universal: Some(UniversalPatch {
                    esp: Some(UniversalEspPatch {
                        offscreen_style: Some("unknown".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .is_err()
    );
    assert_eq!(settings.universal, before);
}

#[test]
fn applies_universal_world_settings_without_replacing_player_mods() {
    let mut settings = AppSettings::default();
    settings.universal.player_mods.walkspeed.binding.enabled = true;

    settings
        .apply(SettingsPatch {
            universal: Some(UniversalPatch {
                world: Some(UniversalWorldPatch {
                    time: Some(UniversalWorldValuePatch {
                        enabled: Some(true),
                        value: Some(18.5),
                    }),
                    brightness: Some(UniversalWorldValuePatch {
                        enabled: Some(true),
                        value: Some(3.25),
                    }),
                    ambient: Some(UniversalWorldColorPatch {
                        enabled: Some(true),
                        color: Some("#243447".to_string()),
                    }),
                    fog: Some(UniversalFogPatch {
                        enabled: Some(true),
                        start: Some(25.0),
                        end: Some(2_500.0),
                        color: Some("#405060".to_string()),
                    }),
                    exposure: Some(UniversalWorldValuePatch {
                        enabled: Some(true),
                        value: Some(1.5),
                    }),
                    sky: Some(UniversalSkyPatch {
                        enabled: Some(true),
                        skybox_bk: Some("159454299".to_string()),
                        skybox_dn: Some("159454296".to_string()),
                        skybox_ft: Some("159454293".to_string()),
                        skybox_lf: Some("159454286".to_string()),
                        skybox_rt: Some("159454300".to_string()),
                        skybox_up: Some("159454288".to_string()),
                    }),
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.universal.world.time.enabled);
    assert_eq!(settings.universal.world.time.value, 18.5);
    assert!(settings.universal.world.brightness.enabled);
    assert_eq!(settings.universal.world.brightness.value, 3.25);
    assert!(settings.universal.world.ambient.enabled);
    assert_eq!(settings.universal.world.ambient.color, "#243447");
    assert!(settings.universal.world.fog.enabled);
    assert_eq!(settings.universal.world.fog.start, 25.0);
    assert_eq!(settings.universal.world.fog.end, 2_500.0);
    assert_eq!(settings.universal.world.fog.color, "#405060");
    assert!(settings.universal.world.exposure.enabled);
    assert_eq!(settings.universal.world.exposure.value, 1.5);
    assert!(settings.universal.world.sky.enabled);
    assert_eq!(settings.universal.world.sky.skybox_bk, "159454299");
    assert_eq!(settings.universal.world.sky.skybox_up, "159454288");
    assert!(settings.universal.player_mods.walkspeed.binding.enabled);
}

#[test]
fn applies_universal_desync_and_timer_without_replacing_other_player_mods() {
    let mut settings = AppSettings::default();
    settings.universal.player_mods.walkspeed.binding.enabled = true;

    settings
        .apply(SettingsPatch {
            universal: Some(UniversalPatch {
                player_mods: Some(UniversalPlayerModsPatch {
                    desync: Some(UniversalDesyncPatch {
                        binding: Some(BoundFeaturePatch {
                            enabled: Some(true),
                            keybind: Some(0x56),
                            ..Default::default()
                        }),
                        remove_walk_animation: Some(true),
                        display_server_position: Some(false),
                        reset_on_desync_off: Some(true),
                        use_tick: Some(false),
                        interval_ms: Some(250),
                    }),
                    timer: Some(UniversalTimerPatch {
                        binding: Some(BoundFeaturePatch {
                            enabled: Some(true),
                            keybind: Some(0x54),
                            ..Default::default()
                        }),
                        multiply: Some(4.0),
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.universal.player_mods.desync.binding.enabled);
    assert_eq!(settings.universal.player_mods.desync.binding.keybind, 0x56);
    assert!(settings.universal.player_mods.desync.remove_walk_animation);
    assert!(
        !settings
            .universal
            .player_mods
            .desync
            .display_server_position
    );
    assert!(!settings.universal.player_mods.desync.use_tick);
    assert_eq!(settings.universal.player_mods.desync.interval_ms, 250);
    assert!(settings.universal.player_mods.timer.binding.enabled);
    assert_eq!(settings.universal.player_mods.timer.binding.keybind, 0x54);
    assert_eq!(settings.universal.player_mods.timer.multiply, 4.0);
    assert!(settings.universal.player_mods.walkspeed.binding.enabled);
}

#[test]
fn invalid_universal_desync_or_timer_patch_is_atomic() {
    for patch in [
        UniversalPlayerModsPatch {
            desync: Some(UniversalDesyncPatch {
                interval_ms: Some(1_001),
                ..Default::default()
            }),
            ..Default::default()
        },
        UniversalPlayerModsPatch {
            timer: Some(UniversalTimerPatch {
                multiply: Some(2.5),
                ..Default::default()
            }),
            ..Default::default()
        },
    ] {
        let mut settings = AppSettings::default();
        let before = settings.clone();
        let result = settings.apply(SettingsPatch {
            universal: Some(UniversalPatch {
                player_mods: Some(patch),
                ..Default::default()
            }),
            ..Default::default()
        });

        assert!(result.is_err());
        assert_eq!(settings, before);
    }
}

#[test]
fn invalid_universal_world_patch_does_not_mutate_settings() {
    let mut settings = AppSettings::default();
    let before = settings.clone();

    let result = settings.apply(SettingsPatch {
        universal: Some(UniversalPatch {
            world: Some(UniversalWorldPatch {
                fog: Some(UniversalFogPatch {
                    enabled: Some(true),
                    start: Some(900.0),
                    end: Some(100.0),
                    color: None,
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
fn universal_combat_v2_matches_the_shared_contract_fixture() {
    let fixture = serde_json::from_str::<serde_json::Value>(include_str!(
        "../../../contracts/universal_combat_v2.json"
    ))
    .unwrap();
    let encoded = serde_json::to_value(&AppSettings::default().universal.combat_v2).unwrap();
    let decoded = serde_json::from_value::<UniversalCombatSettingsV2>(fixture).unwrap();
    assert_eq!(encoded, serde_json::to_value(&decoded).unwrap());
}

#[test]
fn invalid_universal_patch_does_not_mutate_settings() {
    let mut settings = AppSettings::default();
    let before = settings.clone();
    let result = settings.apply(SettingsPatch {
        universal: Some(UniversalPatch {
            triggerbot: Some(UniversalTriggerbotPatch {
                release_ms: Some(251),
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
fn custom_fastflags_round_trip_and_reject_invalid_values_atomically() {
    let mut settings = AppSettings::default();
    let patch = serde_json::from_value(serde_json::json!({
        "universal": { "fastflags": {
            "custom_values": { "DFIntClientPacketMaxFrameMicroseconds": 333 },
            "excluded_flags": ["FFlagDebugGraphicsPreferD3D11"]
        } }
    }))
    .unwrap();

    settings.apply(patch).unwrap();
    let encoded = serde_json::to_value(&settings).unwrap();
    assert_eq!(
        encoded["universal"]["fastflags"]["custom_values"]["DFIntClientPacketMaxFrameMicroseconds"],
        333
    );
    assert_eq!(
        encoded["universal"]["fastflags"]["excluded_flags"][0],
        "FFlagDebugGraphicsPreferD3D11"
    );

    let before = settings.clone();
    let invalid = serde_json::from_value(serde_json::json!({
        "universal": { "fastflags": {
            "custom_values": { "DFIntClientPacketMaxFrameMicroseconds": "fast" }
        } }
    }))
    .unwrap();
    assert!(settings.apply(invalid).is_err());
    assert_eq!(settings, before);
}

#[test]
fn legacy_universal_aim_values_still_migrate_once() {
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
fn waypoint_persistence_rejects_duplicate_ids_and_invalid_positions() {
    let mut settings = AppSettings::default();
    let waypoint = UniversalWaypointSettings {
        id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
        name: "spawn".to_string(),
        place_id: 1818,
        position: crate::shared::shared_math::Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
        created_at_ms: 5,
    };
    settings
        .universal
        .utilities
        .waypoints
        .push(waypoint.clone());
    assert!(settings.validate_for_persistence().is_ok());

    let mut duplicate = settings.clone();
    duplicate.universal.utilities.waypoints.push(waypoint);
    assert!(duplicate.validate_for_persistence().is_err());

    settings.universal.utilities.waypoints[0].position.x = f32::NAN;
    assert!(settings.validate_for_persistence().is_err());
}
