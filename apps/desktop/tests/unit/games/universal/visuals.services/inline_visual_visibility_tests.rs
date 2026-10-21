use super::*;

#[test]
fn active_esp_samples_visibility_for_visible_and_hidden_colors() {

    let mut settings = UniversalSettings::default();

    assert!(!visual_visibility_required(
        &settings,
        UniversalActivity::default()
    ));
    settings.esp.enabled = true;
    settings.esp.wallcheck = false;
    assert!(visual_visibility_required(
        &settings,
        UniversalActivity::default()
    ));

}
