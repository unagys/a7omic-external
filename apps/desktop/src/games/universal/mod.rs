use crate::games::runtime::{GameCapabilities, GameDemand, GameFrameHost, GameRuntime};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings, UniversalCombatRuntimeMode};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

pub(crate) mod avatar;
pub(crate) mod engine;
#[path = "avatar_visuals.services.rs"]
pub(crate) mod avatar_visuals;

#[derive(Default)]
pub(crate) struct Runtime;

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {

        GameProfile::Universal

    }

    fn capabilities(&self) -> GameCapabilities {

        GameCapabilities {
            universal_tools: true,
            avatar_visuals: true,
            ..Default::default()
        }

    }

    fn player_mods(&self, settings: &AppSettings) -> PlayerModsSettings {

        let settings = &settings.universal.player_mods;
        PlayerModsSettings {
            walkspeed_enabled: settings.walkspeed.binding.enabled,
            walkspeed: settings.walkspeed.value,
            jump_power_enabled: settings.jump_power.binding.enabled,
            jump_power: settings.jump_power.value,

            camera_fov_enabled: settings.camera_fov.binding.enabled,
            camera_fov_degrees: settings.camera_fov.value,

            noclip_enabled: settings.noclip.enabled,
            fly_enabled: settings.fly.binding.enabled,
            fly_speed: settings.fly.value,
            spinbot_enabled: settings.spinbot.binding.enabled,
            spinbot_speed: settings.spinbot.value,
        }

    }

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings {

        settings.universal.fastflags.as_fastflags()

    }

    fn demand(&self, settings: &AppSettings) -> GameDemand {

        let settings = &settings.universal;
        let combat = if settings.combat_v2.runtime_mode == UniversalCombatRuntimeMode::V2 {
            settings.combat_v2.aimbot.binding.enabled
                || settings.combat_v2.silent.binding.enabled
                || settings.combat_v2.trigger.binding.enabled
        } else {
            settings.aimbot.enabled || settings.silent_aim.enabled || settings.triggerbot.enabled
        };

        GameDemand {
            dynamic_world: true,
            full_skeleton: settings.esp.enabled || combat,
            ..Default::default()
        }

    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {

        host.build_universal_frame(settings, bounds)

    }
}
