use super::*;

#[test]
fn image_defaults_match_the_public_drawing_contract() {

    let DrawingKind::Image { size, rounding, .. } = DrawingKind::new("Image").unwrap() else {
        panic!("Image did not create an image drawing");
    };

    assert_eq!(size.x, 50.0);
    assert_eq!(size.y, 50.0);
    assert_eq!(rounding, 0.0);

}
