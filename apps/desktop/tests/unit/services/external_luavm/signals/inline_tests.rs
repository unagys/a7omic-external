use super::*;

#[test]
fn external_input_transitions_rebaseline_across_focus_changes() {

    let mut signals = InputSignals::default();
    let mut keys = [false; 256];
    keys[0x41] = true;
    assert!(update_transitions(&mut signals, keys, true).is_empty());

    keys[0x42] = true;
    assert_eq!(
        update_transitions(&mut signals, keys, true),
        vec![InputTransition {
            key: 0x42,
            kind: SignalKind::Began,
        }]
    );
    keys[0x41] = false;
    assert_eq!(
        update_transitions(&mut signals, keys, true),
        vec![InputTransition {
            key: 0x41,
            kind: SignalKind::Ended,
        }]
    );
    assert!(update_transitions(&mut signals, [false; 256], false).is_empty());
    assert!(update_transitions(&mut signals, keys, true).is_empty());

}
