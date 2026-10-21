use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

struct FailingRuntime {
    dropped: Arc<AtomicBool>,
}

impl GameRuntime for FailingRuntime {
    fn profile(&self) -> GameProfile {

        GameProfile::BladeBall

    }

    fn capabilities(&self) -> GameCapabilities {

        GameCapabilities::default()

    }

    fn player_mods(&self, _settings: &AppSettings) -> PlayerModsSettings {

        PlayerModsSettings::default()

    }

    fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {

        FastFlagSettings::default()

    }

    fn deactivate(&mut self) -> Result<(), String> {

        Err("cleanup failed".to_string())

    }
}

impl Drop for FailingRuntime {
    fn drop(&mut self) {

        self.dropped.store(true, Ordering::Release);

    }
}

#[test]
fn cleanup_failure_drops_the_runtime_and_fails_closed() {

    let dropped = Arc::new(AtomicBool::new(false));
    let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(FailingRuntime { dropped: dropped.clone() }));

    assert_eq!(deactivate(&mut active).unwrap_err(), "cleanup failed");
    assert!(active.is_none());
    assert!(dropped.load(Ordering::Acquire));

}

#[test]
fn universal_idle_keeps_core_sampling_without_full_pose_in_every_combat_mode() {

    let runtime = crate::games::universal::Runtime;
    let mut settings = AppSettings::default();
    for mode in [
        crate::settings::UniversalCombatRuntimeMode::Legacy,
        crate::settings::UniversalCombatRuntimeMode::Shadow,
        crate::settings::UniversalCombatRuntimeMode::V2,
    ] {

        settings.universal.combat_v2.runtime_mode = mode;
        let demand = runtime.demand(&settings);
        assert!(demand.dynamic_world);
        assert!(!demand.full_skeleton);
        assert_eq!(demand.maintenance_interval, GameDemand::default().maintenance_interval);
        assert!(runtime.capabilities().universal_tools);

    }

}

#[test]
fn universal_full_pose_follows_esp_and_the_combat_mode_that_owns_activation() {

    use crate::settings::UniversalCombatRuntimeMode;

    let runtime = crate::games::universal::Runtime;
    for mode in [
        UniversalCombatRuntimeMode::Legacy,
        UniversalCombatRuntimeMode::Shadow,
        UniversalCombatRuntimeMode::V2,
    ] {

        for feature in 0..4 {

            let mut settings = AppSettings::default();
            settings.universal.combat_v2.runtime_mode = mode;
            if feature == 0 {
                settings.universal.esp.enabled = true;
            } else if mode == UniversalCombatRuntimeMode::V2 {
                match feature {

                    1 => settings.universal.combat_v2.aimbot.binding.enabled = true,
                    2 => settings.universal.combat_v2.silent.binding.enabled = true,
                    _ => settings.universal.combat_v2.trigger.binding.enabled = true,

                }
            } else {
                match feature {

                    1 => settings.universal.aimbot.enabled = true,
                    2 => settings.universal.silent_aim.enabled = true,
                    _ => settings.universal.triggerbot.enabled = true,

                }
            }
            assert!(runtime.demand(&settings).full_skeleton, "mode={mode:?} feature={feature}");

        }
        let mut settings = AppSettings::default();
        settings.universal.combat_v2.runtime_mode = mode;
        if mode == UniversalCombatRuntimeMode::V2 {

            settings.universal.aimbot.enabled = true;
            settings.universal.silent_aim.enabled = true;
            settings.universal.triggerbot.enabled = true;

        } else {

            settings.universal.combat_v2.aimbot.binding.enabled = true;
            settings.universal.combat_v2.silent.binding.enabled = true;
            settings.universal.combat_v2.trigger.binding.enabled = true;

        }
        assert!(!runtime.demand(&settings).full_skeleton);

    }

}
