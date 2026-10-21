use super::*;

#[test]
fn input_numbers_are_bounded_before_dispatch() {

    assert_eq!(virtual_key(0x41).unwrap(), 0x41);
    assert!(virtual_key(0).is_err());
    assert!(virtual_key(256).is_err());
    assert_eq!(coordinate(12.6, 100.0, "x").unwrap(), 13);
    assert!(coordinate(f64::NAN, 100.0, "x").is_err());
    assert!(coordinate(101.0, 100.0, "x").is_err());

    let bounds = WindowBounds { x: -50, y: 25, width: 100, height: 75 };
    assert_eq!(absolute_coordinate(bounds, 0.0, 0.0).unwrap(), (-50, 25));
    assert_eq!(absolute_coordinate(bounds, 99.0, 74.0).unwrap(), (49, 99));
    assert!(absolute_coordinate(bounds, -1.0, 0.0).is_err());
    assert!(absolute_coordinate(bounds, 100.0, 0.0).is_err());
    assert!(absolute_coordinate(bounds, 0.0, 75.0).is_err());

}
