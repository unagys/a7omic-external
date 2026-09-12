use std::time::{Duration, Instant};

use crate::games::game_observer::{GameObserverStart, GameObserverStatusDto};
use crate::platform::process_session::ResolvedAddresses;
use crate::process::ProcessMemory;
use crate::process::TargetProcess;
use crate::process::WindowBounds;
use crate::services::players::{PlayerRosterSnapshot, PlayerSnapshot};
use crate::services::world::{WorldObservation, WorldSnapshot};
use crate::settings::{AppSettings, FastFlagSettings, PlayerModsSettings};
use crate::shared::frame::RenderFrame;
use crate::state::GameProfile;

mod game_runtime_frame {

    use std::sync::Arc;

    use crate::process::WindowBounds;
    use crate::services::players::{PlayerRosterSnapshot, PlayerSnapshot};
    use crate::shared::shared_math::Mat4;
    use crate::state::GameProfile;

    #[derive(Clone, Debug)]
    pub(crate) struct GameFrameSource {
        pub(crate) profile: GameProfile,
        pub(crate) roster_sequence: u64,
        pub(crate) roster: PlayerRosterSnapshot,
        pub(crate) local_player: Option<Arc<PlayerSnapshot>>,
        pub(crate) place_id: Option<u64>,
        pub(crate) camera_forward: Option<[f32; 2]>,
        pub(crate) view_projection: Mat4,
        pub(crate) bounds: WindowBounds,
    }

    pub(crate) trait GameFrameSourceHost {
        fn frame_source(
            &self,
            profile: GameProfile,
            bounds: WindowBounds,
        ) -> Result<Option<GameFrameSource>, String>;
    }
}
pub(crate) use crate::services::notification::{GameNotificationKind, GameNotificationRequest};
pub(crate) use game_runtime_frame::{GameFrameSource, GameFrameSourceHost};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GameCapabilities {
    pub(crate) universal_tools: bool,
    pub(crate) dynamic_world: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GameDemand {
    pub(crate) universal_tools: bool,
    pub(crate) silent_aim_only: bool,
    pub(crate) dynamic_world: bool,
    pub(crate) full_skeleton: bool,
    pub(crate) full_rate_control: bool,
    pub(crate) input_busy: bool,
    pub(crate) camera_busy: bool,
    pub(crate) maintenance_interval: Duration,
}

impl Default for GameDemand {
    fn default() -> Self {
        Self {
            universal_tools: false,
            silent_aim_only: false,
            dynamic_world: false,
            full_skeleton: false,
            full_rate_control: false,
            input_busy: false,
            camera_busy: false,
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
    fn draw_district_aim(
        &self,
        _frame: &mut RenderFrame,
        _source: &GameFrameSource,
        _settings: crate::settings::ViolenceDistrictAimSettings,
    ) -> Option<crate::games::violence_district::__aim::Highlight> {
        None
    }

    fn draw_silent_overlay(
        &self,
        _frame: &mut RenderFrame,
        _settings: &crate::settings::UniversalSilentSettings,
    ) -> Option<crate::services::players::PlayerKey> {
        None
    }

    fn build_universal_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String>;

    fn build_universal_frame_scoped(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
        _profile: GameProfile,
        _blade_ball_active: bool,
    ) -> Result<RenderFrame, String> {
        self.build_universal_frame(settings, bounds)
    }
}

pub(crate) trait GameModifierHost {
    fn process(&self) -> &dyn ProcessMemory;

    fn restore_memory(
        &self,
        restore: &mut dyn FnMut(&dyn ProcessMemory) -> Result<(), String>,
    ) -> Result<(), String> {
        restore(self.process())
    }

    fn data_model(&self) -> usize;

    fn lighting(&self) -> usize {
        0
    }

    fn workspace(&self) -> usize;

    fn clone_reader(&self) -> Result<TargetProcess, String>;

    fn prepare_process(&self, _writable: bool) -> Result<crate::process::ProcessStart, String> {
        Err("game modifier host cannot prepare its process".to_string())
    }

    fn local_player(&self) -> Option<PlayerSnapshot> {
        None
    }

    fn local_snapshot(&self) -> Option<std::sync::Arc<PlayerSnapshot>> {
        self.local_player().map(std::sync::Arc::new)
    }

    fn player_roster(&self) -> PlayerRosterSnapshot {
        PlayerRosterSnapshot::default()
    }

    fn world_entities(&self) -> WorldSnapshot {
        WorldSnapshot::default()
    }

    fn ping_ms(&self) -> Option<f32> {
        None
    }

    fn key_pressed(&self, _key: u16) -> bool {
        false
    }

    fn move_mouse(&mut self, _x: i32, _y: i32) -> Result<bool, String> {
        Err("game mouse movement is unavailable".to_string())
    }

    fn press_key(&mut self, _key: u16, _release_ms: u16) -> Result<bool, String> {
        Err("game input is unavailable".to_string())
    }

    fn click_primary(&mut self, _release_ms: u16) -> Result<bool, String> {
        Err("game mouse input is unavailable".to_string())
    }

    fn begin_hold(&mut self, _key: u16) -> Result<Option<u64>, String> {
        Err("game hold input is unavailable".into())
    }

    fn movement_pressed(&self) -> bool {
        false
    }

    fn begin_movement_hold(&mut self, _key: u16) -> Result<Option<u64>, String> {
        Err("game movement input is unavailable".into())
    }

    fn renew_hold(&mut self, _token: u64) -> Result<bool, String> {
        Ok(false)
    }

    fn end_hold(&mut self, _token: u64) -> Result<(), String> {
        Ok(())
    }

    fn release_input(&mut self) -> Result<(), String> {
        Err("game input recovery is unavailable".into())
    }

    fn character_world_depth(
        &self,
        _now: Instant,
    ) -> std::sync::Arc<[crate::shared::frame::DepthMesh]> {
        std::sync::Arc::from([])
    }

    fn world_geometry(&self, _now: Instant) -> Option<crate::shared::frame::WorldGeometry> {
        None
    }

    fn refresh_world_depth(
        &mut self,
        ignored_parts: std::sync::Arc<[usize]>,
        now: Instant,
    ) -> Result<std::sync::Arc<[crate::shared::frame::DepthMesh]>, String>;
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

    fn player_roster_committed(
        &mut self,
        _settings: &AppSettings,
        _snapshot: &PlayerRosterSnapshot,
    ) -> Result<(), String> {
        Ok(())
    }

    fn player_mods(&self, _settings: &AppSettings) -> Option<PlayerModsSettings> {
        None
    }

    fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        None
    }

    fn has_notice(&self) -> bool {
        true
    }

    fn action_note(&self) -> Option<&str> {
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
        _input_allowed: bool,
        _now: Instant,
    ) -> Result<(), String> {
        Ok(())
    }

    fn observe_world(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _now: Instant,
    ) -> Result<Option<WorldObservation>, String> {
        Ok(None)
    }

    fn world_committed(
        &mut self,
        _settings: &AppSettings,
        _snapshot: &WorldSnapshot,
        _now_ms: u64,
    ) -> Result<(), String> {
        Ok(())
    }

    fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
        Ok(())
    }

    fn pause_input(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _settings: &AppSettings,
        _now: Instant,
    ) -> Result<(), String> {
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

    fn quiesce_input(&mut self) -> Result<bool, String> {
        Ok(true)
    }

    fn restore(&mut self) -> Result<(), String> {
        self.deactivate()
    }
}

pub(crate) fn deactivate(active: &mut Option<Box<dyn GameRuntime>>) -> Result<(), String> {
    if let Some(game) = active.as_mut()
        && !game.quiesce_input()?
    {
        return Err("game input release is pending".to_string());
    }

    let Some(game) = active.as_mut() else {
        return Ok(());
    };
    game.restore()?;
    *active = None;
    Ok(())
}

pub(crate) fn update_game_modifiers(
    active: &mut Option<Box<dyn GameRuntime>>,
    host: &mut dyn GameModifierHost,
    settings: &AppSettings,
    input_allowed: bool,
    now: Instant,
) -> Result<(), String> {
    let Some(game) = active.as_mut() else {
        return Ok(());
    };
    game.update_modifiers(host, settings, input_allowed, now)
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

pub(crate) fn pause_game_input(
    active: &mut Option<Box<dyn GameRuntime>>,
    host: &mut dyn GameModifierHost,
    settings: &AppSettings,
    now: Instant,
) -> Result<(), String> {
    let profile = active
        .as_mut()
        .map_or(Ok(()), |game| game.pause_input(host, settings, now));
    let native = host.release_input();
    match (profile, native) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(format!("Profile: {error}")),
        (Ok(()), Err(error)) => Err(format!("Native: {error}")),
        (Err(profile), Err(native)) => Err(format!("Profile: {profile} | Native: {native}")),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use crate::process::{ProcessError, ProcessIo, ProcessWrite};

    use super::*;

    struct FailingRuntime {
        dropped: Arc<AtomicBool>,
        fail_cleanup: Arc<AtomicBool>,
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
        releases: usize,
        fail_release: bool,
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

        fn release_input(&mut self) -> Result<(), String> {
            self.releases += 1;
            if self.fail_release {
                Err("native release failed".into())
            } else {
                Ok(())
            }
        }

        fn refresh_world_depth(
            &mut self,
            _ignored_parts: std::sync::Arc<[usize]>,
            _now: Instant,
        ) -> Result<std::sync::Arc<[crate::shared::frame::DepthMesh]>, String> {
            Ok(std::sync::Arc::from([]))
        }
    }

    struct TrackingRuntime {
        updates: Arc<AtomicUsize>,
        restores: Arc<AtomicUsize>,
        pauses: Arc<AtomicUsize>,
        fail_pause: bool,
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
            _input_allowed: bool,
            _now: Instant,
        ) -> Result<(), String> {
            self.updates.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
            self.restores.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        fn pause_input(
            &mut self,
            _host: &mut dyn GameModifierHost,
            _settings: &AppSettings,
            _now: Instant,
        ) -> Result<(), String> {
            self.pauses.fetch_add(1, Ordering::Relaxed);
            if self.fail_pause {
                Err("action release failed".into())
            } else {
                Ok(())
            }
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
            if self.fail_cleanup.load(Ordering::Acquire) {
                Err("cleanup failed".to_string())
            } else {
                Ok(())
            }
        }
    }

    impl Drop for FailingRuntime {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::Release);
        }
    }

    #[test]
    fn cleanup_failure_retains_the_runtime_until_an_explicit_retry_succeeds() {
        let dropped = Arc::new(AtomicBool::new(false));
        let fail_cleanup = Arc::new(AtomicBool::new(true));
        let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(FailingRuntime {
            dropped: dropped.clone(),
            fail_cleanup: fail_cleanup.clone(),
        }));

        assert_eq!(deactivate(&mut active).unwrap_err(), "cleanup failed");
        assert!(active.is_some());
        assert!(!dropped.load(Ordering::Acquire));

        fail_cleanup.store(false, Ordering::Release);
        assert!(deactivate(&mut active).is_ok());
        assert!(active.is_none());
        assert!(dropped.load(Ordering::Acquire));
    }

    #[test]
    fn cleanup_of_an_empty_runtime_is_idempotent() {
        let mut active = None;
        assert!(deactivate(&mut active).is_ok());
        assert!(deactivate(&mut active).is_ok());
        assert!(active.is_none());
    }

    #[test]
    fn modifier_dispatch_uses_the_active_game_and_restores_through_the_same_host() {
        let updates = Arc::new(AtomicUsize::new(0));
        let restores = Arc::new(AtomicUsize::new(0));
        let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(TrackingRuntime {
            updates: updates.clone(),
            restores: restores.clone(),
            pauses: Arc::new(AtomicUsize::new(0)),
            fail_pause: false,
        }));
        let mut host = FakeHost {
            process: FakeProcess,
            releases: 0,
            fail_release: false,
        };

        update_game_modifiers(
            &mut active,
            &mut host,
            &AppSettings::default(),
            true,
            Instant::now(),
        )
        .unwrap();
        restore_game_modifiers(&mut active, &mut host).unwrap();

        assert_eq!(updates.load(Ordering::Relaxed), 1);
        assert_eq!(restores.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn input_pause_attempts_game_and_native_release_even_if_either_fails() {
        for fail_pause in [false, true] {
            for fail_release in [false, true] {
                let pauses = Arc::new(AtomicUsize::new(0));
                let restores = Arc::new(AtomicUsize::new(0));
                let updates = Arc::new(AtomicUsize::new(0));
                let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(TrackingRuntime {
                    updates: updates.clone(),
                    restores: restores.clone(),
                    pauses: pauses.clone(),
                    fail_pause,
                }));
                let mut host = FakeHost {
                    process: FakeProcess,
                    releases: 0,
                    fail_release,
                };
                let result = pause_game_input(
                    &mut active,
                    &mut host,
                    &AppSettings::default(),
                    Instant::now(),
                );
                let expected = match (fail_pause, fail_release) {
                    (false, false) => Ok(()),
                    (true, false) => Err("Profile: action release failed".into()),
                    (false, true) => Err("Native: native release failed".into()),
                    (true, true) => {
                        Err("Profile: action release failed | Native: native release failed".into())
                    }
                };
                assert_eq!(result, expected);
                assert_eq!(pauses.load(Ordering::Relaxed), 1);
                assert_eq!(host.releases, 1);
                assert_eq!(
                    restores.load(Ordering::Relaxed),
                    0,
                    "pause must not reset visual leases"
                );
                assert_eq!(
                    updates.load(Ordering::Relaxed),
                    0,
                    "pause must not run new game actions"
                );
                assert!(active.is_some(), "pausing must retain the current profile");
            }
        }
    }

    #[test]
    fn a_missing_game_does_not_skip_owned_native_input_release() {
        let mut active = None;
        let mut host = FakeHost {
            process: FakeProcess,
            releases: 0,
            fail_release: true,
        };
        assert_eq!(
            pause_game_input(
                &mut active,
                &mut host,
                &AppSettings::default(),
                Instant::now()
            ),
            Err("Native: native release failed".into())
        );
        host.fail_release = false;
        assert!(
            pause_game_input(
                &mut active,
                &mut host,
                &AppSettings::default(),
                Instant::now()
            )
            .is_ok()
        );
        assert_eq!(host.releases, 2);
    }
}
