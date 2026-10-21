#![allow(non_upper_case_globals)]

use super::*;

pub(super) const refresh_interval: Duration = Duration::from_secs(5);
pub(super) const flag_prefixes: [&str; 8] =
    ["DFString", "DFFlag", "DFInt", "DFLog", "FString", "FFlag", "FInt", "FLog"];

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FastFlagPreset {
    Custom,
    FpsBoost,
    GraySky,
    ForceRegion,
    LagBall,
    DisableShadows,
    HideGui,
    PingBoost,
    LowQuality,
    DisplayRobloxFps,
    FpsPingBoostStreamable,
}

#[derive(Clone, Copy)]
pub(super) struct PresetAsset {
    pub(super) preset: FastFlagPreset,
    pub(super) key: &'static str,
    pub(super) name: &'static str,
    pub(super) file: &'static str,
    pub(super) json: &'static str,
}

pub(super) const preset_assets: [PresetAsset; 10] = [
    PresetAsset {
        preset: FastFlagPreset::FpsBoost,
        key: "fps_boost",
        name: "FPS Boost",
        file: "634254000804198810917876.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/634254000804198810917876.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::GraySky,
        key: "gray_sky",
        name: "Gray Sky",
        file: "636719027936782966247187.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/636719027936782966247187.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::ForceRegion,
        key: "force_region",
        name: "Force Region",
        file: "678875633489948221172553.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/678875633489948221172553.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::LagBall,
        key: "lag_ball",
        name: "Lag Ball",
        file: "732429440023819447020646.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/732429440023819447020646.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::DisableShadows,
        key: "disable_shadows",
        name: "Disable Shadows",
        file: "563786467313602421288465.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/563786467313602421288465.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::HideGui,
        key: "hide_gui",
        name: "Hide GUI",
        file: "652318366011244913909529.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/652318366011244913909529.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::PingBoost,
        key: "ping_boost",
        name: "Ping Boost",
        file: "381162015910971298949184.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/381162015910971298949184.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::LowQuality,
        key: "low_quality",
        name: "Low Quality",
        file: "662370811378561686844123.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/662370811378561686844123.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::DisplayRobloxFps,
        key: "display_roblox_fps",
        name: "Display Roblox FPS",
        file: "465844584151582874002705.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/465844584151582874002705.json"
        )),
    },
    PresetAsset {
        preset: FastFlagPreset::FpsPingBoostStreamable,
        key: "fps_ping_boost_streamable",
        name: "FPS + Ping Boost Streamable",
        file: "996366255996290782240246.json",
        json: include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fastflags/996366255996290782240246.json"
        )),
    },
];
