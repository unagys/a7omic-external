use crate::games::game_runtime::{GameCapabilities, GameFrameHost, GameRuntime, PlayerEnrichment};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

pub(crate) mod engine;

fn enrich_players(
    process: &crate::process::TargetProcess,
    addresses: &crate::platform::process_session::ResolvedAddresses,
    settings: &AppSettings,
    players: &mut [crate::services::players::PlayerSnapshot],
) -> Result<(), String> {
    crate::games::bladeball::ability_esp::enrich_players(process, addresses, settings, players);
    Ok(())
}

#[derive(Default)]
pub(crate) struct Runtime;

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        GameProfile::Universal
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            universal_tools: true,
            dynamic_world: true,
            ..Default::default()
        }
    }

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings {
        settings.universal.fastflags.as_fastflags()
    }

    fn player_enrichment(&self, settings: &AppSettings) -> Option<PlayerEnrichment> {
        (settings.blade_ball.esp.enabled && settings.blade_ball.esp.ability_esp)
            .then_some(enrich_players)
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
