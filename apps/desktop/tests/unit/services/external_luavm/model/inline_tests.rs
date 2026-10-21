use super::*;

fn part(position: Vec3, rotation: Mat3, size: Vec3) -> ModelPart {

    ModelPart { address: 1, position, rotation, size }

}

fn assert_vec3(actual: Vec3, expected: Vec3) {

    assert!((actual.x - expected.x).abs() < 1e-5, "x: {actual:?}");
    assert!((actual.y - expected.y).abs() < 1e-5, "y: {actual:?}");
    assert!((actual.z - expected.z).abs() < 1e-5, "z: {actual:?}");

}

#[test]
fn identity_part_keeps_its_size() {

    let value = part(Vec3::default(), identity(), Vec3 { x: 2.0, y: 4.0, z: 6.0 });

    assert_vec3(extents(&[value], value), value.size);

}

#[test]
fn primary_part_orientation_controls_the_axes() {

    let rotation = Mat3 { data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0] };
    let value = part(Vec3::default(), rotation, Vec3 { x: 2.0, y: 4.0, z: 6.0 });

    assert_vec3(extents(&[value], value), value.size);
    assert_vec3(extents(&[value], ModelPart { rotation: identity(), ..value }), Vec3 { x: 6.0, y: 4.0, z: 2.0 });

}

#[test]
fn separated_parts_expand_the_bounds() {

    let left = part(Vec3 { x: -3.0, ..Default::default() }, identity(), Vec3 { x: 2.0, y: 2.0, z: 2.0 });
    let right = part(Vec3 { x: 4.0, ..Default::default() }, identity(), Vec3 { x: 4.0, y: 2.0, z: 2.0 });

    assert_vec3(extents(&[left, right], left), Vec3 { x: 10.0, y: 2.0, z: 2.0 });

}
