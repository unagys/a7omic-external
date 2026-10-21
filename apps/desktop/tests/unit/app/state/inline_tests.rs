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

#[test]
fn settings_edits_compose_while_the_previous_save_is_blocked() {

    use std::sync::mpsc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (saved_tx, saved_rx) = mpsc::channel();
    let block_first = AtomicBool::new(true);
    let state = SharedState::with_test_saver(AppSettings::default(), move |settings| {

        if block_first.swap(false, Ordering::AcqRel) {

            started_tx.send(()).map_err(|error| error.to_string())?;
            release_rx.recv_timeout(Duration::from_secs(2)).map_err(|error| error.to_string())?;

        }
        saved_tx
            .send((settings.auto_parry.enabled, settings.triggerbot.enabled))
            .map_err(|error| error.to_string())

    });

    let (_, first) = state
        .edit_settings(|settings, _, _| {

            settings.auto_parry.enabled = true;
            Ok(())

        })
        .unwrap();
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();

    let (_, second) = state
        .edit_settings(|settings, _, _| {

            settings.triggerbot.enabled = true;
            Ok(())

        })
        .unwrap();
    assert_eq!(second, first + 1);
    assert!(state.read(|current| current.settings.auto_parry.enabled && current.settings.triggerbot.enabled));

    release_tx.send(()).unwrap();
    state.wait_settings_saved(second).unwrap();
    let latest = saved_rx.try_iter().last().unwrap();
    assert_eq!(latest, (true, true));

}

#[test]
fn settings_save_waits_for_a_transient_failure_to_recover() {

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let attempts = Arc::new(AtomicUsize::new(0));
    let save_attempts = attempts.clone();
    let state = SharedState::with_test_saver(AppSettings::default(), move |_| {

        if save_attempts.fetch_add(1, Ordering::AcqRel) == 0 {
            return Err("temporary failure".to_string());
        }
        Ok(())

    });
    let (_, revision) = state
        .edit_settings(|settings, _, _| {

            settings.auto_parry.enabled = true;
            Ok(())

        })
        .unwrap();

    state.wait_settings_saved(revision).unwrap();
    assert_eq!(attempts.load(Ordering::Acquire), 2);
    assert!(state.read(|current| current.error.is_none()));
    assert!(!state.take_settings_save_status());

}
