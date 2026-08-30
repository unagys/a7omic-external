#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ViolenceDistrictVisualSettings {
    pub full_bright: bool,
    pub no_fog: bool,
    pub no_blur: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ViolenceDistrictVisualOverrides {
    pub brightness: Option<f32>,
    pub ambient: Option<[f32; 3]>,
    pub outdoor_ambient: Option<[f32; 3]>,
    pub global_shadows: Option<u8>,
    pub exposure: Option<f32>,
    pub fog_start: Option<f32>,
    pub fog_end: Option<f32>,
    pub atmosphere_density: Option<f32>,
    pub disable_blur: bool,
    pub disable_depth_of_field: bool,
}

pub(crate) fn settings_from_app(
    settings: &crate::settings::AppSettings,
) -> ViolenceDistrictVisualSettings {
    let visuals = &settings.violence_district.visuals;
    ViolenceDistrictVisualSettings {
        full_bright: visuals.full_bright,
        no_fog: visuals.no_fog,
        no_blur: visuals.no_blur,
    }
}

pub(crate) fn visual_overrides(
    settings: ViolenceDistrictVisualSettings,
) -> ViolenceDistrictVisualOverrides {
    ViolenceDistrictVisualOverrides {
        brightness: settings.full_bright.then_some(3.0),
        ambient: settings.full_bright.then_some([1.0, 1.0, 1.0]),
        outdoor_ambient: settings.full_bright.then_some([1.0, 1.0, 1.0]),
        global_shadows: settings.full_bright.then_some(0),
        exposure: settings.full_bright.then_some(0.0),
        fog_start: settings.no_fog.then_some(0.0),
        fog_end: settings.no_fog.then_some(100_000.0),
        atmosphere_density: settings.no_fog.then_some(0.0),
        disable_blur: settings.no_blur,
        disable_depth_of_field: settings.no_blur,
    }
}

#[cfg(test)]
mod tests {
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
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            full_bright: true,
            ..Default::default()
        });

        assert_eq!(overrides.brightness, Some(3.0));
        assert_eq!(overrides.ambient, Some([1.0, 1.0, 1.0]));
        assert_eq!(overrides.outdoor_ambient, Some([1.0, 1.0, 1.0]));
        assert_eq!(overrides.global_shadows, Some(0));
        assert_eq!(overrides.exposure, Some(0.0));
    }

    #[test]
    fn no_fog_covers_legacy_fog_and_atmosphere() {
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            no_fog: true,
            ..Default::default()
        });

        assert_eq!(overrides.fog_start, Some(0.0));
        assert_eq!(overrides.fog_end, Some(100_000.0));
        assert_eq!(overrides.atmosphere_density, Some(0.0));
    }

    #[test]
    fn no_blur_disables_blur_and_depth_of_field() {
        let overrides = visual_overrides(ViolenceDistrictVisualSettings {
            no_blur: true,
            ..Default::default()
        });

        assert!(overrides.disable_blur);
        assert!(overrides.disable_depth_of_field);
    }
}
