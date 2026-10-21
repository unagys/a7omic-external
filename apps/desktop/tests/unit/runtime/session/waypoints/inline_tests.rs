use super::*;

#[test]
fn waypoint_positions_are_finite_and_bounded() {

    assert!(position_valid(Vec3::default()));
    assert!(!position_valid(Vec3 {
        x: f32::NAN,
        ..Default::default()
    }));
    assert!(!position_valid(Vec3 {
        z: 10_000_001.0,
        ..Default::default()
    }));

}

#[test]
fn waypoint_identity_uses_the_root_part_address() {

    let root_part = 0x1000;
    let primitive = 0x2000;

    assert!(waypoint_root_is_current(root_part, root_part));
    assert!(!waypoint_root_is_current(root_part, primitive));
    assert!(!waypoint_root_is_current(0, 0));

}
