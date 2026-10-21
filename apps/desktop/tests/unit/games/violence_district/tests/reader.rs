use crate::games::violence_district::{vd_place_id, vd_universe_id};

#[test]
fn game_identity_is_stable() {

    assert_eq!(vd_place_id, 93_978_595_733_734);
    assert_eq!(vd_universe_id, 6_739_698_191);

}
