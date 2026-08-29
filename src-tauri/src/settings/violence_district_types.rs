use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictVisualSettings {
    pub full_bright: bool,
    pub no_fog: bool,
    pub no_blur: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictSettings {
    pub visuals: ViolenceDistrictVisualSettings,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictVisualPatch {
    pub full_bright: Option<bool>,
    pub no_fog: Option<bool>,
    pub no_blur: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictPatch {
    pub visuals: Option<ViolenceDistrictVisualPatch>,
}

impl ViolenceDistrictSettings {
    pub(crate) fn apply(&mut self, patch: ViolenceDistrictPatch) {
        let Some(visuals) = patch.visuals else {
            return;
        };
        set(&mut self.visuals.full_bright, visuals.full_bright);
        set(&mut self.visuals.no_fog, visuals.no_fog);
        set(&mut self.visuals.no_blur, visuals.no_blur);
    }
}
