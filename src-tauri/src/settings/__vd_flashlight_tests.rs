use super::*;

fn patch(settings: &mut AppSettings, value: serde_json::Value) -> Result<(), String> {
    settings.apply(serde_json::from_value(serde_json::json!({"violence_district": value})).unwrap())
}

#[test]
fn flashlight_save_defaults_are_inactive_and_round_trip() {
    let old: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
    assert!(!old.combat.flashlight_assist);
    assert_eq!(old.combat.flashlight_key, 0x02);

    let mut settings = AppSettings::default();
    patch(
        &mut settings,
        serde_json::json!({"combat": {"flashlight_assist": true, "flashlight_key": 70}}),
    )
    .unwrap();
    let restored: AppSettings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert!(restored.violence_district.combat.flashlight_assist);
    assert_eq!(restored.violence_district.combat.flashlight_key, 70);
    restored.validate_for_persistence().unwrap();
}

#[test]
fn flashlight_save_switches_atomically_with_camera_and_silent_aim() {
    let mut settings = AppSettings::default();
    patch(
        &mut settings,
        serde_json::json!({"aim": {"mode": "assist"}}),
    )
    .unwrap();
    patch(
        &mut settings,
        serde_json::json!({"combat": {"flashlight_assist": true}}),
    )
    .unwrap();
    assert_eq!(
        settings.violence_district.aim.mode,
        ViolenceDistrictAimMode::Off
    );
    assert!(!settings.violence_district.silent_aim.binding.enabled);

    patch(
        &mut settings,
        serde_json::json!({"silent_aim": {"binding": {"enabled": true}}}),
    )
    .unwrap();
    assert!(!settings.violence_district.combat.flashlight_assist);
    patch(
        &mut settings,
        serde_json::json!({"combat": {"flashlight_assist": true}}),
    )
    .unwrap();
    patch(
        &mut settings,
        serde_json::json!({"aim": {"mode": "aimbot"}}),
    )
    .unwrap();
    assert!(!settings.violence_district.combat.flashlight_assist);
}

#[test]
fn flashlight_save_rejects_ambiguous_or_invalid_settings_without_partial_changes() {
    let mut settings = AppSettings::default();
    let before = serde_json::to_value(&settings).unwrap();
    assert!(
        patch(
            &mut settings,
            serde_json::json!({
                "aim": {"mode": "assist"},
                "combat": {"flashlight_assist": true}
            }),
        )
        .is_err()
    );
    assert_eq!(serde_json::to_value(&settings).unwrap(), before);
    assert!(
        patch(
            &mut settings,
            serde_json::json!({"combat": {"flashlight_key": 0}}),
        )
        .is_err()
    );
    assert_eq!(serde_json::to_value(&settings).unwrap(), before);

    settings.violence_district.combat.flashlight_assist = true;
    settings.violence_district.aim.mode = ViolenceDistrictAimMode::Assist;
    assert!(settings.validate_for_persistence().is_err());
}
