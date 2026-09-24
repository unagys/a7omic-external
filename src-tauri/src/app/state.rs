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
    pub panic_stopped: bool,
    pub menu_open: bool,
    pub error: Option<String>,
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
            panic_stopped: false,
            menu_open: false,
            error: None,
            settings: AppSettings::default(),
            settings_revision: 0,
            streamproof: StreamproofStatus::default(),
        }
    }
}

impl AppStateDto {
    pub(crate) fn confirm_panic_stop(&mut self, was_active: bool) -> bool {

        if !was_active
            || self.connection != ConnectionStatus::Stopped
            || self.profile_status != ProfileStatus::Idle
            || self.selected_game.is_some()
        {
            return false;
        }
        self.panic_stopped = true;
        true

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
        let mut current = self.inner.write();

        current.state_revision = current.state_revision.saturating_add(1);
        update(&mut current)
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

    #[test]
    fn panic_receipt_requires_completed_cleanup_of_an_active_session() {
        let mut state = AppStateDto::default();

        assert!(!state.confirm_panic_stop(false));
        assert!(!state.panic_stopped);

        state.connection = ConnectionStatus::Stopped;
        state.profile_status = ProfileStatus::Error;
        assert!(!state.confirm_panic_stop(true));
        assert!(!state.panic_stopped);

        state.profile_status = ProfileStatus::Idle;
        state.selected_game = Some(GameProfile::Universal);
        assert!(!state.confirm_panic_stop(true));
        assert!(!state.panic_stopped);

        state.selected_game = None;
        assert!(state.confirm_panic_stop(true));
        assert!(state.panic_stopped);
        assert_eq!(serde_json::to_value(&state).unwrap()["panic_stopped"], true);
    }

    #[test]
    fn hotkey_events_have_distinct_state_revisions() {
        let state = SharedState::default();
        let initial = serde_json::to_value(state.snapshot()).unwrap();
        let mut settings = state.snapshot().settings;

        settings.auto_parry.enabled = !settings.auto_parry.enabled;
        state.replace_settings(settings);
        let toggled = serde_json::to_value(state.snapshot()).unwrap();

        assert_ne!(initial["state_revision"], toggled["state_revision"]);
        assert_eq!(initial["state_epoch"], toggled["state_epoch"]);
        assert!(
            toggled["state_epoch"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
        );
        state.update(|current| current.menu_open = true);
        let opened = serde_json::to_value(state.snapshot()).unwrap();

        assert_ne!(toggled["state_revision"], opened["state_revision"]);
        assert_eq!(toggled["settings_revision"], opened["settings_revision"]);
    }

    #[test]
    fn separate_state_instances_have_distinct_epochs() {
        let first = serde_json::to_value(SharedState::default().snapshot()).unwrap();
        let second = serde_json::to_value(SharedState::default().snapshot()).unwrap();

        assert_ne!(first["state_epoch"], second["state_epoch"]);
    }
}
