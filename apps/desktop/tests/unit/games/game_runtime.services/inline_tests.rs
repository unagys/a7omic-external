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

        Err(ProcessError::PartialTransfer { address, actual: 0, expected: 1 })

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
    let mut active: Option<Box<dyn GameRuntime>> =
        Some(Box::new(FailingRuntime { dropped: dropped.clone(), fail_cleanup: fail_cleanup.clone() }));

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
    let mut host = FakeHost { process: FakeProcess, releases: 0, fail_release: false };

    update_game_modifiers(&mut active, &mut host, &AppSettings::default(), true, Instant::now()).unwrap();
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
            let mut host = FakeHost { process: FakeProcess, releases: 0, fail_release };
            let result = pause_game_input(&mut active, &mut host, &AppSettings::default(), Instant::now());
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
    let mut host = FakeHost { process: FakeProcess, releases: 0, fail_release: true };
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
