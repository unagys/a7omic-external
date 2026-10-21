use super::*;

#[test]
fn projects_identity_to_center() {

    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;

    let point = world_to_screen(Vec3::default(), matrix, 1920.0, 1080.0).unwrap();
    assert_eq!(point, Vec2 { x: 960.0, y: 540.0 });

}

#[test]
fn rejects_points_behind_camera() {

    assert!(world_to_screen(Vec3::default(), Mat4::default(), 1920.0, 1080.0).is_none());

}
