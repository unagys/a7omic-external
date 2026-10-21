use crate::settings::AppSettings;

macro_rules! toggle_fields {
    ($name:ident { $($head:ident $(.$tail:ident)+),+ $(,)? }) => {
        pub(super) struct $name([bool; <[()]>::len(&[$(toggle_fields!(@unit $head)),+])]);

        impl $name {
            pub(super) fn capture(settings: &AppSettings) -> Self {

                Self([$(settings.$head$(.$tail)+),+])

            }

            pub(super) fn apply(&self, updated: &AppSettings, current: &mut AppSettings) {

                let mut before = self.0.iter();
                $(
                    if *before.next().expect("toggle baseline field") != updated.$head$(.$tail)+ {
                        current.$head$(.$tail)+ = !current.$head$(.$tail)+;
                    }
                )+

            }
        }
    };
    (@unit $head:ident) => { () };
}

toggle_fields!(BladeBallToggles {
    assist.binding.enabled,
    auto_parry.enabled,
    auto_parry.humanizer_enabled,
    auto_parry.auto_curve_enabled,
    triggerbot.enabled,
    ability_triggerbot.enabled,
    auto_spam.enabled,
    manual_spam.enabled,
    auto_parry.singularity_check.enabled,
    auto_parry.cooldown_protection.enabled,
    auto_parry.randomized_curve_multiplier.enabled,
    auto_parry.bounty_detection.enabled,
    auto_parry.aerodynamic_slash_detection.enabled,
    auto_parry.telekinesis_detection.enabled,
    auto_parry.freeze_detection.enabled,
    auto_parry.martyrdom_detection.enabled,
    auto_parry.anti_phantom.enabled,
    triggerbot.singularity_detection.enabled,
    ability_triggerbot.singularity_detection.enabled,
    auto_spam.singularity_check.enabled,
    auto_spam.pulse_detection.enabled,
    esp.ability_esp,
    player_mods.walkspeed_enabled,
    player_mods.jump_power_enabled,
    player_mods.camera_fov_enabled,
    player_mods.noclip_enabled,
    player_mods.fly_enabled,
    player_mods.spinbot_enabled,
});

toggle_fields!(UniversalToggles {
    universal.combat_v2.aimbot.binding.enabled,
    universal.aimbot.enabled,
    universal.aimbot.prediction_enabled,
    universal.aimbot.shake_enabled,
    universal.combat_v2.silent.binding.enabled,
    universal.silent_aim.enabled,
    universal.combat_v2.trigger.binding.enabled,
    universal.triggerbot.enabled,
    universal.triggerbot.prediction_enabled,
    universal.player_mods.walkspeed.binding.enabled,
    universal.player_mods.jump_power.binding.enabled,
    universal.player_mods.camera_fov.binding.enabled,
    universal.player_mods.noclip.enabled,
    universal.player_mods.fly.binding.enabled,
    universal.player_mods.spinbot.binding.enabled,
});

toggle_fields!(ViolenceDistrictToggles {
    violence_district.aim.enabled,
    violence_district.aim.prediction_enabled,
    violence_district.player_mods.walkspeed.binding.enabled,
    violence_district.player_mods.jump_power.binding.enabled,
    violence_district.player_mods.camera_fov.binding.enabled,
    violence_district.player_mods.noclip.enabled,
    violence_district.player_mods.fly.binding.enabled,
    violence_district.player_mods.spinbot.binding.enabled,
});

#[cfg(test)]
#[path = "../../../tests/unit/runtime/keys/toggle_delta.rs"]
mod tests;
