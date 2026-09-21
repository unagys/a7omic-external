use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;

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
    BladeBall,
    ViolenceDistrict,
    Hypershoot,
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

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppStateDto {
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
    pub menu_open: bool,
    pub error: Option<String>,
    pub settings: AppSettings,
    pub(crate) settings_revision: u64,
    pub streamproof: StreamproofStatus,
}

impl Default for AppStateDto {
    fn default() -> Self {
        Self {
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
            menu_open: false,
            error: None,
            settings: AppSettings::default(),
            settings_revision: 0,
            streamproof: StreamproofStatus::default(),
        }
    }
}

#[derive(Clone, Default)]
pub struct SharedState {
    inner: Arc<RwLock<AppStateDto>>,
    cancelled: Arc<AtomicBool>,
}

impl SharedState {
    pub fn with_settings(settings: AppSettings) -> Self {
        let state = AppStateDto {
            settings,
            ..Default::default()
        };
        Self {
            inner: Arc::new(RwLock::new(state)),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn snapshot(&self) -> AppStateDto {
        self.inner.read().clone()
    }

    pub fn read<T>(&self, read: impl FnOnce(&AppStateDto) -> T) -> T {
        read(&self.inner.read())
    }

    pub fn update<T>(&self, update: impl FnOnce(&mut AppStateDto) -> T) -> T {
        update(&mut self.inner.write())
    }

    pub(crate) fn replace_settings(&self, settings: AppSettings) -> u64 {
        self.update(|current| {
            current.settings = settings;
            current.settings_revision = current.settings_revision.wrapping_add(1).max(1);
            current.settings_revision
        })
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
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

        assert_eq!(state.replace_settings(AppSettings::default()), 1);
        assert_eq!(state.replace_settings(AppSettings::default()), 2);
        assert_eq!(state.snapshot().settings_revision, 2);
    }

    #[test]
    fn app_starts_with_the_menu_closed() {
        assert!(!AppStateDto::default().menu_open);
    }
}
