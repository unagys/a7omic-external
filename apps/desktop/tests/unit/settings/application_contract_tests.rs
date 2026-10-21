use super::*;
use serde_json::json;

#[test]
fn native_interface_and_panic_fields_survive_patch_and_roundtrip() {

    let mut settings = ApplicationSettings::default();
    let patch: ApplicationPatch = serde_json::from_value(json!({
        "preferences": {
            "interface": { "theme": "light", "menu_opacity": 65, "always_on_top": false },
            "keybinds": { "panic_key_enabled": true, "panic_keybind": 122, "panic_key_notify": false }
        }
    }))
    .unwrap();

    settings.apply(patch).unwrap();
    let saved = serde_json::to_string(&settings).unwrap();
    let restored: ApplicationSettings = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored.preferences.interface.theme, "light");
    assert_eq!(restored.preferences.interface.menu_opacity, 65);
    assert!(!restored.preferences.interface.always_on_top);
    assert_eq!(restored.preferences.keybinds.panic_keybind, 122);
    assert!(!restored.preferences.keybinds.panic_key_notify);

}

#[test]
fn native_interface_rejects_out_of_range_and_unknown_theme() {

    for value in [
        json!({ "theme": "auto" }),
        json!({ "menu_opacity": 34 }),
        json!({ "menu_opacity": 101 }),
    ] {

        let mut settings = ApplicationSettings::default();
        let patch: ApplicationPatch = serde_json::from_value(json!({
            "preferences": { "interface": value }
        }))
        .unwrap();
        assert!(settings.apply(patch).is_err());

    }

}

#[test]
fn panic_key_cannot_conflict_with_the_menu_key() {

    let mut settings = ApplicationSettings::default();
    let patch: ApplicationPatch = serde_json::from_value(json!({
        "preferences": { "keybinds": { "panic_keybind": 45 } }
    }))
    .unwrap();

    assert!(settings.apply(patch).is_err());
    assert_eq!(settings.preferences.keybinds.panic_keybind, 123);

}

#[test]
fn missing_native_fields_keep_backward_compatible_defaults() {

    let settings: ApplicationSettings = serde_json::from_value(json!({
        "preferences": { "interface": { "scale": 1.25 }, "keybinds": { "menu_keybind": 46 } }
    }))
    .unwrap();

    assert_eq!(settings.preferences.interface.theme, "dark");
    assert_eq!(settings.preferences.interface.menu_opacity, 100);
    assert!(settings.preferences.interface.always_on_top);
    assert!(settings.preferences.keybinds.panic_key_enabled);
    assert_eq!(settings.preferences.keybinds.panic_keybind, 123);

}
