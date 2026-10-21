use super::PropertySpec;

pub(super) fn add(class_name: &str, specs: &mut Vec<PropertySpec>) {

    match class_name {

        "Sky" => specs.extend([
            property!("Skybox", "SkyboxBk", "Sky", "SkyboxBk", Direct, String),
            property!("Skybox", "SkyboxDn", "Sky", "SkyboxDn", Direct, String),
            property!("Skybox", "SkyboxFt", "Sky", "SkyboxFt", Direct, String),
            property!("Skybox", "SkyboxLf", "Sky", "SkyboxLf", Direct, String),
            property!("Skybox", "SkyboxRt", "Sky", "SkyboxRt", Direct, String),
            property!("Skybox", "SkyboxUp", "Sky", "SkyboxUp", Direct, String),

            property!(
                "Celestial",
                "SunAngularSize",
                "Sky",
                "SunAngularSize",
                Direct,
                F32
            ),
            property!(
                "Celestial",
                "MoonAngularSize",
                "Sky",
                "MoonAngularSize",
                Direct,
                F32
            ),
            property!(
                "Celestial",
                "SunTextureId",
                "Sky",
                "SunTextureId",
                Direct,
                String
            ),
            property!(
                "Celestial",
                "MoonTextureId",
                "Sky",
                "MoonTextureId",
                Direct,
                String
            ),
            property!(
                "Skybox",
                "SkyboxOrientation",
                "Sky",
                "SkyboxOrientation",
                Direct,
                Vec3
            ),
            property!("Celestial", "StarCount", "Sky", "StarCount", Direct, I32),
        ]),
        "Atmosphere" => specs.extend([
            property!(
                "Atmosphere",
                "Density",
                "Atmosphere",
                "Density",
                Direct,
                F32
            ),
            property!("Atmosphere", "Offset", "Atmosphere", "Offset", Direct, F32),
            property!("Atmosphere", "Color", "Atmosphere", "Color", Direct, Color3),
            property!("Atmosphere", "Decay", "Atmosphere", "Decay", Direct, Color3),
            property!("Atmosphere", "Glare", "Atmosphere", "Glare", Direct, F32),
            property!("Atmosphere", "Haze", "Atmosphere", "Haze", Direct, F32),
        ]),
        "BloomEffect" => specs.extend([
            property!("Effect", "Enabled", "BloomEffect", "Enabled", Direct, Bool),
            property!(
                "Effect",
                "Intensity",
                "BloomEffect",
                "Intensity",
                Direct,
                F32
            ),
            property!("Effect", "Size", "BloomEffect", "Size", Direct, F32),
            property!(
                "Effect",
                "Threshold",
                "BloomEffect",
                "Threshold",
                Direct,
                F32
            ),
        ]),
        "DepthOfFieldEffect" => specs.extend([
            property!(
                "Effect",
                "Enabled",
                "DepthOfFieldEffect",
                "Enabled",
                Direct,
                Bool
            ),
            property!(
                "Effect",
                "FocusDistance",
                "DepthOfFieldEffect",
                "FocusDistance",
                Direct,
                F32
            ),
            property!(
                "Effect",
                "FarIntensity",
                "DepthOfFieldEffect",
                "FarIntensity",
                Direct,
                F32
            ),
            property!(
                "Effect",
                "NearIntensity",
                "DepthOfFieldEffect",
                "NearIntensity",
                Direct,
                F32
            ),
            property!(
                "Effect",
                "InFocusRadius",
                "DepthOfFieldEffect",
                "InFocusRadius",
                Direct,
                F32
            ),
        ]),
        "SunRaysEffect" => specs.extend([
            property!(
                "Effect",
                "Enabled",
                "SunRaysEffect",
                "Enabled",
                Direct,
                Bool
            ),
            property!(
                "Effect",
                "Intensity",
                "SunRaysEffect",
                "Intensity",
                Direct,
                F32
            ),
            property!("Effect", "Spread", "SunRaysEffect", "Spread", Direct, F32),
        ]),
        "ColorCorrectionEffect" => specs.extend([
            property!(
                "Effect",
                "Enabled",
                "ColorCorrectionEffect",
                "Enabled",
                Direct,
                Bool
            ),
            property!(
                "Effect",
                "Brightness",
                "ColorCorrectionEffect",
                "Brightness",
                Direct,
                F32
            ),
            property!(
                "Effect",
                "Contrast",
                "ColorCorrectionEffect",
                "Contrast",
                Direct,
                F32
            ),
            property!(
                "Effect",
                "TintColor",
                "ColorCorrectionEffect",
                "TintColor",
                Direct,
                Color3
            ),
        ]),
        "ColorGradingEffect" => specs.extend([
            property!(
                "Effect",
                "Enabled",
                "ColorGradingEffect",
                "Enabled",
                Direct,
                Bool
            ),
            property!(
                "Effect",
                "TonemapperPreset",
                "ColorGradingEffect",
                "TonemapperPreset",
                Direct,
                I32
            ),
        ]),
        "BlurEffect" => specs.extend([
            property!("Effect", "Enabled", "BlurEffect", "Enabled", Direct, Bool),
            property!("Effect", "Size", "BlurEffect", "Size", Direct, F32),
        ]),
        _ => {}

    }

}
