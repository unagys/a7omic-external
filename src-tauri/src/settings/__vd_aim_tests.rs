use super::*;

fn patch(settings: &mut AppSettings, value: serde_json::Value) -> Result<(), String> {
    settings.apply(serde_json::from_value(serde_json::json!({"violence_district": value})).unwrap())
}

#[test]
fn vd_aim_defaults_are_inactive_and_settings_round_trip() {
    let old: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(old.aim.mode, ViolenceDistrictAimMode::Off);
    assert_eq!(old.aim.style, ViolenceDistrictAimStyle::Legit);
    assert_eq!(old.aim.activation, ViolenceDistrictAimActivation::WeaponAim);
    assert_eq!(old.aim.keybind, 0);
    assert!(!old.aim.show_prediction);
    let mut settings = AppSettings::default();
    patch(&mut settings, serde_json::json!({"aim": {
        "mode": "assist", "style": "blatant", "activation": "weapon_aim_keybind", "keybind": 18, "show_prediction": true
    }})).unwrap();
    let restored: AppSettings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert_eq!(
        restored.violence_district.aim,
        settings.violence_district.aim
    );
    restored.validate_for_persistence().unwrap();
}

#[test]
fn vd_aim_and_silent_switch_atomically_without_touching_prediction() {
    let mut settings = AppSettings::default();
    patch(&mut settings, serde_json::json!({"silent_aim": {"binding": {"enabled": true}}, "aim": {"show_prediction": true}})).unwrap();
    for mode in ["assist", "aimbot"] {
        patch(&mut settings, serde_json::json!({"aim": {"mode": mode}})).unwrap();
        assert!(!settings.violence_district.silent_aim.binding.enabled);
        assert_ne!(
            settings.violence_district.aim.mode,
            ViolenceDistrictAimMode::Off
        );
        patch(
            &mut settings,
            serde_json::json!({"silent_aim": {"binding": {"enabled": true}}}),
        )
        .unwrap();
        assert!(settings.violence_district.silent_aim.binding.enabled);
        assert_eq!(
            settings.violence_district.aim.mode,
            ViolenceDistrictAimMode::Off
        );
        assert!(settings.violence_district.aim.show_prediction);
    }
}

#[test]
fn vd_aim_rejects_conflicting_or_invalid_patches_without_partial_changes() {
    let mut settings = AppSettings::default();
    let before = serde_json::to_value(&settings).unwrap();
    assert!(patch(&mut settings, serde_json::json!({"aim": {"mode": "aimbot"}, "silent_aim": {"binding": {"enabled": true}}})).is_err());
    assert_eq!(serde_json::to_value(&settings).unwrap(), before);
    assert!(
        patch(
            &mut settings,
            serde_json::json!({"aim": {"mode": "assist", "keybind": 255}})
        )
        .is_err()
    );
    assert_eq!(serde_json::to_value(&settings).unwrap(), before);
    settings.violence_district.aim.mode = ViolenceDistrictAimMode::Assist;
    settings.violence_district.silent_aim.binding.enabled = true;
    assert!(settings.validate_for_persistence().is_err());
}
