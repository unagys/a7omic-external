use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::RwLock;

use super::persistence::SettingsPersistence;
use super::{AppStateDto, GameProfile};
use crate::settings::AppSettings;

#[derive(Clone)]
pub struct SharedState {
    inner: Arc<RwLock<AppStateDto>>,
    cancelled: Arc<AtomicBool>,
    persistence: Arc<SettingsPersistence>,
}

impl Default for SharedState {
    fn default() -> Self {

        Self::with_settings(AppSettings::default())

    }
}

impl SharedState {
    pub fn with_settings(settings: AppSettings) -> Self {

        Self::with_saver(settings, AppSettings::save)

    }

    fn with_saver(settings: AppSettings, save: impl Fn(&AppSettings) -> Result<(), String> + Send + 'static) -> Self {

        let state = AppStateDto { settings, ..Default::default() };
        let inner = Arc::new(RwLock::new(state));

        Self {
            persistence: Arc::new(SettingsPersistence::new(Arc::downgrade(&inner), save)),
            inner,
            cancelled: Arc::new(AtomicBool::new(false)),
        }

    }

    #[cfg(test)]
    pub(crate) fn with_test_saver(
        settings: AppSettings,
        save: impl Fn(&AppSettings) -> Result<(), String> + Send + 'static,
    ) -> Self {

        Self::with_saver(settings, save)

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

    #[cfg(test)]
    pub(crate) fn replace_settings(&self, settings: AppSettings) -> u64 {

        self.update(|current| {

            current.settings = settings;
            current.settings_revision = current.settings_revision.wrapping_add(1).max(1);
            current.settings_revision

        })

    }

    pub(crate) fn edit_settings<T>(
        &self,
        edit: impl FnOnce(&mut AppSettings, Option<GameProfile>, u64) -> Result<T, String>,
    ) -> Result<(T, u64), String> {

        let mut current = self.inner.write();
        let mut settings = current.settings.clone();
        let value = edit(&mut settings, current.selected_game, current.settings_revision)?;

        current.settings = settings.clone();
        current.settings_revision = current.settings_revision.wrapping_add(1).max(1);
        current.state_revision = current.state_revision.saturating_add(1);
        let revision = current.settings_revision;

        drop(current);
        self.persistence.publish(revision, settings);

        Ok((value, revision))

    }

    pub(crate) fn wait_settings_saved(&self, revision: u64) -> Result<(), String> {

        self.persistence.wait(revision)

    }

    pub(crate) fn take_settings_save_status(&self) -> bool {

        self.persistence.take_status_change()

    }

    pub fn cancel(&self) {

        self.cancelled.store(true, Ordering::Release);

    }

    pub fn is_cancelled(&self) -> bool {

        self.cancelled.load(Ordering::Acquire)

    }
}
