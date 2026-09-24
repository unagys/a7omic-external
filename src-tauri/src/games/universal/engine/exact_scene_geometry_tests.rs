use super::*;

#[cfg(test)]
mod tests {
    use super::super::super::super::mesh_asset::MeshBone;
    use super::*;

    #[test]
    fn raw_mesh_transform_preserves_the_authored_aspect_ratio() {
        let model = mesh_model(
            Vec3::default(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 1.0,
            },
            MeshFit::Authored(Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            }),
            [0.0; 3],
            [10.0, 1.0, 1.0],
        );
        let rendered_x = 10.0 * model.data[0].abs();
        let rendered_y = model.data[5].abs();

        assert!((rendered_x / rendered_y - 10.0).abs() < 0.001);
    }

    #[test]
    fn bounds_transform_maps_the_mesh_center_to_the_part_center() {
        let position = Vec3 {
            x: 12.0,
            y: -4.0,
            z: 8.0,
        };
        let center = [0.4, -0.3, 0.2];
        let model = mesh_model(
            position,
            Mat3 {
                data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            },
            Vec3 {
                x: 2.0,
                y: 3.0,
                z: 4.0,
            },
            MeshFit::Bounds,
            center,
            [1.0, 1.5, 2.0],
        );
        let mapped = [
            model.data[0] * center[0]
                + model.data[1] * center[1]
                + model.data[2] * center[2]
                + model.data[3],
            model.data[4] * center[0]
                + model.data[5] * center[1]
                + model.data[6] * center[2]
                + model.data[7],
            model.data[8] * center[0]
                + model.data[9] * center[1]
                + model.data[10] * center[2]
                + model.data[11],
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
                    Vec3 {
                        x: 1.0,
                        y: 2.0,
                        z: 3.0,
                    },
                    Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    },
                ),
            }]),
            center: [0.0; 3],
            extent: [1.0; 3],
        };
        let target = Vec3 {
            x: 5.0,
            y: 6.0,
            z: 7.0,
        };
        let pose = HashMap::from([(
            "Head".to_string(),
            (
                target,
                Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
            ),
        )]);

        assert!(pose_for_bone("Head", &pose).is_some());
        assert!(inverse_affine(asset.bones[0].bind).is_some());
        let expected_skin = multiply(
            transform(
                target,
                Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
            ),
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
