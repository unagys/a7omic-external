use std::time::Instant;

use crate::games::bladeball::auto_parry::AutoParryRuntime;
use crate::games::game_runtime::{
    GameCapabilities, GameFrameHost, GameModifierHost, GameRuntime, PlayerEnrichment,
};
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
    crate::games::bladeball::ability_esp::enrich_players(process, addresses, settings, players)
}

#[derive(Default)]
pub(crate) struct Runtime {
    auto_parry: AutoParryRuntime,
}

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

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        if self.auto_parry.demand(&settings.blade_ball.auto_parry)
            || self
                .auto_parry
                .ball_stats_demand(&settings.blade_ball.ball_stats)
        {
            self.auto_parry.update(host, settings, now)
        } else {
            self.auto_parry.suspend();
            Ok(())
        }
    }

    fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.auto_parry.suspend();
        Ok(())
    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        let mut frame = host.build_universal_frame(settings, bounds)?;
        self.auto_parry
            .draw_ball_stats(&mut frame, &settings.blade_ball.ball_stats);
        Ok(frame)
    }
}
