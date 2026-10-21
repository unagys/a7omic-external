use super::*;

#[test]
fn owned_releases_ignore_focus_and_capture_gates() {

    assert!(replay_target_gate(true, 0x11, 0x22, true).is_ok());
    assert!(replay_target_gate(false, 0x11, 0x22, true).is_ok());
    assert!(replay_target_gate(true, 0x22, 0x22, false).is_err());
    assert!(replay_target_gate(false, 0x11, 0x22, false).is_err());
    assert!(replay_target_gate(false, 0x22, 0, true).is_err());

}
