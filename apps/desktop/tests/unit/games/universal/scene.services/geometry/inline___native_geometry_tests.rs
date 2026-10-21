use super::*;

fn native_part_fixture(shape: NativeShape) -> VisibilityObb {

    let mut part = VisibilityObb::fixture(
        1,
        2,
        true,
        true,
        None,
        Vec3 { x: 7.0, y: 2.0, z: 3.0 },
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 4.0, y: 6.0, z: 2.0 },
    );
    part.native_shape = Some(shape);
    part

}

#[test]
fn native_world_depth_reuses_the_same_shape_mesh_as_player_esp() {

    for shape in [
        NativeShape::Block,
        NativeShape::Ball,
        NativeShape::Cylinder,
        NativeShape::Wedge,
        NativeShape::CornerWedge,
    ] {

        let part = native_part_fixture(shape);
        let depth = world_depth_meshes(&[part], &HashMap::new());
        let (vertices, indices) = native_mesh(shape);
        assert_eq!(depth.len(), 1, "{shape:?}");
        assert_eq!(depth[0].indices.len(), indices.len(), "{shape:?}");
        if shape == NativeShape::Block {

            assert_eq!(depth[0].vertices.len(), 8);
            continue;

        }
        assert_eq!(depth[0].indices.as_ref(), indices.as_ref(), "{shape:?}");
        assert_eq!(depth[0].vertices.len(), vertices.len(), "{shape:?}");
        for (world, local) in depth[0].vertices.iter().zip(vertices.iter()) {

            assert!((world.x - (part.position.x + local.position[0] * part.size.x)).abs() < 0.0001);
            assert!((world.y - (part.position.y + local.position[1] * part.size.y)).abs() < 0.0001);
            assert!((world.z - (part.position.z + local.position[2] * part.size.z)).abs() < 0.0001);

        }

    }

}

#[test]
fn sphere_and_wedge_depth_do_not_seal_their_empty_box_corners() {

    let ball = native_asset(NativeShape::Ball);
    assert!(ball.vertices.iter().all(|vertex| {
        let squared = vertex
            .position
            .iter()
            .map(|value| value * value)
            .sum::<f32>();
        (squared - 0.25).abs() < 0.0001
    }));
    let wedge = native_asset(NativeShape::Wedge);
    assert!(
        wedge
            .vertices
            .iter()
            .all(|vertex| !(vertex.position[1] > 0.0 && vertex.position[2] < 0.0))
    );
    let corner = native_asset(NativeShape::CornerWedge);
    assert!(
        corner
            .vertices
            .iter()
            .all(|vertex| !(vertex.position[0] > 0.0 && vertex.position[1] > 0.0))
    );

}

#[test]
fn repeated_native_assets_share_immutable_render_buffers() {

    let first = native_asset(NativeShape::Cylinder);
    let second = native_asset(NativeShape::Cylinder);
    assert!(Arc::ptr_eq(&first.vertices, &second.vertices));
    assert!(Arc::ptr_eq(&first.indices, &second.indices));

}
