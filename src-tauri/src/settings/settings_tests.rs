use super::*;

#[test]
fn settings_payload_contains_only_v2_surfaces() {
    let value = serde_json::to_value(AppSettings::default()).unwrap();
    let object = value.as_object().unwrap();
    assert_eq!(object.len(), 4);
    assert!(object.contains_key("application"));
    assert!(object.contains_key("blade_ball"));
    assert!(object.contains_key("universal"));
    assert!(object.contains_key("violence_district"));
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
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.violence_district.visuals.full_bright);
    assert!(settings.violence_district.visuals.no_fog);
    assert!(settings.violence_district.visuals.no_blur);
}

#[test]
fn applies_blade_ball_ability_esp_atomically() {
    let mut settings = AppSettings::default();
    settings
        .apply(SettingsPatch {
            blade_ball: Some(BladeBallPatch {
                esp: Some(BladeBallEspPatch {
                    enabled: Some(true),
                    ability_esp: Some(true),
                    ability_esp_color: Some("#ff6b6b".to_string()),
                }),
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.blade_ball.esp.enabled);
    assert!(settings.blade_ball.esp.ability_esp);
    assert_eq!(settings.blade_ball.esp.ability_esp_color, "#FF6B6B");
}

#[test]
fn applies_universal_esp_settings_atomically() {
    let mut settings = AppSettings::default();
    settings
        .apply(SettingsPatch {
            universal: Some(UniversalPatch {
                esp: Some(UniversalEspPatch {
                    wallcheck: Some(true),
                    display_name: Some(true),
                    tracers: Some(true),
                    visible_color: Some("#202122".to_string()),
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
