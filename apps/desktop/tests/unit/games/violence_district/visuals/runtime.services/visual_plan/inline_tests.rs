use super::*;

#[test]
fn app_settings_feed_each_visual_toggle_independently() {

    let mut settings = crate::settings::AppSettings::default();
    settings.violence_district.visuals.full_bright = true;
    settings.violence_district.visuals.no_blur = true;

    assert_eq!(
        settings_from_app(&settings),
        ViolenceDistrictVisualSettings {
            full_bright: true,
            no_fog: false,
            no_blur: true,
        }
    );

}

#[test]
fn disabled_visuals_request_no_mutations() {

    assert_eq!(
        visual_overrides(ViolenceDistrictVisualSettings::default()),
        ViolenceDistrictVisualOverrides::default()
    );

}

#[test]
fn full_bright_has_a_complete_lighting_contract() {

    let overrides = visual_overrides(ViolenceDistrictVisualSettings { full_bright: true, ..Default::default() });

    assert_eq!(overrides.brightness, Some(3.0));
    assert_eq!(overrides.ambient, Some([1.0, 1.0, 1.0]));
    assert_eq!(overrides.outdoor_ambient, Some([1.0, 1.0, 1.0]));
    assert_eq!(overrides.global_shadows, Some(0));
    assert_eq!(overrides.exposure, Some(0.0));
    assert!(overrides.disable_color_correction);

}

#[test]
fn no_fog_covers_legacy_fog_and_atmosphere() {

    let overrides = visual_overrides(ViolenceDistrictVisualSettings { no_fog: true, ..Default::default() });

    assert_eq!(overrides.fog_start, Some(0.0));
    assert_eq!(overrides.fog_end, Some(100_000.0));
    assert_eq!(overrides.atmosphere_density, Some(0.0));

}

#[test]
fn no_blur_disables_blur_and_depth_of_field() {

    let overrides = visual_overrides(ViolenceDistrictVisualSettings { no_blur: true, ..Default::default() });

    assert!(overrides.disable_blur);
    assert!(overrides.disable_depth_of_field);
    assert!(!overrides.disable_color_correction);

}
