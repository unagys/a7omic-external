use crate::games::violence_district::ViolenceDistrictStateDto;

#[test]
fn runtime_state_fails_closed_by_default() {

    let state = ViolenceDistrictStateDto::default();
    assert!(!state.active);
    assert!(!state.compatible_game);
    assert!(!state.input_dispatched);

}
