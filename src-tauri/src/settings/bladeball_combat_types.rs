use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallAutoSpamSettings {
    pub binding: BoundFeatureSettings,
    pub parry_type: BladeBallParryType,
    pub spam_threshold: f32,
    pub min_spam_distance_speed_divisor: f32,
    pub min_spam_distance: f32,
    pub max_speed_divisor: f32,
    pub max_spam_distance: f32,
    pub singularity_check: bool,
}

impl Default for BladeBallAutoSpamSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                mode: FeatureMode::Hold,
                ..Default::default()
            },
            parry_type: BladeBallParryType::Keyboard,
            spam_threshold: 2.5,
            min_spam_distance_speed_divisor: 6.0,
            min_spam_distance: 95.0,
            max_speed_divisor: 5.0,
            max_spam_distance: 30.0,
            singularity_check: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallManualSpamSettings {
    pub binding: BoundFeatureSettings,
    pub parry_type: BladeBallParryType,
    pub target_cps: f32,
}

impl Default for BladeBallManualSpamSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                mode: FeatureMode::Hold,
                ..Default::default()
            },
            parry_type: BladeBallParryType::Keyboard,
            target_cps: 150.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BladeBallTriggerSettings {
    pub binding: BoundFeatureSettings,
    pub parry_type: BladeBallParryType,
    pub reaction_ms: f32,
    pub randomized_reaction: bool,
    pub min_reaction_ms: f32,
    pub max_reaction_ms: f32,
    pub no_click_on_spawn: bool,
    pub minimum_speed: f32,
    pub auto_turn_off_autoparry: bool,
}

impl Default for BladeBallTriggerSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                mode: FeatureMode::Hold,
                ..Default::default()
            },
            parry_type: BladeBallParryType::Keyboard,
            reaction_ms: 0.0,
            randomized_reaction: false,
            min_reaction_ms: 0.0,
            max_reaction_ms: 100.0,
            no_click_on_spawn: false,
            minimum_speed: 10.0,
            auto_turn_off_autoparry: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BladeBallAutoSpamPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub parry_type: Option<BladeBallParryType>,
    pub spam_threshold: Option<f32>,
    pub min_spam_distance_speed_divisor: Option<f32>,
    pub min_spam_distance: Option<f32>,
    pub max_speed_divisor: Option<f32>,
    pub max_spam_distance: Option<f32>,
    pub singularity_check: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BladeBallManualSpamPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub parry_type: Option<BladeBallParryType>,
    pub target_cps: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BladeBallTriggerPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub parry_type: Option<BladeBallParryType>,
    pub reaction_ms: Option<f32>,
    pub randomized_reaction: Option<bool>,
    pub min_reaction_ms: Option<f32>,
    pub max_reaction_ms: Option<f32>,
    pub no_click_on_spawn: Option<bool>,
    pub minimum_speed: Option<f32>,
    pub auto_turn_off_autoparry: Option<bool>,
}

impl BladeBallAutoSpamSettings {
    pub(super) fn apply(&mut self, patch: BladeBallAutoSpamPatch) -> Result<(), String> {
        apply_bound(&mut self.binding, patch.binding)?;
        set(&mut self.parry_type, patch.parry_type);
        set(&mut self.spam_threshold, patch.spam_threshold);
        set(
            &mut self.min_spam_distance_speed_divisor,
            patch.min_spam_distance_speed_divisor,
        );
        set(&mut self.min_spam_distance, patch.min_spam_distance);
        set(&mut self.max_speed_divisor, patch.max_speed_divisor);
        set(&mut self.max_spam_distance, patch.max_spam_distance);
        set(&mut self.singularity_check, patch.singularity_check);
        self.validate()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.binding.validate("Blade Ball Auto Spam")?;
        validate_float("Blade Ball spam threshold", self.spam_threshold, 1.0, 3.0)?;
        validate_float(
            "Blade Ball minimum spam speed divisor",
            self.min_spam_distance_speed_divisor,
            0.0,
            100.0,
        )?;
        validate_float(
            "Blade Ball minimum spam distance",
            self.min_spam_distance,
            0.0,
            500.0,
        )?;
        validate_float(
            "Blade Ball maximum spam speed divisor",
            self.max_speed_divisor,
            0.0,
            100.0,
        )?;
        validate_float(
            "Blade Ball maximum spam distance",
            self.max_spam_distance,
            0.0,
            200.0,
        )?;
        Ok(())
    }
}

impl BladeBallManualSpamSettings {
    pub(super) fn apply(&mut self, patch: BladeBallManualSpamPatch) -> Result<(), String> {
        apply_bound(&mut self.binding, patch.binding)?;
        set(&mut self.parry_type, patch.parry_type);
        set(&mut self.target_cps, patch.target_cps);
        self.validate()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.binding.validate("Blade Ball Manual Spam")?;
        validate_float(
            "Blade Ball Manual Spam target CPS",
            self.target_cps,
            20.0,
            1000.0,
        )
    }
}

impl BladeBallTriggerSettings {
    pub(super) fn apply(&mut self, patch: BladeBallTriggerPatch) -> Result<(), String> {
        apply_bound(&mut self.binding, patch.binding)?;
        set(&mut self.parry_type, patch.parry_type);
        set(&mut self.reaction_ms, patch.reaction_ms);
        set(&mut self.randomized_reaction, patch.randomized_reaction);
        set(&mut self.min_reaction_ms, patch.min_reaction_ms);
        set(&mut self.max_reaction_ms, patch.max_reaction_ms);
        set(&mut self.no_click_on_spawn, patch.no_click_on_spawn);
        set(&mut self.minimum_speed, patch.minimum_speed);
        set(
            &mut self.auto_turn_off_autoparry,
            patch.auto_turn_off_autoparry,
        );
        self.validate()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.binding.validate("Blade Ball Triggerbot")?;
        for (label, value) in [
            ("reaction time", self.reaction_ms),
            ("minimum reaction time", self.min_reaction_ms),
            ("maximum reaction time", self.max_reaction_ms),
        ] {
            validate_float(label, value, 0.0, 1000.0)?;
        }
        validate_float(
            "Blade Ball minimum trigger speed",
            self.minimum_speed,
            0.0,
            100.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_spam_source_slider_limits_commit_atomically() {

        let mut settings = BladeBallSettings::default();
        settings
            .apply(BladeBallPatch {
                auto_spam: Some(BladeBallAutoSpamPatch {
                    min_spam_distance_speed_divisor: Some(0.0),
                    min_spam_distance: Some(500.0),
                    max_speed_divisor: Some(100.0),
                    max_spam_distance: Some(200.0),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        let before = settings.clone();

        assert!(
            settings
                .apply(BladeBallPatch {
                    auto_spam: Some(BladeBallAutoSpamPatch {
                        max_spam_distance: Some(200.1),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);

    }

    #[test]
    fn trigger_source_slider_limits_commit_atomically() {
        let mut settings = BladeBallSettings::default();
        settings
            .apply(BladeBallPatch {
                triggerbot: Some(BladeBallTriggerPatch {
                    reaction_ms: Some(1000.0),
                    min_reaction_ms: Some(1000.0),
                    max_reaction_ms: Some(0.0),
                    minimum_speed: Some(100.0),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(settings.triggerbot.reaction_ms, 1000.0);
        let before = settings.clone();
        assert!(
            settings
                .apply(BladeBallPatch {
                    triggerbot: Some(BladeBallTriggerPatch {
                        minimum_speed: Some(100.1),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(settings, before);
    }
}
