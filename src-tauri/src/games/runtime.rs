use std::time::{Duration, Instant};

use crate::process::WindowBounds;
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GameCapabilities {
    pub(crate) combat: bool,
    pub(crate) universal_tools: bool,
    pub(crate) violence_district: bool,
    pub(crate) recorder: bool,
    pub(crate) ranked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GameDemand {
    pub(crate) dynamic_world: bool,
    pub(crate) full_skeleton: bool,
    pub(crate) maintenance_interval: Duration,
}

impl Default for GameDemand {
    fn default() -> Self {
        Self {
            dynamic_world: false,
            full_skeleton: false,
            maintenance_interval: Duration::from_millis(50),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GameOutput {
    pub(crate) wake_after: Option<Duration>,
}

#[derive(Debug, Default)]
pub(crate) struct RenderScene {
    pub(crate) frame: RenderFrame,
}

pub(crate) trait GameFrameHost {
    fn build_bladeball_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String>;

    fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String>;

    fn build_violence_district_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String>;
}

pub(crate) trait GameRuntime: Send {
    fn profile(&self) -> GameProfile;

    fn capabilities(&self) -> GameCapabilities;

    fn player_mods(&self, settings: &AppSettings) -> PlayerModsSettings;

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings;

    fn demand(&self, _settings: &AppSettings) -> GameDemand {
        let capabilities = self.capabilities();
        GameDemand {
            dynamic_world: capabilities.combat || capabilities.universal_tools,
            full_skeleton: capabilities.universal_tools,
            ..Default::default()
        }
    }

    fn activate(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn tick(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn control(&mut self, _settings: &AppSettings, _now: Instant) -> Result<GameOutput, String> {
        self.tick()?;
        Ok(GameOutput::default())
    }

    fn maintenance(&mut self, _settings: &AppSettings, _now: Instant) -> Result<(), String> {
        Ok(())
    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        let _ = (host, settings, bounds);
        Ok(RenderFrame::default())
    }

    fn scene(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderScene, String> {
        self.render(host, settings, bounds)
            .map(|frame| RenderScene { frame })
    }

    fn deactivate(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        self.deactivate()
    }
}

pub(crate) fn deactivate(active: &mut Option<Box<dyn GameRuntime>>) -> Result<(), String> {
    let Some(mut game) = active.take() else {
        return Ok(());
    };
    game.restore()
}

#[cfg(test)]
mod tests {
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
        let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(FailingRuntime {
            dropped: dropped.clone(),
        }));

        assert_eq!(deactivate(&mut active).unwrap_err(), "cleanup failed");
        assert!(active.is_none());
        assert!(dropped.load(Ordering::Acquire));
    }
}
