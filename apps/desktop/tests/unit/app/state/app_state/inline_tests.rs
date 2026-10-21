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
                (current.settings_revision, current.settings.application.preferences.behavior.fast_loading)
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
    let receipt = PlayerModsStateDto { foreground: true, updated_at_ms: 10, ..Default::default() };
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

    let first = state.commit_settings_with(None, |_| Ok((AppSettings::default(), ())), |_| Ok(())).unwrap();
    let second = state.commit_settings_with(None, |_| Ok((AppSettings::default(), ())), |_| Ok(())).unwrap();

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
