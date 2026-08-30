use super::*;

#[test]
fn live_part_uses_the_attached_part_transform_and_size() {
    let position = Vec3 {
        x: 12.0,
        y: 7.0,
        z: -4.0,
    };
    let rotation = Mat3 {
        data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    };
    let size = Vec3 {
        x: 2.0,
        y: 3.0,
        z: 1.0,
    };
    let mesh = live_part(position, rotation, size, &UniversalEspSettings::default());

    assert_eq!(mesh.vertices.len(), 24);
    assert_eq!(mesh.indices.len(), 36);
    assert_eq!(mesh.model.data[3], position.x);
    assert_eq!(mesh.model.data[7], position.y);
    assert_eq!(mesh.model.data[11], position.z);
    assert_eq!(mesh.model.data[0], 0.0);
    assert_eq!(mesh.model.data[1], -size.y);
    assert_eq!(mesh.model.data[4], size.x);
    assert_eq!(mesh.model.data[10], size.z);
}

#[test]
fn live_part_keeps_live_position_and_size_when_rotation_is_unavailable() {
    let position = Vec3 {
        x: 12.0,
        y: 7.0,
        z: -4.0,
    };
    let size = Vec3 {
        x: 2.0,
        y: 3.0,
        z: 1.0,
    };
    let mesh = live_part(
        position,
        Mat3::default(),
        size,
        &UniversalEspSettings::default(),
    );

    assert_eq!(mesh.model.data[0], size.x);
    assert_eq!(mesh.model.data[5], size.y);
    assert_eq!(mesh.model.data[10], size.z);
    assert_eq!(mesh.model.data[3], position.x);
    assert_eq!(mesh.model.data[7], position.y);
    assert_eq!(mesh.model.data[11], position.z);
}
