use super::*;

pub(crate) fn cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {
    if let Some((revision, settings)) = state.read(|current| {
        (keys.settings_revision != Some(current.settings_revision)).then(|| {
            (
                current.settings_revision,
                Arc::new(current.settings.clone()),
            )
        })
    }) {
        keys.settings_revision = Some(revision);
        keys.settings = Some(settings);
    }
    keys.settings
        .get_or_insert_with(|| Arc::new(AppSettings::default()))
        .clone()
}

fn take_cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {
    drop(cached_settings(state, keys));
    keys.settings
        .take()
        .unwrap_or_else(|| Arc::new(AppSettings::default()))
}

#[path = "universal_keys.rs"]
mod universal_keys;
pub(crate) use universal_keys::update_universal_keys;
