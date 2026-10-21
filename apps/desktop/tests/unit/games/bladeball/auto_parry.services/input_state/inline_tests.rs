use super::*;

#[test]
fn rearming_waits_for_matching_release_acknowledgement() {

    let state = InputState::default();
    let (active, allowed) = state.request(true);
    assert!(allowed);
    let (stopping, allowed) = state.request(false);
    assert!(!allowed);
    assert!(state.receipt_for(active).is_none());
    assert_eq!(
        state.receipt_for(stopping).unwrap().phase,
        InputPhase::Quiescing
    );
    state.complete(active, Ok(()));
    assert_eq!(state.receipt().phase, InputPhase::Quiescing);
    assert!(!state.request(true).1);
    state.complete(stopping, Err("release failed".into()));
    assert!(!state.request(true).1);
    state.complete(stopping, Ok(()));
    assert!(state.request(true).1);
    assert!(state.receipt_for(stopping).is_none());

}

#[test]
fn new_worker_rejects_receipts_from_the_previous_input_owner() {

    let mut old = InputState::default().receipt();
    let current = InputState::default().receipt();
    old.sequence = 1000;
    assert!(!current.accepts(&old));
    assert!(old.accepts(&current));
    let active = InputLifecycleReceipt { sequence: 2, phase: InputPhase::Active, ..current.clone() };
    assert!(!active.accepts(&current));
    assert!(current.accepts(&active));

}
