use super::*;

#[test]
fn applies_persisted_panic_key_settings() {

    let mut settings = AppSettings::default();

    settings
        .apply(SettingsPatch {
            application: Some(ApplicationPatch {
                preferences: Some(PreferencesPatch {
                    keybinds: Some(KeybindsPatch {
                        panic_key_enabled: Some(true),
                        panic_keybind: Some(0x77),
                        panic_key_notify: Some(false),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    assert!(settings.application.preferences.keybinds.panic_key_enabled);
    assert_eq!(
        settings.application.preferences.keybinds.panic_keybind,
        0x77
    );
    assert!(!settings.application.preferences.keybinds.panic_key_notify);

}

#[test]
fn rejects_duplicate_panic_key_without_mutating_settings() {

    let mut settings = AppSettings::default();
    let before = settings.clone();
    let toggle_home = settings.application.preferences.keybinds.toggle_home;

    assert!(
        settings
            .apply(SettingsPatch {
                application: Some(ApplicationPatch {
                    preferences: Some(PreferencesPatch {
                        keybinds: Some(KeybindsPatch {
                            panic_keybind: Some(toggle_home),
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
    assert_eq!(settings, before);

}
