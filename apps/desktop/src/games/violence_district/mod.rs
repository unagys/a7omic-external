mod combat;
pub(crate) mod esp;
mod input;
mod lab;
mod player;
mod reader;
mod runtime;
#[cfg(test)]
#[path = "../../../tests/unit/games/violence_district/tests/mod.rs"]
mod tests;
mod types;

pub(crate) use runtime::RuntimeEngine;
pub(crate) use types::ViolenceDistrictStateDto;

use crate::games::runtime::{GameCapabilities, GameFrameHost, GameRuntime};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

#[allow(non_upper_case_globals)]
pub(crate) const vd_place_id: u64 = 93_978_595_733_734;
#[allow(non_upper_case_globals)]
pub(crate) const vd_universe_id: u64 = 6_739_698_191;

#[derive(Default)]
pub(crate) struct Runtime;

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {

        GameProfile::ViolenceDistrict

    }

    fn capabilities(&self) -> GameCapabilities {

        GameCapabilities {
            universal_tools: true,
            violence_district: true,
            ..Default::default()
        }

    }

    fn player_mods(&self, settings: &AppSettings) -> PlayerModsSettings {

        let settings = &settings.violence_district.player_mods;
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

    fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {

        FastFlagSettings::default()

    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {

        host.build_violence_district_frame(settings, bounds)

    }
}
