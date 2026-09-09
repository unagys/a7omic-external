use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::games::game_runtime::{GameCapabilities, GameModifierHost};
use crate::process::{ProcessError, ProcessIo, ProcessMemory, ProcessWrite};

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
    fn process(&self) -> &dyn ProcessMemory {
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

struct FailingRuntime {
    updates: Arc<AtomicUsize>,
    observations: Arc<AtomicUsize>,
    restores: Arc<AtomicUsize>,
    fail_update: bool,
    fail_observe: bool,
    fail_restore: bool,
}

impl GameRuntime for FailingRuntime {
    fn profile(&self) -> GameProfile {
        crate::games::list_profiles()[0].profile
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
        if self.fail_update {
            Err("modifier update failed".to_string())
        } else {
            Ok(())
        }
    }

    fn observe_world(
        &mut self,
        _host: &mut dyn GameModifierHost,
        _now: Instant,
    ) -> Result<Option<Vec<crate::services::world::WorldEntityObservation>>, String> {
        self.observations.fetch_add(1, Ordering::Relaxed);
        if self.fail_observe {
            Err("world observation failed".to_string())
        } else {
            Ok(None)
        }
    }

    fn restore_modifiers(&mut self, _host: &mut dyn GameModifierHost) -> Result<(), String> {
        self.restores.fetch_add(1, Ordering::Relaxed);
        if self.fail_restore {
            Err("modifier restore failed".to_string())
        } else {
            Ok(())
        }
    }
}

fn failing_runtime(
    fail_update: bool,
    fail_observe: bool,
    fail_restore: bool,
) -> (
    Option<Box<dyn GameRuntime>>,
    Arc<AtomicUsize>,
    Arc<AtomicUsize>,
    Arc<AtomicUsize>,
) {
    let updates = Arc::new(AtomicUsize::new(0));
    let observations = Arc::new(AtomicUsize::new(0));
    let restores = Arc::new(AtomicUsize::new(0));
    let runtime = FailingRuntime {
        updates: updates.clone(),
        observations: observations.clone(),
        restores: restores.clone(),
        fail_update,
        fail_observe,
        fail_restore,
    };
    (Some(Box::new(runtime)), updates, observations, restores)
}

#[test]
fn open_menu_restores_game_modifiers_before_focus_arrives() {
    let (mut active_game, updates, _, restores) = failing_runtime(false, false, false);
    let mut host = FakeHost {
        process: FakeProcess,
    };

    update_runtime_modifiers(
        &mut active_game,
        &mut host,
        &AppSettings::default(),
        true,
        Instant::now(),
    )
    .unwrap();

    assert_eq!(updates.load(Ordering::Relaxed), 0);
    assert_eq!(restores.load(Ordering::Relaxed), 1);
    assert!(active_game.is_some());
}

#[test]
fn open_menu_restore_failure_retains_the_runtime_for_cleanup() {
    let (mut active_game, updates, _, restores) = failing_runtime(false, false, true);
    let mut host = FakeHost {
        process: FakeProcess,
    };

    let error = update_runtime_modifiers(
        &mut active_game,
        &mut host,
        &AppSettings::default(),
        true,
        Instant::now(),
    )
    .unwrap_err();

    assert_eq!(error, "modifier restore failed");
    assert_eq!(updates.load(Ordering::Relaxed), 0);
    assert_eq!(restores.load(Ordering::Relaxed), 1);
    assert!(active_game.is_some());
}

#[test]
fn modifier_update_error_deactivates_before_another_write() {
    let (mut active_game, updates, _, restores) = failing_runtime(true, false, false);
    let mut host = FakeHost {
        process: FakeProcess,
    };

    let error = update_runtime_modifiers(
        &mut active_game,
        &mut host,
        &AppSettings::default(),
        false,
        Instant::now(),
    )
    .unwrap_err();
    assert!(active_game.is_some());
    assert_eq!(restores.load(Ordering::Relaxed), 0);
    crate::games::game_runtime::restore_game_modifiers(&mut active_game, &mut host).unwrap();
    crate::games::game_runtime::deactivate(&mut active_game).unwrap();
    update_runtime_modifiers(
        &mut active_game,
        &mut host,
        &AppSettings::default(),
        false,
        Instant::now(),
    )
    .unwrap();

    assert_eq!(error, "modifier update failed");
    assert_eq!(updates.load(Ordering::Relaxed), 1);
    assert_eq!(restores.load(Ordering::Relaxed), 1);
    assert!(active_game.is_none());
}

#[test]
fn world_observation_error_retains_the_runtime_for_cleanup() {
    let (mut active_game, _, observations, restores) = failing_runtime(false, true, false);
    let mut host = FakeHost {
        process: FakeProcess,
    };
    let result = active_game
        .as_mut()
        .unwrap()
        .observe_world(&mut host, Instant::now())
        .map(|_| ());

    let error = finish_runtime_step(&mut active_game, result).unwrap_err();

    assert_eq!(error, "world observation failed");
    assert_eq!(observations.load(Ordering::Relaxed), 1);
    assert_eq!(restores.load(Ordering::Relaxed), 0);
    assert!(active_game.is_some());
}
