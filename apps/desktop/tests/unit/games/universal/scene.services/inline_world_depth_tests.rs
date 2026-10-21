use super::*;

#[test]
fn thin_visual_mesh_is_eligible_for_its_exact_triangle_depth() {

    let part = VisibilityObb::fixture(
        41,
        42,
        true,
        false,
        Some(103433791647461),
        Vec3::default(),
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 8.0, y: 6.0, z: 0.1 },
    );

    assert!(world_depth_candidate(part, &[]));

}

#[test]
fn ignored_exact_mesh_never_blocks_its_own_esp() {

    let part = VisibilityObb::fixture(
        41,
        42,
        true,
        false,
        Some(103433791647461),
        Vec3::default(),
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 8.0, y: 6.0, z: 1.0 },
    );

    assert!(!world_depth_candidate(part, &[41]));

}
