use super::*;

#[path = "__bladeball_apply.rs"]
mod __bladeball_apply;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BladeBallParryType {
    #[default]
    Keyboard,
    Mouse,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BladeBallAutoCurveMode {
    #[default]
    Backwards,
    Randomized,
    Accelerated,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BladeBallAntiPhantomProtection {
    #[default]
    Teleport,
    UseAbility,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallAntiPhantomSettings {
    pub binding: BoundFeatureSettings,
    pub protection_type: BladeBallAntiPhantomProtection,
}

impl Default for BladeBallAntiPhantomSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            protection_type: BladeBallAntiPhantomProtection::Teleport,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallAutoCurveSettings {
    pub binding: BoundFeatureSettings,
    pub mode: BladeBallAutoCurveMode,
    pub customize_angle: bool,
    pub backwards_y: f32,
    pub accelerated_y: f32,
    pub camera_sensitivity: f32,
}

impl Default for BladeBallAutoCurveSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            mode: BladeBallAutoCurveMode::Backwards,
            customize_angle: false,
            backwards_y: 350.0,
            accelerated_y: 450.0,
            camera_sensitivity: 0.2,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallAutoParrySettings {
    pub aerodynamic_slash_detection: bool,
    pub anti_phantom: BladeBallAntiPhantomSettings,
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub parry_type: BladeBallParryType,
    pub parry_key: u16,
    pub curve_multiplier: f32,
    pub dot_protection: bool,
    pub stationary_ball_protection: bool,
    pub singularity_check: BoundFeatureSettings,
    pub cooldown_protection: BoundFeatureSettings,
    pub randomized_curve_multiplier: BoundFeatureSettings,
    pub min_curve_multiplier: f32,
    pub max_curve_multiplier: f32,
    pub auto_curve: BladeBallAutoCurveSettings,
}

impl Default for BladeBallAutoParrySettings {
    fn default() -> Self {
        Self {
            aerodynamic_slash_detection: true,
            anti_phantom: BladeBallAntiPhantomSettings::default(),
            enabled: false,
            keybind: 0,
            mode: FeatureMode::Hold,
            notify: false,
            parry_type: BladeBallParryType::Keyboard,
            parry_key: 0x46,
            curve_multiplier: 1.0,
            dot_protection: false,
            stationary_ball_protection: false,
            singularity_check: BoundFeatureSettings {
                enabled: true,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            cooldown_protection: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            randomized_curve_multiplier: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            min_curve_multiplier: 0.65,
            max_curve_multiplier: 1.0,
            auto_curve: BladeBallAutoCurveSettings::default(),
        }
    }
}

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

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallSettings {
    pub auto_parry: BladeBallAutoParrySettings,
    pub auto_spam: BladeBallAutoSpamSettings,
    pub manual_spam: BladeBallManualSpamSettings,
    pub triggerbot: BladeBallTriggerSettings,
    pub ability_triggerbot: BladeBallTriggerSettings,
    pub trigger_singularity_check: bool,
    pub ball_stats: BladeBallBallStatsSettings,
    pub esp: BladeBallEspSettings,
}

impl Default for BladeBallSettings {
    fn default() -> Self {
        Self {
            auto_parry: BladeBallAutoParrySettings::default(),
            auto_spam: BladeBallAutoSpamSettings::default(),
            manual_spam: BladeBallManualSpamSettings::default(),
            triggerbot: BladeBallTriggerSettings::default(),
            ability_triggerbot: BladeBallTriggerSettings::default(),
            trigger_singularity_check: true,
            ball_stats: BladeBallBallStatsSettings::default(),
            esp: BladeBallEspSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BladeBallAutoParryPatch {
    pub aerodynamic_slash_detection: Option<bool>,
    pub anti_phantom: Option<BladeBallAntiPhantomPatch>,
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    pub parry_type: Option<BladeBallParryType>,
    pub parry_key: Option<u16>,
    pub curve_multiplier: Option<f32>,
    pub dot_protection: Option<bool>,
    pub stationary_ball_protection: Option<bool>,
    pub singularity_check: Option<BoundFeaturePatch>,
    pub cooldown_protection: Option<BoundFeaturePatch>,
    pub randomized_curve_multiplier: Option<BoundFeaturePatch>,
    pub min_curve_multiplier: Option<f32>,
    pub max_curve_multiplier: Option<f32>,
    pub auto_curve: Option<BladeBallAutoCurvePatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallAntiPhantomPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub protection_type: Option<BladeBallAntiPhantomProtection>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallAutoCurvePatch {
    pub binding: Option<BoundFeaturePatch>,
    pub mode: Option<BladeBallAutoCurveMode>,
    pub customize_angle: Option<bool>,
    pub backwards_y: Option<f32>,
    pub accelerated_y: Option<f32>,
    pub camera_sensitivity: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallEspPatch {
    pub enabled: Option<bool>,
    pub ability_esp: Option<bool>,
    pub ability_esp_color: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BladeBallPatch {
    pub auto_parry: Option<BladeBallAutoParryPatch>,
    pub auto_spam: Option<BladeBallAutoSpamPatch>,
    pub manual_spam: Option<BladeBallManualSpamPatch>,
    pub triggerbot: Option<BladeBallTriggerPatch>,
    pub ability_triggerbot: Option<BladeBallTriggerPatch>,
    pub trigger_singularity_check: Option<bool>,
    pub ball_stats: Option<BladeBallBallStatsPatch>,
    pub esp: Option<BladeBallEspPatch>,
}

impl BladeBallAutoParrySettings {
    fn apply(&mut self, patch: BladeBallAutoParryPatch) -> Result<(), String> {
        set(
            &mut self.aerodynamic_slash_detection,
            patch.aerodynamic_slash_detection,
        );
        if let Some(patch) = patch.anti_phantom {
            apply_bound(&mut self.anti_phantom.binding, patch.binding)?;
            set(
                &mut self.anti_phantom.protection_type,
                patch.protection_type,
            );
        }
        set(&mut self.enabled, patch.enabled);
        set(&mut self.keybind, patch.keybind);
        set(&mut self.mode, patch.mode);
        set(&mut self.notify, patch.notify);
        set(&mut self.parry_type, patch.parry_type);
        set(&mut self.parry_key, patch.parry_key);
        set(&mut self.curve_multiplier, patch.curve_multiplier);
        set(&mut self.dot_protection, patch.dot_protection);
        set(
            &mut self.stationary_ball_protection,
            patch.stationary_ball_protection,
        );
        apply_bound(&mut self.singularity_check, patch.singularity_check)?;
        apply_bound(&mut self.cooldown_protection, patch.cooldown_protection)?;
        apply_bound(
            &mut self.randomized_curve_multiplier,
            patch.randomized_curve_multiplier,
        )?;
        set(&mut self.min_curve_multiplier, patch.min_curve_multiplier);
        set(&mut self.max_curve_multiplier, patch.max_curve_multiplier);
        if let Some(patch) = patch.auto_curve {
            self.auto_curve.apply(patch)?;
        }
        self.validate()
    }

    fn validate(&self) -> Result<(), String> {
        self.anti_phantom
            .binding
            .validate("Blade Ball Anti Phantom")?;
        validate_optional_key("Blade Ball Auto Parry keybind", self.keybind)?;
        validate_key("Blade Ball parry key", self.parry_key)?;
        validate_float(
            "Blade Ball curve multiplier",
            self.curve_multiplier,
            0.1,
            3.0,
        )?;
        self.singularity_check
            .validate("Blade Ball Singularity Check")?;
        self.cooldown_protection
            .validate("Blade Ball Cooldown Protection")?;
        self.randomized_curve_multiplier
            .validate("Blade Ball Randomized Curve Multiplier")?;
        validate_float(
            "Blade Ball minimum curve multiplier",
            self.min_curve_multiplier,
            0.1,
            3.0,
        )?;
        validate_float(
            "Blade Ball maximum curve multiplier",
            self.max_curve_multiplier,
            0.1,
            3.0,
        )?;
        if self.min_curve_multiplier > self.max_curve_multiplier {
            return Err(
                "Blade Ball minimum curve multiplier must not exceed the maximum".to_string(),
            );
        }
        self.auto_curve.validate()?;
        Ok(())
    }
}

impl BladeBallAutoCurveSettings {
    fn apply(&mut self, patch: BladeBallAutoCurvePatch) -> Result<(), String> {
        apply_bound(&mut self.binding, patch.binding)?;
        set(&mut self.mode, patch.mode);
        set(&mut self.customize_angle, patch.customize_angle);
        set(&mut self.backwards_y, patch.backwards_y);
        set(&mut self.accelerated_y, patch.accelerated_y);
        set(&mut self.camera_sensitivity, patch.camera_sensitivity);
        self.validate()
    }

    fn validate(&self) -> Result<(), String> {
        self.binding.validate("Blade Ball Auto Curve")?;
        validate_float(
            "Blade Ball Auto Curve backwards Y",
            self.backwards_y,
            -2000.0,
            2000.0,
        )?;
        validate_float(
            "Blade Ball Auto Curve accelerated Y",
            self.accelerated_y,
            -2000.0,
            2000.0,
        )?;
        if !self.camera_sensitivity.is_finite()
            || self.camera_sensitivity <= 0.0
            || self.camera_sensitivity > 2.0
        {
            return Err(
                "Blade Ball Auto Curve camera sensitivity must be above 0 and at most 2"
                    .to_string(),
            );
        }
        for (label, value) in [
            ("backwards X", 1800.0),
            ("backwards Y", self.backwards_y),
            ("randomized X", 2000.0),
            ("randomized Y", 500.0),
            ("accelerated Y", self.accelerated_y),
        ] {
            let scaled = f64::from(value) * 0.2 / f64::from(self.camera_sensitivity);
            if !scaled.is_finite() || scaled.abs() > f64::from(i32::MAX) {
                return Err(format!(
                    "Blade Ball Auto Curve {label} exceeds the input range"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn aerodynamic_setting_survives_roundtrip_and_preserves_older_profiles() {
        let mut settings: BladeBallSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.auto_parry.aerodynamic_slash_detection);
        let patch: BladeBallPatch =
            serde_json::from_str(r#"{"auto_parry":{"aerodynamic_slash_detection":false}}"#)
                .unwrap();
        settings.apply(patch).unwrap();
        assert!(!settings.auto_parry.aerodynamic_slash_detection);

        let encoded = serde_json::to_string(&settings).unwrap();
        let decoded: BladeBallSettings = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, settings);

        let before = settings.clone();
        let invalid: BladeBallPatch = serde_json::from_str(
            r#"{"auto_parry":{"aerodynamic_slash_detection":true,"curve_multiplier":-1}}"#,
        )
        .unwrap();
        assert!(settings.apply(invalid).is_err());
        assert_eq!(settings, before);
    }
}
