use crate::games::runtime::{GameCapabilities, GameFrameHost, GameRuntime};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

pub(crate) mod parry_visualizer;
pub(crate) mod assist;
pub(crate) mod target;
pub(crate) mod target_outline;
pub(crate) mod ability_esp;
pub(crate) mod auto_parry;
pub(crate) mod ball;
pub(crate) mod combat;
#[cfg(debug_assertions)]
pub(crate) mod diagnostics;
pub(crate) mod esp;
pub(crate) mod ranked_tracker;
pub(crate) mod recorder;
pub(crate) mod skin_changer;

#[derive(Default)]
pub(crate) struct Runtime;

impl GameRuntime for Runtime {
    fn demand(&self, settings: &AppSettings) -> crate::games::runtime::GameDemand {

        crate::games::runtime::GameDemand {
            dynamic_world: true,
            full_skeleton: settings.ball_stats.debug_target,
            ..Default::default()
        }

    }

    fn profile(&self) -> GameProfile {

        GameProfile::BladeBall

    }

    fn capabilities(&self) -> GameCapabilities {

        GameCapabilities {
            combat: true,
            recorder: true,
            ranked: true,
            ..Default::default()
        }

    }

    fn player_mods(&self, settings: &AppSettings) -> PlayerModsSettings {

        settings.player_mods.clone()

    }

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings {

        settings.fastflags.clone()

    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {

        host.build_bladeball_frame(settings, bounds)

    }
}
