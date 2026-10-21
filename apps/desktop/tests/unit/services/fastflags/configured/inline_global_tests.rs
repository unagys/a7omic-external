use super::*;

#[test]
fn merge_keeps_profile_presets_and_global_custom_wins() {

    let mut profile = FastFlagSettings {
        fps_boost: true,
        disable_shadows: true,
        disable_shadows_value: 7,
        ..Default::default()
    };
    profile.custom_values.insert("FFlagExample".to_string(), Value::Bool(false));
    let mut global = UniversalFastFlagSettings::default();
    global.fps_boost = false;
    global.disable_shadows_value = 1;
    global.custom_values.insert("FFlagExample".to_string(), Value::Bool(true));

    let merged = merge_global(profile, &global);
    assert!(merged.fps_boost);
    assert!(merged.disable_shadows);
    assert_eq!(merged.disable_shadows_value, 7);
    assert_eq!(merged.custom_values["FFlagExample"], Value::Bool(true));
    assert_eq!(
        configured_values(&merged).unwrap()["FFlagExample"],
        Value::Bool(true)
    );

}

#[test]
fn global_exclusions_mask_presets_and_custom_values() {

    let mut profile = FastFlagSettings { fps_boost: true, ..Default::default() };
    profile.custom_values.insert("FFlagProfileOnly".to_string(), Value::Bool(true));
    profile.excluded_flags.push("FFlagProfileOnly".to_string());
    let mut global = UniversalFastFlagSettings::default();
    global.custom_values.insert("FFlagGlobalOnly".to_string(), Value::Bool(true));
    global.excluded_flags.push("FFlagGlobalOnly".to_string());
    global.excluded_flags.push("FFlagProfileOnly".to_string());
    global.excluded_flags.push("FFlagDebugGraphicsPreferD3D11".to_string());

    let merged = merge_global(profile, &global);
    assert_eq!(merged.excluded_flags.len(), 3);
    assert!(merged.fps_boost);
    let values = configured_values(&merged).unwrap();
    assert!(!values.contains_key("FFlagProfileOnly"));
    assert!(!values.contains_key("FFlagGlobalOnly"));
    assert!(!values.contains_key("FFlagDebugGraphicsPreferD3D11"));

}
