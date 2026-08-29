use super::*;

impl BoundFeatureSettings {
    pub(crate) fn apply(&mut self, patch: BoundFeaturePatch) -> Result<(), String> {
        set(&mut self.enabled, patch.enabled);
        set(&mut self.keybind, patch.keybind);
        set(&mut self.mode, patch.mode);
        set(&mut self.notify, patch.notify);
        self.validate("feature keybind")
    }

    pub(crate) fn validate(&self, label: &str) -> Result<(), String> {
        validate_optional_key(&format!("{label} keybind"), self.keybind)
    }
}

pub(crate) fn apply_bound(
    target: &mut BoundFeatureSettings,
    patch: Option<BoundFeaturePatch>,
) -> Result<(), String> {
    if let Some(patch) = patch {
        let mut next = target.clone();
        next.apply(patch)?;
        *target = next;
    }
    Ok(())
}

pub(crate) fn validate_fastflag_values(
    disable_shadows_value: i32,
    low_quality_value: i32,
) -> Result<(), String> {
    if !(0..=21).contains(&disable_shadows_value) {
        return Err("disable shadows value must be between 0 and 21".to_string());
    }
    if !(0..=255).contains(&low_quality_value) {
        return Err("low quality value must be between 0 and 255".to_string());
    }
    Ok(())
}
