use std::time::{Duration, Instant};

use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::ProcessMemory;
use crate::process::TargetProcess;
use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::services::world::WorldEntityObservation;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

#[path = "game_runtime_frame.rs"]
mod game_runtime_frame;
#[path = "game_runtime_notice.rs"]
mod game_runtime_notice;

pub(crate) use game_runtime_frame::{GameFrameSource, GameFrameSourceHost};
pub(crate) use game_runtime_notice::{GameNotificationKind, GameNotificationRequest};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GameCapabilities {
    pub(crate) universal_tools: bool,
    pub(crate) dynamic_world: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GameDemand {
    pub(crate) universal_tools: bool,
    pub(crate) dynamic_world: bool,
    pub(crate) full_skeleton: bool,
    pub(crate) full_rate_control: bool,
    pub(crate) maintenance_interval: Duration,
}

impl Default for GameDemand {
    fn default() -> Self {
        Self {
            universal_tools: false,
            dynamic_world: false,
            full_skeleton: false,
            full_rate_control: false,
            maintenance_interval: Duration::from_millis(50),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct RenderScene {
    pub(crate) frame: RenderFrame,
}

pub(crate) type PlayerEnrichment = fn(
    &TargetProcess,
    &ResolvedAddresses,
    &AppSettings,
    &mut [PlayerSnapshot],
) -> Result<(), String>;

pub(crate) trait GameFrameHost: GameFrameSourceHost {
    fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String>;
}

pub(crate) trait GameModifierHost {
    fn process(&self) -> &dyn ProcessMemory;

    fn data_model(&self) -> usize;

    fn lighting(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize;

    fn clone_reader(&self) -> Result<TargetProcess, String>;
}

pub(crate) trait GameRuntime: Send {
    fn profile(&self) -> GameProfile;

    fn capabilities(&self) -> GameCapabilities;

    fn fastflags(&self, settings: &AppSettings) -> FastFlagSettings;

    fn demand(&self, _settings: &AppSettings) -> GameDemand {
        let capabilities = self.capabilities();
        GameDemand {
            universal_tools: capabilities.universal_tools,
            dynamic_world: capabilities.dynamic_world,
            full_skeleton: capabilities.universal_tools,
            ..Default::default()
        }
    }

    fn player_enrichment(&self, _settings: &AppSettings) -> Option<PlayerEnrichment> {
        None
    }

    fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        None
    }

    fn start_observer(
        &mut self,
        _start: GameObserverStart,
    ) -> Result<GameObserverStatusDto, String> {
        Err("game observer is unavailable for the active game".to_string())
    }

    fn stop_observer(&mut self) -> Result<GameObserverStatusDto, String> {
        Err("game observer is unavailable for the active game".to_string())
    }

    fn observer_status(&self) -> Result<GameObserverStatusDto, String> {
        Err("game observer is unavailable for the active game".to_string())
    }

    fn activate(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn tick(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn control(&mut self, _settings: &AppSettings, _now: Instant) -> Result<(), String> {
        self.tick()?;
        Ok(())
    }

    fn maintenance(&mut self, _settings: &AppSettings, _now: Instant) -> Result<(), String> {
        Ok(())
    }

    fn update_modifiers(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
        Ok(())
    }

    fn update_menu_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        _settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
        self.restore_modifiers(host)
    }

    fn observe_world(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _now: Instant,
    ) -> Result<Option<Vec<WorldEntityObservation>>, String> {
        Ok(None)
    }

    fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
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

pub(crate) fn update_game_modifiers(
    active: &mut Option<Box<dyn GameRuntime>>,
    host: &mut dyn GameModifierHost,
    settings: &AppSettings,
    now: Instant,
) -> Result<(), String> {
    let Some(game) = active.as_mut() else {
        return Ok(());
    };
    game.update_modifiers(host, settings, now)
}

pub(crate) fn update_menu_game_modifiers(
    active: &mut Option<Box<dyn GameRuntime>>,
    host: &mut dyn GameModifierHost,
    settings: &AppSettings,
    now: Instant,
) -> Result<(), String> {
    let Some(game) = active.as_mut() else {
        return Ok(());
    };
    game.update_menu_modifiers(host, settings, now)
}

pub(crate) fn restore_game_modifiers(
    active: &mut Option<Box<dyn GameRuntime>>,
    host: &mut dyn GameModifierHost,
) -> Result<(), String> {
    let Some(game) = active.as_mut() else {
        return Ok(());
    };
    game.restore_modifiers(host)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use crate::process::{ProcessError, ProcessIo, ProcessWrite};

    use super::*;

    struct FailingRuntime {
        dropped: Arc<AtomicBool>,
    }

    struct FakeProcess;

    impl ProcessIo for FakeProcess {
        fn read_bytes(&self, address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
            Err(ProcessError::PartialTransfer {
                address,
                actual: 0,
                expected: 1,
            })
        }
    }

    impl ProcessWrite for FakeProcess {
        fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {
            Err(ProcessError::WriteUnavailable)
        }
    }

    struct FakeHost {
        process: FakeProcess,
    }

    impl GameModifierHost for FakeHost {
        fn process(&self) -> &dyn crate::process::ProcessMemory {
            &self.process
        }

        fn data_model(&self) -> usize {
            0x1000
        }

        fn workspace(&self) -> usize {
            0
        }

        fn clone_reader(&self) -> Result<crate::process::TargetProcess, String> {
            Err("test host has no process reader".to_string())
        }
    }

    struct TrackingRuntime {
        updates: Arc<AtomicUsize>,
        restores: Arc<AtomicUsize>,
    }

    impl GameRuntime for TrackingRuntime {
        fn profile(&self) -> GameProfile {
            GameProfile::Universal
        }

        fn capabilities(&self) -> GameCapabilities {
            GameCapabilities::default()
        }

        fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {
            FastFlagSettings::default()
        }

        fn update_modifiers(
            &mut self,
            _host: &mut dyn GameModifierHost,
            _settings: &AppSettings,
            _now: Instant,
        ) -> Result<(), String> {
            self.updates.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
            self.restores.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    impl GameRuntime for FailingRuntime {
        fn profile(&self) -> GameProfile {
            GameProfile::Universal
        }

        fn capabilities(&self) -> GameCapabilities {
            GameCapabilities::default()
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

    #[test]
    fn modifier_dispatch_uses_the_active_game_and_restores_through_the_same_host() {
        let updates = Arc::new(AtomicUsize::new(0));
        let restores = Arc::new(AtomicUsize::new(0));
        let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(TrackingRuntime {
            updates: updates.clone(),
            restores: restores.clone(),
        }));
        let mut host = FakeHost {
            process: FakeProcess,
        };

        update_game_modifiers(
            &mut active,
            &mut host,
            &AppSettings::default(),
            Instant::now(),
        )
        .unwrap();
        restore_game_modifiers(&mut active, &mut host).unwrap();

        assert_eq!(updates.load(Ordering::Relaxed), 1);
        assert_eq!(restores.load(Ordering::Relaxed), 1);
    }
}
