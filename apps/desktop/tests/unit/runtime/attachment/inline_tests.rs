use super::*;

#[test]
fn published_identity_reuses_the_session_token_and_clears_unavailable_targets() {

    let mut state = AppStateDto::default();
    assert!(publish_game_identity(&mut state, Some(("loading-attach", None, None))));
    assert_eq!(state.target_generation.as_deref(), Some("loading-attach"));
    let loading = state.target_generation.clone();
    assert!(publish_game_identity(&mut state, Some(("ready-attach", Some(1), Some(2)))));
    assert_ne!(state.target_generation, loading);
    let joined = state.target_generation.clone();
    assert!(!publish_game_identity(&mut state, Some(("ready-attach", Some(1), Some(2)))));
    assert!(publish_game_identity(&mut state, Some(("replacement-attach", Some(1), Some(2)))));
    assert_ne!(state.target_generation, joined);
    assert!(publish_game_identity(&mut state, Some(("other-place", Some(3), Some(4)))));
    assert_eq!(state.target_universe_id, Some(3));
    assert!(publish_game_identity(&mut state, None));
    assert_eq!(state.target_generation, None);
    assert_eq!(state.target_place_id, None);
    assert_eq!(state.target_universe_id, None);

}
