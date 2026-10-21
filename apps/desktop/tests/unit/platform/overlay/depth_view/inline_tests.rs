use super::*;

#[test]
fn unchanged_camera_skips_bounds_work_and_replaced_geometry_invalidates_it() {

    let matrix = Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    };
    let mut view = DepthView::default();
    let outside = [Vec3 { x: 10.0, y: -1.0, z: 0.5 }, Vec3 { x: 12.0, y: 1.0, z: 0.5 }];
    assert!(view.update(matrix, [outside].into_iter()));
    assert!(!view.visible(0));
    assert!(!view.update(
        matrix,
        std::iter::from_fn(|| panic!("stationary view rescanned bounds"))
    ));
    view.invalidate();
    assert!(view.update(matrix, [[Vec3::default(); 2]].into_iter()));
    assert!(view.visible(0));
    view.invalidate();
    assert!(view.update(matrix, std::iter::empty()));
    assert!(view.visible.is_empty());

}
