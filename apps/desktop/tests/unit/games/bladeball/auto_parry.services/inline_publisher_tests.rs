use super::{ball_stats_owner_accepted, input_release_error, observer_universe_accepted};

#[test]
fn stale_worker_cannot_clear_newer_ball_stats() {

    assert!(ball_stats_owner_accepted(12, 12));
    assert!(ball_stats_owner_accepted(12, 13));
    assert!(!ball_stats_owner_accepted(13, 12));

}

#[test]
fn observer_rejects_non_blade_ball_universes() {

    assert!(observer_universe_accepted(Some(4_777_817_887)));
    assert!(!observer_universe_accepted(Some(6_739_698_191)));
    assert!(!observer_universe_accepted(None));

}

#[test]
fn pending_release_is_not_an_input_error() {

    assert!(input_release_error((false, None)).is_ok());
    assert!(input_release_error((true, None)).is_ok());
    assert_eq!(
        input_release_error((false, Some("release failed".to_string()))).unwrap_err(),
        "release failed"
    );

}
