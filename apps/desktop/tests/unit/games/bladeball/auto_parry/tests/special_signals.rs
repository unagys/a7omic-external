use super::*;

#[test]
fn phantom_marker_names_are_exact() {

    assert!(phantom_name("maxTransmission"));
    assert!(phantom_name("transmissionpart"));
    assert!(!phantom_name("MaxTransmission"));
    assert!(!phantom_name("maxTransmissionVFX"));
    assert!(!phantom_name("phantom"));

}

#[test]
fn aerodynamic_gate_uses_the_recovered_limit_and_reentry_window() {

    let started = Instant::now();
    let cleared = started + Duration::from_nanos(1_001_000_000);
    let mut state = AerodynamicState::default();

    assert!(state.protect(0xA7, true, started));
    assert!(!state.protect(0xA7, true, cleared));
    assert!(!state.protect(0xA7, true, cleared + Duration::from_millis(2_499)));
    assert!(state.protect(0xA7, true, cleared + Duration::from_millis(2_500)));

}

#[test]
fn aerodynamic_gate_is_scoped_to_the_selected_ball() {

    let now = Instant::now();
    let mut state = AerodynamicState::default();

    assert!(state.protect(0xA7, true, now));
    assert!(state.protect(0xB7, true, now + Duration::from_millis(1)));
    assert_eq!(state.protected_ball, 0xB7);

}
