use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictInputMode {
    #[default]
    Prompt,
    Press,
    Hold,
    Timed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictBinding {
    pub key: u16,
    pub mode: ViolenceDistrictInputMode,
    pub hold_ms: u16,
}

impl Default for ViolenceDistrictBinding {
    fn default() -> Self {

        Self {
            key: 0,
            mode: ViolenceDistrictInputMode::Prompt,
            hold_ms: 500,
        }

    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictBindings {
    pub repair: ViolenceDistrictBinding,
    pub heal: ViolenceDistrictBinding,
    pub self_heal: ViolenceDistrictBinding,
    pub rescue: ViolenceDistrictBinding,
    pub self_rescue: ViolenceDistrictBinding,
    pub pallet: ViolenceDistrictBinding,
    pub vault: ViolenceDistrictBinding,
    pub gate: ViolenceDistrictBinding,
    pub carry: ViolenceDistrictBinding,
    pub hook: ViolenceDistrictBinding,
    pub kick: ViolenceDistrictBinding,
    pub break_pallet: ViolenceDistrictBinding,
    pub wiggle: ViolenceDistrictBinding,
    pub lunge: ViolenceDistrictBinding,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictBindingPatch {
    pub key: Option<u16>,
    pub mode: Option<ViolenceDistrictInputMode>,
    pub hold_ms: Option<u16>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictBindingsPatch {
    pub repair: Option<ViolenceDistrictBindingPatch>,
    pub heal: Option<ViolenceDistrictBindingPatch>,
    pub self_heal: Option<ViolenceDistrictBindingPatch>,
    pub rescue: Option<ViolenceDistrictBindingPatch>,
    pub self_rescue: Option<ViolenceDistrictBindingPatch>,
    pub pallet: Option<ViolenceDistrictBindingPatch>,
    pub vault: Option<ViolenceDistrictBindingPatch>,
    pub gate: Option<ViolenceDistrictBindingPatch>,
    pub carry: Option<ViolenceDistrictBindingPatch>,
    pub hook: Option<ViolenceDistrictBindingPatch>,
    pub kick: Option<ViolenceDistrictBindingPatch>,
    pub break_pallet: Option<ViolenceDistrictBindingPatch>,
    pub wiggle: Option<ViolenceDistrictBindingPatch>,
    pub lunge: Option<ViolenceDistrictBindingPatch>,
}

impl ViolenceDistrictBinding {
    fn apply(&mut self, patch: Option<ViolenceDistrictBindingPatch>) -> Result<(), String> {

        let Some(patch) = patch else { return Ok(()) };
        set(&mut self.key, patch.key);
        set(&mut self.mode, patch.mode);
        set(&mut self.hold_ms, patch.hold_ms);
        if self.key != 0 {
            validate_key("Violence District action key", self.key)?;
        }
        if !(15..=10_000).contains(&self.hold_ms) {
            return Err("Violence District action hold must be between 15 and 10000 ms".into());
        }
        Ok(())

    }
}

impl ViolenceDistrictBindings {
    pub(crate) fn apply(&mut self, patch: ViolenceDistrictBindingsPatch) -> Result<(), String> {

        let mut next = *self;
        next.repair.apply(patch.repair)?;
        next.heal.apply(patch.heal)?;
        next.self_heal.apply(patch.self_heal)?;
        next.rescue.apply(patch.rescue)?;
        next.self_rescue.apply(patch.self_rescue)?;
        next.pallet.apply(patch.pallet)?;
        next.vault.apply(patch.vault)?;
        next.gate.apply(patch.gate)?;
        next.carry.apply(patch.carry)?;
        next.hook.apply(patch.hook)?;
        next.kick.apply(patch.kick)?;
        next.break_pallet.apply(patch.break_pallet)?;
        next.wiggle.apply(patch.wiggle)?;
        next.lunge.apply(patch.lunge)?;
        *self = next;
        Ok(())

    }
}
