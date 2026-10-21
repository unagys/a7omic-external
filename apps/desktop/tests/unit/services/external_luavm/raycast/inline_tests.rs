use super::*;

fn fixture(position: Vec3, rotation: Mat3, size: Vec3) -> RayPart {

    RayPart { position, rotation, size }

}

fn identity() -> Mat3 {

    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }

}

#[test]
fn nearest_face_reports_position_normal_and_fraction() {

    let part = fixture(Vec3 { x: 5.0, ..Default::default() }, identity(), Vec3 { x: 2.0, y: 2.0, z: 2.0 });
    let hit = intersect_obb(Vec3::default(), Vec3 { x: 10.0, ..Default::default() }, part).unwrap();

    assert!((hit.t - 0.4).abs() < 1e-6);
    assert!((hit.position.x - 4.0).abs() < 1e-6);
    assert_eq!(
        hit.normal,
        Vec3 {
            x: -1.0,
            ..Default::default()
        }
    );

}

#[test]
fn rays_from_inside_report_the_exit_face() {

    let part = fixture(Vec3::default(), identity(), Vec3 { x: 2.0, y: 2.0, z: 2.0 });
    let hit = intersect_obb(Vec3::default(), Vec3 { x: 4.0, ..Default::default() }, part).unwrap();

    assert!((hit.t - 0.25).abs() < 1e-6);
    assert_eq!(
        hit.normal,
        Vec3 {
            x: 1.0,
            ..Default::default()
        }
    );

}

#[test]
fn rays_outside_parallel_slabs_miss() {

    let part = fixture(Vec3 { y: 3.0, ..Default::default() }, identity(), Vec3 { x: 2.0, y: 2.0, z: 2.0 });

    assert!(
        intersect_obb(
            Vec3::default(),
            Vec3 {
                x: 10.0,
                ..Default::default()
            },
            part,
        )
        .is_none()
    );

}
