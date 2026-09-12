use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::games::game_runtime::GameCapabilities;

struct CleanupRuntime {
    fail: Arc<AtomicBool>,
    restores: Arc<AtomicUsize>,
}

impl GameRuntime for CleanupRuntime {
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
        self.restores.fetch_add(1, Ordering::Relaxed);
        if self.fail.load(Ordering::Acquire) {
            Err("runtime restore failed".into())
        } else {
            Ok(())
        }
    }
}

#[test]
fn incomplete_cleanup_keeps_the_runtime_and_does_not_reset_the_input_owner() {
    let restores = Arc::new(AtomicUsize::new(0));
    let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(CleanupRuntime {
        fail: Arc::new(AtomicBool::new(false)),
        restores: restores.clone(),
    }));
    let resets = Cell::new(0);

    for error in [
        "Input: key release pending",
        "Modifiers: rollback failed",
        "Overlay: clear failed",
    ] {
        assert_eq!(
            finish_cleanup(&mut active, vec![error.into()], || resets
                .set(resets.get() + 1)),
            Some(error.into()),
        );
        assert!(active.is_some());
        assert_eq!(restores.load(Ordering::Relaxed), 0);
        assert_eq!(resets.get(), 0);
    }

    assert!(finish_cleanup(&mut active, Vec::new(), || resets.set(resets.get() + 1)).is_none());
    assert!(active.is_none());
    assert_eq!(restores.load(Ordering::Relaxed), 1);
    assert_eq!(resets.get(), 1);
}

#[test]
fn runtime_restore_failure_does_not_reset_the_session_before_retry() {
    let fail = Arc::new(AtomicBool::new(true));
    let restores = Arc::new(AtomicUsize::new(0));
    let mut active: Option<Box<dyn GameRuntime>> = Some(Box::new(CleanupRuntime {
        fail: fail.clone(),
        restores: restores.clone(),
    }));
    let resets = Cell::new(0);

    assert_eq!(
        finish_cleanup(&mut active, Vec::new(), || resets.set(resets.get() + 1)),
        Some("Profile: runtime restore failed".into()),
    );
    assert!(active.is_some());
    assert_eq!(resets.get(), 0);

    fail.store(false, Ordering::Release);
    assert!(finish_cleanup(&mut active, Vec::new(), || resets.set(resets.get() + 1)).is_none());
    assert!(active.is_none());
    assert_eq!(restores.load(Ordering::Relaxed), 2);
    assert_eq!(resets.get(), 1);
}

#[test]
fn cleanup_reports_all_failed_stages_instead_of_only_the_first() {
    let mut active = None;
    let resets = Cell::new(0);
    assert_eq!(
        finish_cleanup(
            &mut active,
            vec![
                "Input: release failed".into(),
                "Home: rollback failed".into(),
                "Overlay: clear failed".into()
            ],
            || resets.set(resets.get() + 1),
        ),
        Some("Input: release failed | Home: rollback failed | Overlay: clear failed".into()),
    );
    assert_eq!(resets.get(), 0);
}

#[test]
fn cleanup_without_a_game_still_preserves_an_unreleased_session() {
    let mut active = None;
    let resets = Cell::new(0);
    assert_eq!(
        finish_cleanup(&mut active, vec!["Input: release pending".into()], || {
            resets.set(resets.get() + 1)
        }),
        Some("Input: release pending".into()),
    );
    assert_eq!(resets.get(), 0);
    assert!(finish_cleanup(&mut active, Vec::new(), || resets.set(resets.get() + 1)).is_none());
    assert_eq!(resets.get(), 1);
}

#[test]
fn failed_detach_keeps_target_identity_but_clears_the_old_action_note() {
    let state = SharedState::default();
    state.update(|current| {
        current.target_pid = Some(42);
        current.target_path = Some("client.exe".into());
        current.target_identity_verified = true;
        current.selected_game = Some(GameProfile::ViolenceDistrict);
        current.profile_note = Some("Actions: Submitted".into());
        set_cleanup_state(
            current,
            Some("Input: release pending".into()),
            ConnectionStatus::Searching,
        );
    });
    state.read(|current| {
        assert_eq!(current.connection, ConnectionStatus::Error);
        assert_eq!(current.target_pid, Some(42));
        assert_eq!(current.target_path.as_deref(), Some("client.exe"));
        assert!(current.target_identity_verified);
        assert!(current.selected_game.is_none());
        assert!(current.profile_note.is_none());
        assert_eq!(current.profile_status, ProfileStatus::Error);
        assert_eq!(
            current.profile_error.as_deref(),
            Some("Input: release pending")
        );
    });
}

#[test]
fn successful_detach_clears_identity_and_stale_profile_status() {
    for connection in [ConnectionStatus::Stopped, ConnectionStatus::Searching] {
        let state = SharedState::default();
        state.update(|current| {
            current.target_pid = Some(42);
            current.target_version = Some("old-version".into());
            current.target_path = Some("client.exe".into());
            current.target_identity_verified = true;
            current.target_universe_id = Some(100);
            current.target_place_id = Some(200);
            current.selected_game = Some(GameProfile::ViolenceDistrict);
            current.profile_note = Some("Actions: Submitted".into());
            current.profile_error = Some("old profile error".into());
            current.error = Some("old read error".into());
            set_cleanup_state(current, None, connection.clone());
        });
        state.read(|current| {
            assert_eq!(current.connection, connection);
            assert!(current.target_pid.is_none());
            assert!(current.target_version.is_none());
            assert!(current.target_path.is_none());
            assert!(!current.target_identity_verified);
            assert!(current.target_universe_id.is_none());
            assert!(current.target_place_id.is_none());
            assert!(current.selected_game.is_none());
            assert!(current.profile_note.is_none());
            assert!(current.profile_error.is_none());
            assert!(current.error.is_none());
            assert_eq!(current.profile_status, ProfileStatus::Idle);
        });
    }
}
