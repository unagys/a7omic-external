use super::*;

#[test]
fn successful_refresh_clears_its_transient_error() {

    let mut state = AppStateDto {
        connection: ConnectionStatus::Attached,
        target_pid: Some(42),
        ..Default::default()
    };
    let mut last_error = None;

    assert!(apply_refresh_result(
        &mut state,
        42,
        &mut last_error,
        Err("remote string is invalid".to_string()),
    ));
    assert_eq!(state.connection, ConnectionStatus::Error);

    assert!(apply_refresh_result(
        &mut state,
        42,
        &mut last_error,
        Ok(()),
    ));
    assert_eq!(state.connection, ConnectionStatus::Attached);
    assert_eq!(state.error, None);

}

#[test]
fn successful_refresh_preserves_an_unrelated_error() {

    let mut state = AppStateDto {
        connection: ConnectionStatus::Error,
        target_pid: Some(42),
        error: Some("overlay initialization failed".to_string()),
        ..Default::default()
    };
    let mut last_error = Some("remote string is invalid".to_string());

    assert!(!apply_refresh_result(
        &mut state,
        42,
        &mut last_error,
        Ok(()),
    ));
    assert_eq!(state.connection, ConnectionStatus::Error);
    assert_eq!(
        state.error.as_deref(),
        Some("overlay initialization failed")
    );

}

#[test]
fn unavailable_identity_blocks_target_work_until_refresh_recovers() {

    let mut state = AppStateDto {
        connection: ConnectionStatus::Attached,
        target_pid: Some(42),
        target_generation: Some("current-attach".to_string()),
        target_universe_id: Some(1),
        target_place_id: Some(2),
        ..Default::default()
    };
    let mut last_error = None;

    assert!(publish_game_identity(&mut state, None));
    assert!(apply_refresh_result(&mut state, 42, &mut last_error, Err("metadata read failed".to_string())));
    assert!(require_target(state.target_generation.as_deref(), "current-attach").is_err());
    assert_eq!((state.target_universe_id, state.target_place_id), (None, None));

    assert!(publish_game_identity(&mut state, Some(("current-attach", Some(1), Some(2)))));
    assert!(apply_refresh_result(&mut state, 42, &mut last_error, Ok(())));
    assert!(require_target(state.target_generation.as_deref(), "current-attach").is_ok());
    assert_eq!(state.connection, ConnectionStatus::Attached);

}

#[test]
fn replacement_recovery_accepts_only_the_new_engine_incarnation() {

    let mut state = AppStateDto {
        target_generation: Some("old-attach".to_string()),
        ..Default::default()
    };
    publish_game_identity(&mut state, None);
    assert!(require_target(state.target_generation.as_deref(), "old-attach").is_err());

    publish_game_identity(&mut state, Some(("new-attach", Some(1), Some(2))));

    assert!(require_target(state.target_generation.as_deref(), "old-attach").is_err());
    assert!(require_target(state.target_generation.as_deref(), "new-attach").is_ok());

}
