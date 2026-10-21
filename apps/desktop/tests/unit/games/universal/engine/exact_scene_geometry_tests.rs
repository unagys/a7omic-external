use super::*;

#[cfg(test)]
mod tests {
    use super::super::super::super::mesh_asset::MeshBone;
    use super::*;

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
            bones: Arc::from([MeshBone::new(
                "Head".to_string(),
                None,
                transform(
                    Vec3 { x: 1.0, y: 2.0, z: 3.0 },
                    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
                ),
            )]),
            center: [0.0; 3],
            extent: [1.0; 3],
        };
        let target = Vec3 { x: 5.0, y: 6.0, z: 7.0 };
        let pose = HashMap::from([(
            "Head".to_string(),
            (target, Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }),
        )]);

        assert!(asset.bones[0].part.and_then(|name| pose.get(name)).is_some());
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
    fn prepared_aliases_keep_first_match_even_when_the_live_part_is_missing() {

        for (name, expected) in [
            ("Head", Some("Head")),
            ("Root.LowerTorso", Some("HumanoidRootPart")),
            ("leftshoulder-rightupperarm", Some("LeftUpperArm")),
            ("lefthand-leftupperarm", Some("LeftUpperArm")),
            ("左Head-é", Some("Head")),
            ("unmapped", None),
        ] {

            let bone = MeshBone::new(name.to_string(), None, identity());
            assert_eq!(bone.part, expected);
            assert!(bone.inverse_bind.is_some());

        }
        let asset = bone_asset(vec![MeshBone::new("root_head".to_string(), None, identity())]);
        let mut pose = live_parts(&["Head"]);
        assert!(skin_pose(&asset, identity(), &pose).is_none());
        assert!(original_skin_pose(&asset, identity(), &pose).is_none());
        pose.extend(live_parts(&["HumanoidRootPart"]));
        assert_eq!(
            skin_pose(&asset, identity(), &pose).unwrap()[0].data,
            original_skin_pose(&asset, identity(), &pose).unwrap()[0].data,
        );

    }

    #[test]
    fn prepared_inverse_rejects_singular_bind_only_when_that_bone_is_mapped() {

        let singular = Mat4 { data: [0.0; 16] };
        let pose = live_parts(&["Head"]);
        let inherited = bone_asset(vec![
            MeshBone::new("Head".to_string(), None, identity()),
            MeshBone::new("unknown".to_string(), Some(0), singular),
        ]);
        assert!(inherited.bones[1].inverse_bind.is_none());
        let current = skin_pose(&inherited, identity(), &pose).unwrap();
        let original = original_skin_pose(&inherited, identity(), &pose).unwrap();
        assert_eq!(current[0].data, original[0].data);
        assert_eq!(current[1].data, original[1].data);
        assert_eq!(current[0].data, current[1].data);

        let mapped = bone_asset(vec![MeshBone::new("Head".to_string(), None, singular)]);
        assert!(skin_pose(&mapped, identity(), &pose).is_none());
        assert!(original_skin_pose(&mapped, identity(), &pose).is_none());
        assert!(skin_pose(&inherited, singular, &pose).is_none());
        assert!(original_skin_pose(&inherited, singular, &pose).is_none());

    }

    #[test]
    fn prepared_bones_keep_original_live_pose_parent_cycles_and_model_math() {

        let layouts = [
            vec![("unknown", Some(1)), ("Head", None)],
            vec![("Head", Some(1)), ("unknown", Some(0))],
            vec![("Head", Some(0)), ("unknown", Some(1))],
            vec![("Head", Some(99)), ("LowerTorso", Some(0))],
            vec![("root_head", Some(1)), ("Head", Some(0))],
            vec![("unknown", Some(1)), ("missing", Some(0))],
            vec![],
        ];
        for layout in layouts {

            let asset = bone_asset(
                layout
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, parent))| {
                        MeshBone::new(
                            name.to_string(),
                            parent,
                            transform(
                                Vec3 { x: index as f32 * 0.25, y: -1.5, z: 2.0 },
                                Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] },
                            ),
                        )
                    })
                    .collect(),
            );
            for mask in 0..8 {

                let names = ["Head", "LowerTorso", "HumanoidRootPart"]
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, name)| (mask & (1 << index) != 0).then_some(name))
                    .collect::<Vec<_>>();
                let mut pose = live_parts(&names);
                for tick in 0..32 {

                    for (position, _) in pose.values_mut() {

                        position.x += 0.03;
                        position.y -= 0.01;

                    }
                    let mut model = identity();
                    model.data[0] = 1.0 + tick as f32 * 0.01;
                    model.data[5] = -1.0;
                    model.data[10] = 0.75;
                    model.data[3] = tick as f32 * 0.02;
                    let current = skin_pose(&asset, model, &pose);
                    let original = original_skin_pose(&asset, model, &pose);
                    assert_eq!(current.is_some(), original.is_some());
                    if let (Some(current), Some(original)) = (current, original) {

                        assert_eq!(current.len(), original.len());
                        for (current, original) in current.iter().zip(original.iter()) {
                            assert_eq!(current.data, original.data);
                        }

                    }

                }

            }

        }

    }

    fn bone_asset(bones: Vec<MeshBone>) -> MeshAsset {

        MeshAsset {
            vertices: Arc::from([]),
            indices: Arc::from([]),
            bones: bones.into(),
            center: [0.0; 3],
            extent: [1.0; 3],
        }

    }

    fn live_parts(names: &[&str]) -> HashMap<String, (Vec3, Mat3)> {

        names
            .iter()
            .enumerate()
            .map(|(index, name)| (
                (*name).to_string(),
                (
                    Vec3 { x: 3.0 + index as f32, y: 5.0, z: -2.0 },
                    Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
                ),
            ))
            .collect()

    }

    fn original_skin_pose(
        asset: &MeshAsset,
        model: Mat4,
        live_pose: &HashMap<String, (Vec3, Mat3)>,
    ) -> Option<Arc<[Mat4]>> {

        if asset.bones.is_empty() {
            return Some(Arc::from([identity()]));
        }
        let inverse_model = inverse_affine(model)?;
        let mut mapped = vec![None; asset.bones.len()];
        let mut mapped_count = 0;
        for (index, bone) in asset.bones.iter().enumerate() {

            let Some((position, rotation)) = original_pose_for_bone(&bone.name, live_pose) else {
                continue;
            };
            let joint_position = bone
                .parent
                .and_then(|parent| asset.bones.get(parent as usize))
                .and_then(|parent| original_pose_for_bone(&parent.name, live_pose))
                .map(|(parent, _)| midpoint(position, parent))
                .unwrap_or(position);
            let current_world = transform(joint_position, rotation);
            mapped[index] = Some(multiply(multiply(inverse_model, current_world), inverse_affine(bone.bind)?));
            mapped_count += 1;

        }
        if mapped_count == 0 {
            return None;
        }
        let mut bones = vec![identity(); asset.bones.len()];
        for _ in 0..asset.bones.len() {

            let mut changed = false;
            for (index, bone) in asset.bones.iter().enumerate() {

                let next = mapped[index]
                    .or_else(|| {
                    bone.parent
                        .and_then(|parent| mapped.get(parent as usize).copied().flatten())
                });
                if mapped[index].is_none() && next.is_some() {

                    mapped[index] = next;
                    changed = true;

                }

            }
            if !changed {
                break;
            }

        }
        for (index, target) in bones.iter_mut().enumerate() {
            *target = mapped[index].unwrap_or_else(identity);
        }
        bones.iter().all(|bone| bone.data.iter().all(|value| value.is_finite())).then(|| Arc::from(bones))

    }

    fn original_pose_for_bone(bone: &str, live_pose: &HashMap<String, (Vec3, Mat3)>) -> Option<(Vec3, Mat3)> {

        let bone = bone
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>();
        let names = [
            ("humanoidrootpart", "HumanoidRootPart"),
            ("root", "HumanoidRootPart"),
            ("lowertorso", "LowerTorso"),
            ("uppertorso", "UpperTorso"),
            ("torso", "Torso"),
            ("head", "Head"),
            ("leftupperarm", "LeftUpperArm"),
            ("leftshoulder", "LeftUpperArm"),
            ("leftlowerarm", "LeftLowerArm"),
            ("leftelbow", "LeftLowerArm"),
            ("lefthand", "LeftHand"),
            ("leftwrist", "LeftHand"),
            ("rightupperarm", "RightUpperArm"),
            ("rightshoulder", "RightUpperArm"),
            ("rightlowerarm", "RightLowerArm"),
            ("rightelbow", "RightLowerArm"),
            ("righthand", "RightHand"),
            ("rightwrist", "RightHand"),
            ("leftupperleg", "LeftUpperLeg"),
            ("lefthip", "LeftUpperLeg"),
            ("leftlowerleg", "LeftLowerLeg"),
            ("leftknee", "LeftLowerLeg"),
            ("leftfoot", "LeftFoot"),
            ("leftankle", "LeftFoot"),
            ("rightupperleg", "RightUpperLeg"),
            ("righthip", "RightUpperLeg"),
            ("rightlowerleg", "RightLowerLeg"),
            ("rightknee", "RightLowerLeg"),
            ("rightfoot", "RightFoot"),
            ("rightankle", "RightFoot"),
            ("leftarm", "Left Arm"),
            ("rightarm", "Right Arm"),
            ("leftleg", "Left Leg"),
            ("rightleg", "Right Leg"),
        ];
        names
            .iter()
            .find(|(needle, _)| bone == *needle || bone.contains(needle))
            .and_then(|(_, name)| live_pose.get(*name).copied())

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
