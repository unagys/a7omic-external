use std::time::Instant;

use crate::games::bladeball::auto_parry::{AutoParryRuntime, blade_ball_loaded};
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

    crate::games::bladeball::ability_esp::enrich_players(process, addresses, settings, players)

}

#[derive(Default)]
pub(crate) struct Runtime {
    auto_parry: AutoParryRuntime,
    blade_ball_active: bool,
    world_controls: WorldControls,
}

impl Runtime {
    fn quiesce_auto_parry(&mut self) -> Result<(), String> {

        match self.auto_parry.quiesce_input()? {
            true => Ok(()),
            false => Err("Blade Ball input release is pending".to_string()),
        }

    }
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

    fn demand(&self, settings: &AppSettings) -> GameDemand {

        let capabilities = self.capabilities();
        let input_quiescent = self.auto_parry.input_quiescence().0;
        let combat = self.blade_ball_active && self.auto_parry.demand(&settings.blade_ball);
        let ball_stats = self.blade_ball_active
            && self
                .auto_parry
                .ball_stats_demand(&settings.blade_ball.ball_stats);
        GameDemand {
            universal_tools: capabilities.universal_tools,
            dynamic_world: capabilities.dynamic_world,
            full_skeleton: capabilities.universal_tools,
            input_busy: combat || !input_quiescent,
            full_rate_control: combat || ball_stats || !input_quiescent,
            ..Default::default()
        }

    }

    fn player_enrichment(&self, settings: &AppSettings) -> Option<PlayerEnrichment> {

        (self.blade_ball_active
            && settings.blade_ball.esp.enabled
            && settings.blade_ball.esp.ability_esp)
            .then_some(enrich_players)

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

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {

        let mut frame = host.build_universal_frame_scoped(
            settings,
            bounds,
            self.blade_ball_active,
        )?;
        if self.blade_ball_active {
            self.auto_parry
                .draw_ball_stats(&mut frame, &settings.blade_ball.ball_stats);
        }
        Ok(frame)

    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), String> {

        self.blade_ball_active = blade_ball_loaded(host.process(), host.data_model());
        if !self.blade_ball_active {
            self.auto_parry.leave_universe()?;
        }

        self.world_controls.update(
            host.process(),
            host.data_model(),
            host.lighting(),
            &settings.universal.world,
            now,
        )?;
        if !self.blade_ball_active {
            return Ok(());
        }
        if input_allowed {
            self.auto_parry.update(host, settings, now)
        } else {
            self.auto_parry.suspend_input()
        }

    }

    fn pause_input(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {

        self.quiesce_auto_parry()

    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {

        let input = self.quiesce_auto_parry();
        let world = host.restore_memory(&mut |process| self.world_controls.restore(process));
        match (input, world) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) => Err(format!("Input: {error}")),
            (Ok(()), Err(error)) => Err(format!("World: {error}")),
            (Err(input), Err(world)) => Err(format!("Input: {input} | World: {world}")),
        }

    }

    fn quiesce_input(&mut self) -> Result<bool, String> {

        self.auto_parry.quiesce_input()

    }

    fn deactivate(&mut self) -> Result<(), String> {

        self.quiesce_auto_parry()

    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blade_demand_and_enrichment_require_the_blade_ball_universe() {

        let mut settings = AppSettings::default();
        settings.blade_ball.auto_parry.enabled = true;
        settings.blade_ball.esp.enabled = true;
        settings.blade_ball.esp.ability_esp = true;
        let mut runtime = Runtime::default();

        assert!(!runtime.demand(&settings).input_busy);
        assert!(!runtime.demand(&settings).full_rate_control);
        assert!(runtime.player_enrichment(&settings).is_none());

        runtime.blade_ball_active = true;

        assert!(runtime.demand(&settings).input_busy);
        assert!(runtime.demand(&settings).full_rate_control);
        assert!(runtime.player_enrichment(&settings).is_some());

    }
}
