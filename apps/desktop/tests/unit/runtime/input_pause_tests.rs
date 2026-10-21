use super::*;

#[test]
fn an_available_window_does_not_pause_healthy_input() {

    let mut pause = InputPause::default();
    assert!(pause.update(true, || panic!("healthy input must not be released")));

}

#[test]
fn unavailable_input_is_released_without_requiring_a_new_control_frame() {

    let mut pause = InputPause::default();
    let mut releases = 0;
    for _ in 0..3 {
        assert!(!pause.update(false, || {
            releases += 1;
            Ok(())
        }));
    }
    assert_eq!(releases, 3);
    assert!(pause.update(true, || panic!("already released")));

}

#[test]
fn returning_focus_does_not_bypass_failed_release_or_fire_during_recovery() {

    let mut pause = InputPause::default();
    assert!(!pause.update(false, || Err("key release failed".into())));
    for _ in 0..2 {
        assert!(!pause.update(true, || Err("key release failed".into())));
    }
    assert!(
        !pause.update(true, || Ok(())),
        "recovery is not an input dispatch pass"
    );
    assert!(pause.update(true, || panic!("recovery already completed")));

}

#[test]
fn identical_pause_errors_do_not_republish_or_reformat_status() {

    let state = SharedState::default();
    let mut pause = InputPause::default();
    assert!(!pause.update(false, || Err("release pending".into())));
    assert!(pause.publish(&state));
    let revision = state.read(|current| current.state_revision);
    let message = pause.message.as_ref().unwrap().as_ptr();
    for _ in 0..16 {

        assert!(!pause.update(false, || Err("release pending".into())));
        assert!(!pause.publish(&state));
        assert_eq!(pause.message.as_ref().unwrap().as_ptr(), message);

    }
    assert_eq!(state.read(|current| current.state_revision), revision);
    state.read(|current| {

        assert_eq!(current.profile_status, ProfileStatus::Error);
        assert_eq!(
            current.profile_error.as_deref(),
            Some("Input pause: release pending")
        );

    });

}

#[test]
fn recovery_only_clears_the_pause_error_that_it_published() {

    for other_error in [false, true] {

        let state = SharedState::default();
        state.update(|current| {

            current.selected_game = Some(crate::state::GameProfile::ViolenceDistrict);
            current.profile_status = ProfileStatus::Active;

        });
        let mut pause = InputPause::default();
        assert!(!pause.update(false, || Err("release pending".into())));
        assert!(pause.publish(&state));
        if other_error {
            state.update(|current| current.profile_error = Some("world read failed".into()));
        }
        assert!(!pause.update(true, || Ok(())));
        assert_eq!(pause.publish(&state), !other_error);
        state.read(|current| {

            assert_eq!(
                current.profile_error.as_deref(),
                other_error.then_some("world read failed")
            );
            assert_eq!(
                current.profile_status,
                if other_error {
                    ProfileStatus::Error
                } else {
                    ProfileStatus::Active
                }
            );

        });
        assert!(!pause.publish(&state));

    }

}

#[test]
fn pause_recovery_without_a_selected_profile_does_not_claim_an_active_game() {

    let state = SharedState::default();
    let mut pause = InputPause::default();
    assert!(!pause.update(false, || Err("release pending".into())));
    assert!(pause.publish(&state));
    assert!(!pause.update(true, || Ok(())));
    assert!(pause.publish(&state));
    state.read(|current| assert_eq!(current.profile_status, ProfileStatus::Idle));

}

#[test]
fn pause_recovery_preserves_errors_from_before_or_during_the_pause() {

    for reported_during_pause in [false, true] {

        let state = SharedState::default();
        let mut pause = InputPause::default();
        if !reported_during_pause {
            state.update(|current| {

                current.profile_status = ProfileStatus::Error;
                current.profile_error = Some("world read failed".into());

            });
        }
        assert!(!pause.update(false, || Err("release pending".into())));
        assert!(pause.publish(&state));
        if reported_during_pause {

            state.update(|current| current.profile_error = Some("world read failed".into()));
            assert!(pause.publish(&state));

        }
        assert!(!pause.update(true, || Err("release still pending".into())));
        assert!(pause.publish(&state));
        assert!(!pause.update(true, || Ok(())));
        assert!(pause.publish(&state));
        state.read(|current| {

            assert_eq!(current.profile_status, ProfileStatus::Error);
            assert_eq!(current.profile_error.as_deref(), Some("world read failed"));

        });

    }

}

#[test]
fn a_selected_profile_is_not_enough_to_claim_active_after_input_recovery() {

    for status in [ProfileStatus::Idle, ProfileStatus::Switching] {

        let state = SharedState::default();
        state.update(|current| {

            current.selected_game = Some(crate::state::GameProfile::ViolenceDistrict);
            current.profile_status = status.clone();

        });
        let mut pause = InputPause::default();
        assert!(!pause.update(false, || Err("release pending".into())));
        assert!(pause.publish(&state));
        assert!(!pause.update(true, || Ok(())));
        assert!(pause.publish(&state));
        state.read(|current| {

            assert_eq!(current.profile_status, status);
            assert!(current.profile_error.is_none());

        });

    }

}

#[test]
fn matching_error_text_does_not_grant_ownership_to_a_new_pause_state() {

    let state = SharedState::default();
    state.update(|current| {

        current.profile_status = ProfileStatus::Error;
        current.profile_error = Some("Input pause: release pending".into());

    });
    let mut pause = InputPause::default();
    assert!(!pause.update(false, || Err("release pending".into())));
    assert!(!pause.publish(&state));
    assert!(!pause.update(true, || Ok(())));
    assert!(!pause.publish(&state));
    state.read(|current| {

        assert_eq!(current.profile_status, ProfileStatus::Error);
        assert_eq!(
            current.profile_error.as_deref(),
            Some("Input pause: release pending")
        );

    });

}
