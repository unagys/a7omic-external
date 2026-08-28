use crate::games::runtime::{GameCapabilities, GameFrameHost, GameRuntime};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

pub(crate) mod ability_esp;
pub(crate) mod auto_parry;
pub(crate) mod ball;
pub(crate) mod combat;
pub(crate) mod esp;
pub(crate) mod ranked_tracker;
pub(crate) mod recorder;

#[derive(Default)]
pub(crate) struct Runtime;

impl GameRuntime for Runtime {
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
