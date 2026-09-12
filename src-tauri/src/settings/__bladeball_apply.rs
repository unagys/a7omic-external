use super::*;

impl BladeBallSettings {
    pub(crate) fn apply(&mut self, patch: BladeBallPatch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(patch) = patch.auto_parry {
            next.auto_parry.apply(patch)?;
        }
        if let Some(patch) = patch.auto_spam {
            next.auto_spam.apply(patch)?;
        }
        if let Some(patch) = patch.manual_spam {
            next.manual_spam.apply(patch)?;
        }
        if let Some(patch) = patch.triggerbot {
            next.triggerbot.apply(patch)?;
        }
        if let Some(patch) = patch.ability_triggerbot {
            next.ability_triggerbot.apply(patch)?;
        }
        set(
            &mut next.trigger_singularity_check,
            patch.trigger_singularity_check,
        );
        if let Some(patch) = patch.ball_stats {
            next.ball_stats.apply(patch)?;
        }
        if let Some(patch) = patch.esp {
            set(&mut next.esp.enabled, patch.enabled);
            set(&mut next.esp.ability_esp, patch.ability_esp);
            set_color(&mut next.esp.ability_esp_color, patch.ability_esp_color)?;
        }
        next.auto_parry.validate()?;
        next.auto_spam.validate()?;
        next.manual_spam.validate()?;
        next.triggerbot.validate()?;
        next.ability_triggerbot.validate()?;
        *self = next;
        Ok(())
    }
}
