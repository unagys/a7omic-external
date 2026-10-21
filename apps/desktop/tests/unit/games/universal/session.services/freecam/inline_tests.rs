use super::*;

#[test]
fn freecam_starts_with_the_camera_axes_and_turns_right() {

    let straight = rotation(std::f32::consts::PI, 0.0);
    for (actual, expected) in straight.data.into_iter().zip([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]) {
        assert!((actual - expected).abs() < 0.00001);
    }
    let right = rotation(std::f32::consts::PI - 0.25, 0.0);
    assert!(-right.data[2] > 0.0);
    assert!(-right.data[8] < 0.0);

}
