use crate::games::violence_district::reader::qte::angle_delta;

#[test]
fn qte_angle_wraps_across_zero() {

    assert_eq!(angle_delta(358.0, 2.0), 4.0);

}
