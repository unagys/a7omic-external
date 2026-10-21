use super::*;

#[test]
fn no_profile_previews_universal_settings() {

    let mut settings = AppSettings::default();
    settings.universal.fastflags.gray_sky = true;
    let first = effective_settings(&settings, None).unwrap();
    let second = effective_settings(&settings, None).unwrap();
    assert_eq!(first, second);
    assert!(first.gray_sky);
    assert_eq!(
        fastflags::configured_values(&first),
        fastflags::configured_values(&second)
    );

}

#[test]
fn selected_profile_keeps_its_preset_settings() {

    let mut settings = AppSettings::default();
    settings.fastflags.fps_boost = true;
    settings.universal.fastflags.gray_sky = true;
    let bladeball = effective_settings(&settings, Some(GameProfile::BladeBall)).unwrap();
    assert!(bladeball.fps_boost);
    assert!(!bladeball.gray_sky);

}
