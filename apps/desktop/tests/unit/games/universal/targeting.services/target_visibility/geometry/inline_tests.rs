use super::*;

#[test]
fn mesh_parts_require_exact_triangle_depth() {

    let frame = VisibilityObb::fixture(
        1,
        1,
        true,
        false,
        Some(103433791647461),
        Vec3::default(),
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 0.9609, y: 12.801, z: 9.7418 },
    );

    assert!(!frame.box_depth_proxy());
    assert_eq!(frame.mesh_id(), Some(103433791647461));

}

#[test]
fn field_address_rejects_overflow() {

    assert_eq!(field_address(usize::MAX, 1), None);

}

#[test]
fn accepts_only_real_base_part_classes_for_visibility_geometry() {

    for class in ["Part", "MeshPart", "UnionOperation", "WedgePart"] {
        assert!(is_base_part_class(class));
    }
    for class in ["Terrain", "Sky", "SurfaceAppearance", "SpecialMesh"] {
        assert!(!is_base_part_class(class));
    }

}

#[test]
fn rejects_non_finite_or_empty_visibility_geometry() {

    let identity = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };

    assert!(geometry_is_valid(
        Vec3::default(),
        identity,
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    ));
    assert!(!geometry_is_valid(
        Vec3 {
            x: f32::NAN,
            ..Default::default()
        },
        identity,
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    ));
    assert!(!geometry_is_valid(
        Vec3::default(),
        identity,
        Vec3 {
            x: 1.0,
            y: 0.0,
            z: 1.0,
        },
    ));

}
