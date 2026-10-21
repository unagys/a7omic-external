use crate::games::violence_district::esp::visibility::segment_hits_box;
use crate::shared::math::Vec3;

#[test]
fn visibility_segment_hits_centered_box() {

    assert!(segment_hits_box(
        Vec3 {
            x: -5.0,
            y: 0.0,
            z: 0.0
        },
        Vec3 {
            x: 5.0,
            y: 0.0,
            z: 0.0
        },
        Vec3::default(),
        Vec3 {
            x: 2.0,
            y: 2.0,
            z: 2.0
        },
    ));

}
