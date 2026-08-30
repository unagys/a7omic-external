use std::time::Instant;

use crate::games::bladeball::auto_parry::AutoParryRuntime;
use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::games::game_runtime::{
    GameCapabilities, GameDemand, GameFrameHost, GameModifierHost, GameRuntime, PlayerEnrichment,
};
use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

pub(crate) mod engine;
mod world_controls;

use world_controls::WorldControls;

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
pub(crate) struct Runtime {
    auto_parry: AutoParryRuntime,
    world_controls: WorldControls,
}

impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        GameProfile::Universal
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            universal_tools: true,
            dynamic_world: true,
        }
    }

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings {
        settings.universal.fastflags.as_fastflags()
    }

    fn demand(&self, settings: &AppSettings) -> GameDemand {
        let capabilities = self.capabilities();
        GameDemand {
            universal_tools: capabilities.universal_tools,
            dynamic_world: capabilities.dynamic_world,
            full_skeleton: capabilities.universal_tools,
            full_rate_control: self.auto_parry.demand(&settings.blade_ball.auto_parry)
                || self
                    .auto_parry
                    .ball_stats_demand(&settings.blade_ball.ball_stats),
            ..Default::default()
        }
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
        let mut frame = host.build_universal_frame(settings, bounds)?;
        self.auto_parry
            .draw_ball_stats(&mut frame, &settings.blade_ball.ball_stats);
        Ok(frame)
    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        self.world_controls.update(
            host.process(),
            host.data_model(),
            host.lighting(),
            &settings.universal.world,
            now,
        )?;
        self.auto_parry.update(host, settings, now)
    }

    fn update_menu_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        self.auto_parry.suspend();
        self.world_controls.update(
            host.process(),
            host.data_model(),
            host.lighting(),
            &settings.universal.world,
            now,
        )
    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.auto_parry.suspend();
        self.world_controls.restore(host.process())
    }

    fn start_observer(
        &mut self,
        start: GameObserverStart,
    ) -> Result<GameObserverStatusDto, String> {
        self.auto_parry.start_observer(start)
    }

    fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
        self.auto_parry.stop_observer()
    }

    fn observer_status(&self) -> Result<GameObserverStatusDto, String> {
        Ok(self.auto_parry.observer_status())
    }
}
