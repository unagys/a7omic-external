use super::*;

#[test]
fn macro_arm_survives_menu_input_release_but_not_cleanup() {

    let mut tools = SessionTools::default();
    let mut input = WindowsInput::default();
    let receipt = tools.macro_action(&mut input, MacroAction::Record, [45, 123]).unwrap();
    assert_eq!(receipt.status, "armed_record");
    tools.stop(&mut input).unwrap();
    assert!(tools.macro_busy());
    tools.stop_all(&mut input).unwrap();
    assert!(!tools.macro_busy());
    assert_eq!(tools.state.macro_recorder.status, "empty");

}
