use super::*;

#[cfg(test)]
mod tests {
    use super::super::super::assets::mesh::MeshBone;
    use super::*;
    use crate::shared::frame::MeshVertex;

    fn visibility_mesh_part(id: u64) -> VisibilityObb {

        VisibilityObb::fixture(
            1,
            1,
            true,
            false,
            Some(id),
            Vec3 { x: 7.0, y: 2.0, z: 3.0 },
            Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            Vec3 { x: 4.0, y: 6.0, z: 1.0 },
        )

    }

    #[test]
    fn unresolved_mesh_bounds_do_not_occlude_until_the_asset_arrives() {

        let meshes = world_depth_meshes(&[visibility_mesh_part(42)], &HashMap::new());

        assert!(meshes.is_empty());

    }

    #[test]
    fn thin_unresolved_mesh_bounds_do_not_become_solid_panels() {

        let mut part = visibility_mesh_part(42);
        part.size.z = 0.1;
        let meshes = world_depth_meshes(&[part], &HashMap::new());

        assert!(meshes.is_empty());

    }

    #[test]
    fn mesh_part_depth_bakes_exact_asset_into_world_space() {

        let vertices = Arc::from([
            MeshVertex {
                position: [-1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
        ]);
        let indices = Arc::from([0, 1, 2]);
        let asset = Arc::new(MeshAsset {
            vertices,
            indices: Arc::clone(&indices),
            bones: Arc::from([]),
            center: [0.0; 3],
            extent: [2.0, 2.0, 1.0],
        });
        let depth_vertices = Arc::from([
            Vec3 { x: -1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        ]);
        let mut part = visibility_mesh_part(42);
        part.size.z = 0.1;
        let meshes = world_depth_meshes(
            &[part],
            &HashMap::from([(
                42,
                DepthAsset {
                    vertices: depth_vertices,
                    indices: Arc::clone(&asset.indices),
                    center: asset.center,
                    extent: asset.extent,
                },
            )]),
        );

        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].vertices.len(), 3);
        assert_eq!(meshes[0].indices.as_ref(), indices.as_ref());
        assert_eq!(meshes[0].model.data, identity().data);
        assert!((meshes[0].vertices[0].x - 5.0).abs() < 0.001);
        assert!((meshes[0].vertices[0].y + 1.0).abs() < 0.001);
        assert!((meshes[0].vertices[0].z - 3.0).abs() < 0.001);

    }

    #[test]
    fn mesh_wall_uses_its_render_triangles_without_sealing_openings() {

        let vertices = Arc::from([
            MeshVertex {
                position: [-1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
        ]);
        let asset = Arc::new(MeshAsset {
            vertices,
            indices: Arc::from([0, 1, 2]),
            bones: Arc::from([]),
            center: [0.0; 3],
            extent: [2.0, 2.0, 1.0],
        });
        let depth_vertices = Arc::from([
            Vec3 { x: -1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        ]);
        let meshes = world_depth_meshes(
            &[visibility_mesh_part(42)],
            &HashMap::from([(
                42,
                DepthAsset {
                    vertices: depth_vertices,
                    indices: Arc::clone(&asset.indices),
                    center: asset.center,
                    extent: asset.extent,
                },
            )]),
        );

        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].vertices.len(), 3);
        assert_eq!(meshes[0].indices.as_ref(), &[0, 1, 2]);
        assert!(
            meshes[0]
                .vertices
                .iter()
                .all(|vertex| (vertex.z - 3.0).abs() < 0.001)
        );

    }

    #[test]
    fn many_exact_world_parts_share_one_depth_draw_mesh() {

        let vertices = Arc::from([
            MeshVertex {
                position: [-1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
        ]);
        let indices = Arc::from([0, 1, 2]);
        let asset = Arc::new(MeshAsset {
            vertices,
            indices,
            bones: Arc::from([]),
            center: [0.0; 3],
            extent: [2.0, 2.0, 1.0],
        });
        let depth_vertices = Arc::from([
            Vec3 { x: -1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        ]);
        let mut first = visibility_mesh_part(42);
        first.size.z = 0.1;
        let mut second = visibility_mesh_part(42);
        second.size.z = 0.1;
        second.address = 2;
        second.position.x = 11.0;
        let meshes = world_depth_meshes(
            &[first, second],
            &HashMap::from([(
                42,
                DepthAsset {
                    vertices: depth_vertices,
                    indices: Arc::clone(&asset.indices),
                    center: asset.center,
                    extent: asset.extent,
                },
            )]),
        );

        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].vertices.len(), 6);
        assert_eq!(meshes[0].indices.len(), 6);
        assert_eq!(meshes[0].model.data, identity().data);

    }

    #[test]
    fn raw_mesh_transform_preserves_the_authored_aspect_ratio() {

        let model = mesh_model(
            Vec3::default(),
            Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            Vec3 { x: 2.0, y: 2.0, z: 1.0 },
            MeshFit::Authored(Vec3 { x: 1.0, y: 1.0, z: 1.0 }),
            [0.0; 3],
            [10.0, 1.0, 1.0],
        );
        let rendered_x = 10.0 * model.data[0].abs();
        let rendered_y = model.data[5].abs();

        assert!((rendered_x / rendered_y - 10.0).abs() < 0.001);

    }

    #[test]
    fn bounds_transform_maps_the_mesh_center_to_the_part_center() {

        let position = Vec3 { x: 12.0, y: -4.0, z: 8.0 };
        let center = [0.4, -0.3, 0.2];
        let model = mesh_model(
            position,
            Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] },
            Vec3 { x: 2.0, y: 3.0, z: 4.0 },
            MeshFit::Bounds,
            center,
            [1.0, 1.5, 2.0],
        );
        let mapped = [
            model.data[0] * center[0] + model.data[1] * center[1] + model.data[2] * center[2] + model.data[3],
            model.data[4] * center[0] + model.data[5] * center[1] + model.data[6] * center[2] + model.data[7],
            model.data[8] * center[0] + model.data[9] * center[1] + model.data[10] * center[2] + model.data[11],
        ];

        assert!((mapped[0] - position.x).abs() < 0.001);
        assert!((mapped[1] - position.y).abs() < 0.001);
        assert!((mapped[2] - position.z).abs() < 0.001);

    }

    #[test]
    fn skin_pose_maps_bind_bone_to_the_live_body_part() {

        let asset = MeshAsset {
            vertices: Arc::from([]),
            indices: Arc::from([]),
            bones: Arc::from([MeshBone {
                name: "Head".to_string(),
                parent: None,
                bind: transform(
                    Vec3 { x: 1.0, y: 2.0, z: 3.0 },
                    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
                ),
            }]),
            center: [0.0; 3],
            extent: [1.0; 3],
        };
        let target = Vec3 { x: 5.0, y: 6.0, z: 7.0 };
        let pose = HashMap::from([(
            "Head".to_string(),
            (target, Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }),
        )]);

        assert!(pose_for_bone("Head", &pose).is_some());
        assert!(inverse_affine(asset.bones[0].bind).is_some());
        let expected_skin = multiply(
            transform(target, Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }),
            inverse_affine(asset.bones[0].bind).unwrap(),
        );
        assert!(
            expected_skin.data.iter().all(|value| value.is_finite()),
            "{:?}",
            expected_skin.data
        );
        let bones = skin_pose(&asset, identity(), &pose).unwrap();
        let bind = [1.0, 2.0, 3.0, 1.0];
        let mapped = (0..3)
            .map(|row| {
                (0..4)
                    .map(|column| bones[0].data[row * 4 + column] * bind[column])
                    .sum::<f32>()
            })
            .collect::<Vec<_>>();

        assert!((mapped[0] - target.x).abs() < 0.001);
        assert!((mapped[1] - target.y).abs() < 0.001);
        assert!((mapped[2] - target.z).abs() < 0.001);

    }

    #[test]
    fn character_mesh_preserves_authored_shape_and_origin() {

        let rotation = Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
        let torso = mesh_model(
            Vec3::default(),
            rotation,
            Vec3 { x: 2.0, y: 2.0, z: 1.0 },
            super::super::super::assets::character_fit(1),
            [0.0, -0.022_603, 0.000_047],
            [1.606_42, 1.785_689, 1.020_075],
        );
        assert_eq!(
            torso.data,
            identity().data,
            "an R6 torso mesh must not be stretched or recentered to its collision part"
        );
        let arm = mesh_model(
            Vec3::default(),
            rotation,
            Vec3 { x: 2.0, y: 4.0, z: 2.0 },
            super::super::super::assets::character_fit(2),
            [0.449_423, -0.319_743, 0.010_378],
            [0.852_253, 2.367_018, 0.635_059],
        );
        assert_eq!(
            arm.data,
            [
                2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
            "resizing the limb must preserve the authored proportions and origin"
        );

    }

    #[test]
    fn identity_preserves_all_three_axes() {

        let matrix = identity();
        let source = [2.0, 3.0, 5.0, 1.0];
        let mapped = (0..4)
            .map(|row| {
                (0..4)
                    .map(|column| matrix.data[row * 4 + column] * source[column])
                    .sum::<f32>()
            })
            .collect::<Vec<_>>();

        assert_eq!(mapped, source);

    }
}
