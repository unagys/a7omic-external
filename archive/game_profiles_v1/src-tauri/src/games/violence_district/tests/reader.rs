use crate::games::violence_district::{PLACE_ID, UNIVERSE_ID};

#[test]
fn game_identity_is_stable() {
    assert_eq!(PLACE_ID, 93_978_595_733_734);
    assert_eq!(UNIVERSE_ID, 6_739_698_191);
}
