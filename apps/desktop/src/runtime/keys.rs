use super::*;

fn refresh_settings(state: &SharedState, keys: &mut FeatureKeys) {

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

}

pub(crate) fn cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {

    refresh_settings(state, keys);
    keys.settings.get_or_insert_with(|| Arc::new(AppSettings::default())).clone()

}

fn take_cached_settings(state: &SharedState, keys: &mut FeatureKeys) -> Arc<AppSettings> {

    refresh_settings(state, keys);
    keys.settings.take().unwrap_or_else(|| Arc::new(AppSettings::default()))

}

pub(crate) fn update_recorder_key(
    app: &AppHandle,
    session: &EngineSession,
    target_focused: bool,
    recorder: &mut GameplayRecorder,
    key: &mut RecorderKey,
    trace: &mut AutoParryTrace,
) {

    if key.sample_delete(key_down(0x2e), target_focused) {
        match session
            .require_current_target()
            .and_then(|_| trace.start_clip(session.process.pid, session.target_generation()))
        {

            Ok(true) => {
                let _ = app.emit(
                    "app://feature-notice",
                    FeatureNoticeDto {
                        label: "Diagnosis recording (60 seconds)".to_string(),
                        enabled: true,
                    },
                );
            }
            Err(error) => {
                let _ = app.emit("app://feature-notice", FeatureNoticeDto { label: error, enabled: false });
            }
            Ok(false) => {}

        }
    }
    let down = key_down(0x77);
    let pressed = down && !key.down;
    key.down = down;

    if !pressed || !target_focused {
        return;
    }

    if recorder.is_recording() {
        let _ = recorder.stop(Some(session));
    } else {
        if let Err(error) = recorder.start(session) {
            recorder.set_error(error);
        }
    }

    let _ = app.emit("app://recorder-state", recorder.state());

}

impl RecorderKey {
    pub(super) fn sample_delete(&mut self, down: bool, allowed: bool) -> bool {

        let pressed = self.delete_initialized && down && !self.delete_down;
        self.delete_initialized = true;
        self.delete_down = down;
        pressed && allowed

    }
}

mod feature_state;
mod player_mods;
mod toggle_delta;
mod universal_keys;
mod violence_district_keys;

use feature_state::update_feature_keys_inner;
pub(crate) use universal_keys::update_universal_keys;
pub(crate) use violence_district_keys::update_violence_district_keys;

pub(crate) fn update_feature_keys(
    app: &AppHandle,
    state: &SharedState,
    keys: &mut FeatureKeys,
) -> (CombatActivity, CombatGuards, bool, Arc<AppSettings>) {

    update_feature_keys_inner(app, state, keys, true)

}
