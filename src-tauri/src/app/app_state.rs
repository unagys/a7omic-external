use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{error, fmt};

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};

use crate::app::notifications::NotificationReceiptDto;
use crate::services::player_mods::PlayerModsStateDto;
use crate::settings::AppSettings;

const __max_state_revision: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionStatus {
    #[default]
    Searching,
    Attached,
    Error,
    Stopped,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameProfile {
    Universal,
    Hypershot,
    ViolenceDistrict,
}

impl GameProfile {
    pub(crate) fn uses_universal_runtime(self) -> bool {
        matches!(self, Self::Universal | Self::Hypershot)
    }

    pub(crate) fn uses_hypershot_adapter(self) -> bool {
        self == Self::Hypershot
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileStatus {
    #[default]
    Idle,
    Switching,
    Active,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AffinityStatus {
    pub requested: bool,
    pub applied: bool,
    pub affinity: u32,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StreamproofStatus {
    pub menu: AffinityStatus,
    pub notifications: AffinityStatus,
    pub overlay: AffinityStatus,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupStatus {
    #[default]
    Idle,
    Pending,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CleanupReceiptDto {
    pub sequence: u64,
    pub reason: String,
    pub status: CleanupStatus,
    pub pending: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppStateDto {
    pub state_epoch: String,
    pub state_revision: u64,
    pub connection: ConnectionStatus,
    pub target_pid: Option<u32>,
    pub target_generation: Option<String>,
    pub target_version: Option<String>,
    pub target_path: Option<String>,
    pub target_identity_verified: bool,
    pub target_universe_id: Option<u64>,
    pub target_place_id: Option<u64>,
    pub selected_game: Option<GameProfile>,
    pub profile_status: ProfileStatus,
    pub profile_error: Option<String>,
    pub profile_note: Option<String>,
    pub panic_stopped: bool,
    pub cleanup_receipt: CleanupReceiptDto,
    pub menu_open: bool,
    pub error: Option<String>,
    pub notification_receipt: NotificationReceiptDto,
    pub player_mods_state: PlayerModsStateDto,
    pub settings: AppSettings,
    pub(crate) settings_revision: u64,
    pub streamproof: StreamproofStatus,
}

impl Default for AppStateDto {
    fn default() -> Self {
        Self {
            state_epoch: uuid::Uuid::new_v4().to_string(),
            state_revision: 0,
            connection: ConnectionStatus::Searching,
            target_pid: None,
            target_generation: None,
            target_version: None,
            target_path: None,
            target_identity_verified: false,
            target_universe_id: None,
            target_place_id: None,
            selected_game: None,
            profile_status: ProfileStatus::Idle,
            profile_error: None,
            profile_note: None,
            panic_stopped: false,
            cleanup_receipt: CleanupReceiptDto::default(),
            menu_open: false,
            error: None,
            notification_receipt: NotificationReceiptDto::default(),
            player_mods_state: PlayerModsStateDto::default(),
            settings: AppSettings::default(),
            settings_revision: 0,
            streamproof: StreamproofStatus::default(),
        }
    }
}

#[derive(Clone)]
pub struct SharedState {
    inner: Arc<RwLock<AppStateDto>>,
    settings_commit: Arc<Mutex<()>>,
    cancelled: Arc<AtomicBool>,
    input_captured: Arc<AtomicBool>,
    game_input_captured: Arc<AtomicBool>,
}

impl Default for SharedState {
    fn default() -> Self {
        Self::with_settings(AppSettings::default())
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum SettingsCommitError {
    Conflict { expected: u64, actual: u64 },
    Failed(String),
}

impl fmt::Display for SettingsCommitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict { expected, actual } => write!(
                formatter,
                "settings revision conflict: expected {expected}, current {actual}"
            ),
            Self::Failed(error) => formatter.write_str(error),
        }
    }
}

impl error::Error for SettingsCommitError {}

impl SharedState {
    pub fn with_settings(settings: AppSettings) -> Self {
        let state = AppStateDto {
            settings,
            ..Default::default()
        };
        Self {
            inner: Arc::new(RwLock::new(state)),
            settings_commit: Arc::new(Mutex::new(())),
            cancelled: Arc::new(AtomicBool::new(false)),
            input_captured: Arc::new(AtomicBool::new(false)),
            game_input_captured: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn snapshot(&self) -> AppStateDto {
        self.inner.read().clone()
    }

    pub fn read<T>(&self, read: impl FnOnce(&AppStateDto) -> T) -> T {
        read(&self.inner.read())
    }

    pub fn update<T>(&self, update: impl FnOnce(&mut AppStateDto) -> T) -> T {
        // settings writers must use commit_settings for transaction ordering.
        let mut current = self.inner.write();
        let mut next = current.clone();
        let value = update(&mut next);
        Self::install_next(&mut current, next);
        value
    }

    pub(crate) fn set_connection(
        &self,
        connection: ConnectionStatus,
        error: Option<String>,
    ) -> bool {
        let mut current = self.inner.write();
        if current.connection == connection && current.error == error {
            return false;
        }
        current.connection = connection;
        current.error = error;
        Self::bump_revision(&mut current);
        true
    }

    pub(crate) fn set_player_mods(&self, receipt: &PlayerModsStateDto) -> bool {
        let mut comparable = receipt.clone();
        let mut current = self.inner.write();
        comparable.updated_at_ms = current.player_mods_state.updated_at_ms;
        if current.player_mods_state == comparable {
            return false;
        }
        current.player_mods_state.clone_from(receipt);
        Self::bump_revision(&mut current);
        true
    }

    pub(crate) fn commit_settings<T>(
        &self,
        expected_revision: Option<u64>,
        update: impl FnOnce(&AppStateDto) -> Result<(AppSettings, T), String>,
    ) -> Result<(u64, T), SettingsCommitError> {
        self.commit_settings_with(expected_revision, update, AppSettings::save)
    }

    pub(crate) fn commit_settings_with<T>(
        &self,
        expected_revision: Option<u64>,
        update: impl FnOnce(&AppStateDto) -> Result<(AppSettings, T), String>,
        save: impl FnOnce(&AppSettings) -> Result<(), String>,
    ) -> Result<(u64, T), SettingsCommitError> {
        // serialize settings writers without blocking runtime state during persistence.
        let _commit = self.settings_commit.lock();
        let admitted = self.snapshot();
        if let Some(expected) = expected_revision
            && expected != admitted.settings_revision
        {
            return Err(SettingsCommitError::Conflict {
                expected,
                actual: admitted.settings_revision,
            });
        }

        let revision = admitted.settings_revision.checked_add(1).ok_or_else(|| {
            SettingsCommitError::Failed("settings revision exhausted".to_string())
        })?;
        // context checks apply at admission; saving must succeed before publication.
        let (settings, value) = update(&admitted).map_err(SettingsCommitError::Failed)?;
        save(&settings).map_err(SettingsCommitError::Failed)?;
        let mut current = self.inner.write();
        let previous = std::mem::replace(&mut current.settings, settings);
        current.settings_revision = revision;
        Self::bump_revision(&mut current);
        drop(current);
        drop(previous);
        Ok((revision, value))
    }

    fn install_next(current: &mut AppStateDto, mut next: AppStateDto) {
        next.state_epoch.clone_from(&current.state_epoch);
        next.state_revision = current.state_revision;
        if next == *current {
            return;
        }
        Self::bump_revision(&mut next);
        *current = next;
    }

    fn bump_revision(current: &mut AppStateDto) {
        current.state_revision = current
            .state_revision
            .checked_add(1)
            .filter(|revision| *revision <= __max_state_revision)
            .unwrap_or_else(|| std::process::abort());
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub(crate) fn set_input_captured(&self, captured: bool) {
        self.input_captured.store(captured, Ordering::Release);
    }

    pub(crate) fn input_captured(&self) -> bool {
        self.input_captured.load(Ordering::Acquire)
    }

    pub(crate) fn set_game_input_captured(&self, captured: bool) {
        self.game_input_captured.store(captured, Ordering::Release);
    }

    pub(crate) fn game_input_captured(&self) -> bool {
        self.game_input_captured.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn settings_save_releases_runtime_state_and_preserves_concurrent_context() {
        for fail_save in [false, true] {
            let state = SharedState::default();
            let before = state.snapshot();
            let worker = state.clone();
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let commit = thread::spawn(move || {
                worker.commit_settings_with(
                    Some(0),
                    |current| {
                        let mut settings = current.settings.clone();
                        settings.application.preferences.behavior.fast_loading = false;
                        Ok((settings, ()))
                    },
                    |_| {
                        entered_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                        if fail_save {
                            Err("injected save failure".to_string())
                        } else {
                            Ok(())
                        }
                    },
                )
            });
            let entered = entered_rx.recv_timeout(Duration::from_secs(5));
            let runtime = state.clone();
            let (updated_tx, updated_rx) = mpsc::channel();
            let update = thread::spawn(move || {
                let observed = runtime.read(|current| {
                    (
                        current.settings_revision,
                        current
                            .settings
                            .application
                            .preferences
                            .behavior
                            .fast_loading,
                    )
                });
                runtime.update(|current| {
                    current.target_generation = Some("new target".to_string());
                    current.selected_game = Some(GameProfile::Hypershot);
                    current.panic_stopped = true;
                    current.error = Some("runtime changed".to_string());
                });
                updated_tx.send(observed).unwrap();
            });
            let updated = updated_rx.recv_timeout(Duration::from_secs(5));
            // release before assertions so a lock regression cannot strand the worker.
            let _ = release_tx.send(());
            let result = commit.join().unwrap();
            update.join().unwrap();

            assert!(entered.is_ok());
            assert_eq!(updated.unwrap(), (0, true));
            let after = state.snapshot();
            assert_eq!(after.target_generation.as_deref(), Some("new target"));
            assert_eq!(after.selected_game, Some(GameProfile::Hypershot));
            assert!(after.panic_stopped);
            assert_eq!(after.error.as_deref(), Some("runtime changed"));
            assert_eq!(after.state_epoch, before.state_epoch);
            if fail_save {
                assert_eq!(
                    result,
                    Err(SettingsCommitError::Failed(
                        "injected save failure".to_string()
                    ))
                );
                assert_eq!(after.settings, before.settings);
                assert_eq!(after.settings_revision, 0);
                assert_eq!(after.state_revision, 1);
            } else {
                assert_eq!(result, Ok((1, ())));
                assert!(!after.settings.application.preferences.behavior.fast_loading);
                assert_eq!(after.settings_revision, 1);
                assert_eq!(after.state_revision, 2);
            }
        }
    }

    #[test]
    fn settings_commits_serialize_patches_and_check_revision_after_admission() {
        for expected in [None, Some(0)] {
            let state = SharedState::default();
            let worker = state.clone();
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let saved = Arc::new(Mutex::new(Vec::new()));
            let first_saved = saved.clone();
            let first = thread::spawn(move || {
                worker.commit_settings_with(
                    Some(0),
                    |current| {
                        let mut settings = current.settings.clone();
                        settings.application.preferences.behavior.fast_loading = false;
                        Ok((settings, ()))
                    },
                    |settings| {
                        first_saved.lock().push(settings.clone());
                        entered_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                        Ok(())
                    },
                )
            });
            let entered = entered_rx.recv_timeout(Duration::from_secs(5));
            let worker = state.clone();
            let second_saved = saved.clone();
            let (started_tx, started_rx) = mpsc::channel();
            let second = thread::spawn(move || {
                started_tx.send(()).unwrap();
                worker.commit_settings_with(
                    expected,
                    |current| {
                        let mut settings = current.settings.clone();
                        settings.application.preferences.behavior.start_minimized = true;
                        Ok((settings, current.settings_revision))
                    },
                    |settings| {
                        second_saved.lock().push(settings.clone());
                        Ok(())
                    },
                )
            });
            let started = started_rx.recv_timeout(Duration::from_secs(5));
            let _ = release_tx.send(());
            let first_result = first.join().unwrap();
            let second_result = second.join().unwrap();

            assert!(entered.is_ok());
            assert!(started.is_ok());
            assert_eq!(first_result, Ok((1, ())));
            let saved = saved.lock();
            let after = state.snapshot();
            assert!(!after.settings.application.preferences.behavior.fast_loading);
            if expected.is_some() {
                assert_eq!(
                    second_result,
                    Err(SettingsCommitError::Conflict {
                        expected: 0,
                        actual: 1
                    })
                );
                assert_eq!(saved.len(), 1);
                assert_eq!(after.settings_revision, 1);
            } else {
                assert_eq!(second_result, Ok((2, 1)));
                assert_eq!(saved.len(), 2);
                assert!(!saved[1].application.preferences.behavior.fast_loading);
                assert!(saved[1].application.preferences.behavior.start_minimized);
                assert_eq!(after.settings, saved[1]);
                assert_eq!(after.settings_revision, 2);
            }
        }
    }

    #[test]
    fn invalid_settings_transactions_do_not_save() {
        let state = SharedState::default();
        let failed: Result<(u64, ()), _> = state.commit_settings_with(
            None,
            |_| Err("invalid patch".to_string()),
            |_| panic!("invalid patch must not save"),
        );
        assert_eq!(
            failed,
            Err(SettingsCommitError::Failed("invalid patch".to_string()))
        );
        assert_eq!(state.snapshot().settings_revision, 0);
        state.inner.write().settings_revision = u64::MAX;
        let exhausted: Result<(u64, ()), _> = state.commit_settings_with(
            None,
            |_| panic!("exhausted revision must not update"),
            |_| panic!("exhausted revision must not save"),
        );
        assert_eq!(
            exhausted,
            Err(SettingsCommitError::Failed(
                "settings revision exhausted".to_string()
            ))
        );
    }

    #[test]
    fn runtime_receipts_preserve_revision_and_unrelated_state() {
        let state = SharedState::default();
        let initial = state.snapshot();

        assert!(state.set_connection(ConnectionStatus::Attached, None));
        assert!(!state.set_connection(ConnectionStatus::Attached, None));
        assert_eq!(state.snapshot().state_revision, 1);
        assert!(state.set_connection(ConnectionStatus::Error, Some("render failed".to_string())));
        assert!(!state.set_connection(ConnectionStatus::Error, Some("render failed".to_string())));
        assert!(state.set_connection(ConnectionStatus::Attached, None));
        let receipt = PlayerModsStateDto {
            foreground: true,
            updated_at_ms: 10,
            ..Default::default()
        };
        assert!(state.set_player_mods(&receipt));
        assert!(!state.set_player_mods(&PlayerModsStateDto {
            updated_at_ms: 20,
            ..receipt
        }));
        let after = state.snapshot();
        assert_eq!(after.state_revision, 4);
        assert_eq!(after.settings_revision, initial.settings_revision);
        assert_eq!(after.settings, initial.settings);
        assert_eq!(after.state_epoch, initial.state_epoch);
        assert_eq!(after.player_mods_state.updated_at_ms, 10);
        assert_eq!(after.error, None);
    }

    #[test]
    #[ignore = "manual cpu timing"]
    fn native_runtime_receipt_cpu_timing() {
        use std::hint::black_box;
        use std::time::Instant;

        let state = SharedState::default();
        state.set_connection(ConnectionStatus::Attached, None);
        let receipt = PlayerModsStateDto::default();
        for mode in ["connection", "player_mods"] {
            let mut times = Vec::with_capacity(512);
            for batch in 0..528 {
                let start = Instant::now();
                for _ in 0..128 {
                    black_box(if mode == "connection" {
                        state.set_connection(ConnectionStatus::Attached, None)
                    } else {
                        state.set_player_mods(black_box(&receipt))
                    });
                }
                if batch >= 16 {
                    times.push(start.elapsed().as_nanos() / 128);
                }
            }
            times.sort_unstable();
            eprintln!(
                "native_runtime_receipt mode={mode} iterations=65536 p50_ns={} p95_ns={}",
                times[255], times[486]
            );
        }
    }

    #[test]
    fn cancellation_is_shared() {
        let state = SharedState::default();
        let worker = state.clone();

        assert!(!worker.is_cancelled());
        state.cancel();
        assert!(worker.is_cancelled());
    }

    #[test]
    fn startup_has_no_implicit_game_profile() {
        let state = AppStateDto::default();

        assert_eq!(state.selected_game, None);
        assert_eq!(state.profile_status, ProfileStatus::Idle);
    }

    #[test]
    fn settings_revision_increments_monotonically() {
        let state = SharedState::default();

        let first = state
            .commit_settings_with(None, |_| Ok((AppSettings::default(), ())), |_| Ok(()))
            .unwrap();
        let second = state
            .commit_settings_with(None, |_| Ok((AppSettings::default(), ())), |_| Ok(()))
            .unwrap();

        assert_eq!(first.0, 1);
        assert_eq!(second.0, 2);
        assert_eq!(state.snapshot().settings_revision, 2);
        assert_eq!(state.snapshot().state_revision, 2);
    }

    #[test]
    fn failed_settings_commit_keeps_settings_and_revision_unchanged() {
        let state = SharedState::with_settings(AppSettings::default());
        let before = state.snapshot();
        let result = state.commit_settings_with(
            Some(before.settings_revision),
            |current| {
                let mut candidate = current.settings.clone();
                candidate.application.preferences.behavior.fast_loading =
                    !candidate.application.preferences.behavior.fast_loading;
                Ok((candidate, ()))
            },
            |_| Err("injected save failure".to_string()),
        );

        assert!(matches!(
            result,
            Err(SettingsCommitError::Failed(error)) if error == "injected save failure"
        ));
        let after = state.snapshot();
        assert_eq!(after.settings, before.settings);
        assert_eq!(after.settings_revision, before.settings_revision);
    }

    #[test]
    fn app_starts_with_the_menu_closed() {
        let state = SharedState::default();

        assert!(!state.snapshot().menu_open);
        assert_eq!(state.snapshot().state_revision, 0);
        state.update(|current| current.menu_open = false);
        assert_eq!(state.snapshot().state_revision, 0);
        state.update(|current| current.menu_open = true);
        assert_eq!(state.snapshot().state_revision, 1);
    }
}
