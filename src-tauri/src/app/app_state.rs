use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{error, fmt};

use parking_lot::RwLock;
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
        let mut current = self.inner.write();
        let mut next = current.clone();
        let value = update(&mut next);
        Self::install_next(&mut current, next);
        value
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
        let mut current = self.inner.write();
        if let Some(expected) = expected_revision
            && expected != current.settings_revision
        {
            return Err(SettingsCommitError::Conflict {
                expected,
                actual: current.settings_revision,
            });
        }

        let revision = current.settings_revision.checked_add(1).ok_or_else(|| {
            SettingsCommitError::Failed("settings revision exhausted".to_string())
        })?;
        let (settings, value) = update(&current).map_err(SettingsCommitError::Failed)?;
        save(&settings).map_err(SettingsCommitError::Failed)?;
        let mut next = current.clone();
        next.settings = settings;
        next.settings_revision = revision;
        Self::install_next(&mut current, next);
        Ok((revision, value))
    }

    fn install_next(current: &mut AppStateDto, mut next: AppStateDto) {
        next.state_epoch.clone_from(&current.state_epoch);
        next.state_revision = current.state_revision;
        if next == *current {
            return;
        }
        next.state_revision = current
            .state_revision
            .checked_add(1)
            .filter(|revision| *revision <= __max_state_revision)
            .unwrap_or_else(|| std::process::abort());
        *current = next;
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
