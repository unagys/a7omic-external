use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallEspSettings {
    pub enabled: bool,
    pub ability_esp: bool,
    pub ability_esp_color: String,
}

impl Default for BladeBallEspSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            ability_esp: false,
            ability_esp_color: "#FFFFFF".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallSettings {
    pub esp: BladeBallEspSettings,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallEspPatch {
    pub enabled: Option<bool>,
    pub ability_esp: Option<bool>,
    pub ability_esp_color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallPatch {
    pub esp: Option<BladeBallEspPatch>,
}

impl BladeBallSettings {
    pub(crate) fn apply(&mut self, patch: BladeBallPatch) -> Result<(), String> {
        let Some(patch) = patch.esp else {
            return Ok(());
        };
        let mut next = self.clone();
        set(&mut next.esp.enabled, patch.enabled);
        set(&mut next.esp.ability_esp, patch.ability_esp);
        set_color(&mut next.esp.ability_esp_color, patch.ability_esp_color)?;
        *self = next;
        Ok(())
    }
}
