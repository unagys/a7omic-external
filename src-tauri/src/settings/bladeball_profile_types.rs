use serde::{Deserialize, Serialize};

use super::bladeball_types::BladeBallParryType;
use super::shared_apply::apply_bound;
use super::validate::{set, set_color, validate_float};
use super::{BoundFeaturePatch, BoundFeatureSettings, FeatureMode};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallManualSpamSettings {
    pub binding: BoundFeatureSettings,
    pub parry_type: BladeBallParryType,
    pub target_cps: f32,
}

impl BladeBallManualSpamSettings {
    pub(super) fn apply(&mut self, patch: BladeBallManualSpamPatch) -> Result<(), String> {
        apply_bound(&mut self.binding, patch.binding)?;
        set(&mut self.parry_type, patch.parry_type);
        set(&mut self.target_cps, patch.target_cps);
        self.binding.validate("Blade Ball Manual Spam")?;
        validate_float(
            "Blade Ball Manual Spam target CPS",
            self.target_cps,
            20.0,
            1_000.0,
        )
    }
}

impl Default for BladeBallManualSpamSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            parry_type: BladeBallParryType::Keyboard,
            target_cps: 150.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallManualSpamPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub parry_type: Option<BladeBallParryType>,
    pub target_cps: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallBallStatSettings {
    pub enabled: bool,
    pub color: String,
}

impl BladeBallBallStatSettings {
    fn with_color(color: &str) -> Self {
        Self {
            enabled: false,
            color: color.to_string(),
        }
    }

    fn apply(&mut self, patch: BladeBallBallStatPatch) -> Result<(), String> {
        set(&mut self.enabled, patch.enabled);
        set_color(&mut self.color, patch.color)
    }
}

impl Default for BladeBallBallStatSettings {
    fn default() -> Self {
        Self::with_color("#FFFFFF")
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallBallStatsSettings {
    pub targeting: BladeBallBallStatSettings,
    pub speed: BladeBallBallStatSettings,
    pub peak_speed: BladeBallBallStatSettings,
    pub distance: BladeBallBallStatSettings,
    pub dot: BladeBallBallStatSettings,
    pub curve_check: BladeBallBallStatSettings,
}

impl BladeBallBallStatsSettings {
    pub(crate) fn any_enabled(&self) -> bool {
        self.targeting.enabled
            || self.speed.enabled
            || self.peak_speed.enabled
            || self.distance.enabled
            || self.dot.enabled
            || self.curve_check.enabled
    }

    pub(super) fn apply(&mut self, patch: BladeBallBallStatsPatch) -> Result<(), String> {
        apply_stat(&mut self.targeting, patch.targeting)?;
        apply_stat(&mut self.speed, patch.speed)?;
        apply_stat(&mut self.peak_speed, patch.peak_speed)?;
        apply_stat(&mut self.distance, patch.distance)?;
        apply_stat(&mut self.dot, patch.dot)?;
        apply_stat(&mut self.curve_check, patch.curve_check)
    }
}

impl Default for BladeBallBallStatsSettings {
    fn default() -> Self {
        Self {
            targeting: BladeBallBallStatSettings::with_color("#FFFFFF"),
            speed: BladeBallBallStatSettings::with_color("#FFFFFF"),
            peak_speed: BladeBallBallStatSettings::with_color("#00FFFF"),
            distance: BladeBallBallStatSettings::with_color("#FFFFFF"),
            dot: BladeBallBallStatSettings::with_color("#FFFFFF"),
            curve_check: BladeBallBallStatSettings::with_color("#FFFFFF"),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallBallStatPatch {
    pub enabled: Option<bool>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallBallStatsPatch {
    pub targeting: Option<BladeBallBallStatPatch>,
    pub speed: Option<BladeBallBallStatPatch>,
    pub peak_speed: Option<BladeBallBallStatPatch>,
    pub distance: Option<BladeBallBallStatPatch>,
    pub dot: Option<BladeBallBallStatPatch>,
    pub curve_check: Option<BladeBallBallStatPatch>,
}

fn apply_stat(
    settings: &mut BladeBallBallStatSettings,
    patch: Option<BladeBallBallStatPatch>,
) -> Result<(), String> {
    if let Some(patch) = patch {
        settings.apply(patch)?;
    }
    Ok(())
}
