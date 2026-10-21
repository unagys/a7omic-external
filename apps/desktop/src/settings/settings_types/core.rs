use super::*;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeatureMode {
    Hold,
    Toggle,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BoundFeatureSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
}

impl Default for BoundFeatureSettings {
    fn default() -> Self {

        Self {
            enabled: false,
            keybind: 0,
            mode: FeatureMode::Toggle,
            notify: false,
        }

    }
}
