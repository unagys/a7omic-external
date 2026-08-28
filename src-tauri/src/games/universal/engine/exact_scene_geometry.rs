use std::collections::HashMap;
use std::sync::Arc;

use super::super::mesh_asset::MeshAsset;
use super::super::{PlayerData, VisibilityObb, parse_color};
use super::assets::MeshFit;
use crate::settings::UniversalEspSettings;
use crate::shared::frame::{DepthMesh, SkinnedMesh};
use crate::shared::math::{Mat3, Mat4, Vec3};

pub(super) fn eligible(player: &&PlayerData, settings: &UniversalEspSettings) -> bool {
    player.health > 0.0
        && (!settings.team_check || !player.teammate)
        && (settings.render_bots || !player.bot)
        && player.distance <= settings.max_distance
}

pub(super) fn skinned_part(
    asset: &MeshAsset,
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
    fit: MeshFit,
    live_pose: &HashMap<String, (Vec3, Mat3)>,
    settings: &UniversalEspSettings,
) -> Option<SkinnedMesh> {
    if !valid_transform(position, rotation, size) {
        return None;
    }
    let model = mesh_model(position, rotation, size, fit, asset.center, asset.extent);
    if model.data.iter().any(|value| !value.is_finite()) {
        return None;
    }
    Some(SkinnedMesh {
        vertices: asset.vertices.clone(),
        indices: asset.indices.clone(),
        bones: skin_pose(asset, model, live_pose)?,
        model,
        occluded_color: alpha(parse_color(&settings.not_visible_color), 210),
    })
}

fn skin_pose(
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
        let Some((position, rotation)) = pose_for_bone(&bone.name, live_pose) else {
            continue;
        };
        let joint_position = bone
            .parent
            .and_then(|parent| asset.bones.get(parent as usize))
            .and_then(|parent| pose_for_bone(&parent.name, live_pose))
            .map(|(parent, _)| midpoint(position, parent))
            .unwrap_or(position);
        let current_world = transform(joint_position, rotation);
        mapped[index] = Some(multiply(
            multiply(inverse_model, current_world),
            inverse_affine(bone.bind)?,
        ));
        mapped_count += 1;
    }
    if mapped_count == 0 {
        return None;
    }
    let mut bones = vec![identity(); asset.bones.len()];
    for _ in 0..asset.bones.len() {
        let mut changed = false;
        for (index, bone) in asset.bones.iter().enumerate() {
            let next = mapped[index].or_else(|| {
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
    bones
        .iter()
        .all(|bone| bone.data.iter().all(|value| value.is_finite()))
        .then(|| Arc::from(bones))
}

fn pose_for_bone(bone: &str, live_pose: &HashMap<String, (Vec3, Mat3)>) -> Option<(Vec3, Mat3)> {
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

fn midpoint(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: (left.x + right.x) * 0.5,
        y: (left.y + right.y) * 0.5,
        z: (left.z + right.z) * 0.5,
    }
}

fn transform(position: Vec3, rotation: Mat3) -> Mat4 {
    Mat4 {
        data: [
            rotation.data[0],
            rotation.data[1],
            rotation.data[2],
            position.x,
            rotation.data[3],
            rotation.data[4],
            rotation.data[5],
            position.y,
            rotation.data[6],
            rotation.data[7],
            rotation.data[8],
            position.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    }
}

fn multiply(left: Mat4, right: Mat4) -> Mat4 {
    let mut data = [0.0; 16];
    for row in 0..4 {
        for column in 0..4 {
            data[row * 4 + column] = (0..4)
                .map(|index| left.data[row * 4 + index] * right.data[index * 4 + column])
                .sum();
        }
    }
    Mat4 { data }
}

fn inverse_affine(matrix: Mat4) -> Option<Mat4> {
    let a = matrix.data;
    let determinant = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[1] * (a[4] * a[10] - a[6] * a[8])
        + a[2] * (a[4] * a[9] - a[5] * a[8]);
    if !determinant.is_finite() || determinant.abs() < 0.000001 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let linear = [
        (a[5] * a[10] - a[6] * a[9]) * inverse,
        (a[2] * a[9] - a[1] * a[10]) * inverse,
        (a[1] * a[6] - a[2] * a[5]) * inverse,
        (a[6] * a[8] - a[4] * a[10]) * inverse,
        (a[0] * a[10] - a[2] * a[8]) * inverse,
        (a[2] * a[4] - a[0] * a[6]) * inverse,
        (a[4] * a[9] - a[5] * a[8]) * inverse,
        (a[1] * a[8] - a[0] * a[9]) * inverse,
        (a[0] * a[5] - a[1] * a[4]) * inverse,
    ];
    let translation = [a[3], a[7], a[11]];
    Some(Mat4 {
        data: [
            linear[0],
            linear[1],
            linear[2],
            -linear[0] * translation[0] - linear[1] * translation[1] - linear[2] * translation[2],
            linear[3],
            linear[4],
            linear[5],
            -linear[3] * translation[0] - linear[4] * translation[1] - linear[5] * translation[2],
            linear[6],
            linear[7],
            linear[8],
            -linear[6] * translation[0] - linear[7] * translation[1] - linear[8] * translation[2],
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    })
}

fn valid_transform(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
    if [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .any(|value| !value.is_finite())
        || rotation.data.iter().any(|value| !value.is_finite())
        || [size.x, size.y, size.z]
            .into_iter()
            .any(|value| !(0.0001..=10_000.0).contains(&value.abs()))
    {
        return false;
    }
    let axes = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    let length =
        |axis: [f32; 3]| (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let dot = |left: [f32; 3], right: [f32; 3]| {
        left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
    };
    let cross = [
        axes[1][1] * axes[2][2] - axes[1][2] * axes[2][1],
        axes[1][2] * axes[2][0] - axes[1][0] * axes[2][2],
        axes[1][0] * axes[2][1] - axes[1][1] * axes[2][0],
    ];
    axes.iter()
        .all(|axis| (0.85..=1.15).contains(&length(*axis)))
        && dot(axes[0], axes[1]).abs() < 0.15
        && dot(axes[0], axes[2]).abs() < 0.15
        && dot(axes[1], axes[2]).abs() < 0.15
        && (0.75..=1.25).contains(&dot(axes[0], cross).abs())
}

fn mesh_model(
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
    fit: MeshFit,
    center: [f32; 3],
    extent: [f32; 3],
) -> Mat4 {
    let scale = match fit {
        MeshFit::Bounds => [
            size.x.abs() / extent[0],
            size.y.abs() / extent[1],
            size.z.abs() / extent[2],
        ],
        MeshFit::Authored(scale) => [scale.x, scale.y, scale.z],
    };
    let center = match fit {
        MeshFit::Bounds => center,
        MeshFit::Authored(_) => [0.0; 3],
    };
    let translation = [
        position.x
            - rotation.data[0] * scale[0] * center[0]
            - rotation.data[1] * scale[1] * center[1]
            - rotation.data[2] * scale[2] * center[2],
        position.y
            - rotation.data[3] * scale[0] * center[0]
            - rotation.data[4] * scale[1] * center[1]
            - rotation.data[5] * scale[2] * center[2],
        position.z
            - rotation.data[6] * scale[0] * center[0]
            - rotation.data[7] * scale[1] * center[1]
            - rotation.data[8] * scale[2] * center[2],
    ];
    Mat4 {
        data: [
            rotation.data[0] * scale[0],
            rotation.data[1] * scale[1],
            rotation.data[2] * scale[2],
            translation[0],
            rotation.data[3] * scale[0],
            rotation.data[4] * scale[1],
            rotation.data[5] * scale[2],
            translation[1],
            rotation.data[6] * scale[0],
            rotation.data[7] * scale[1],
            rotation.data[8] * scale[2],
            translation[2],
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    }
}

pub(super) fn depth_mesh(geometry: &[VisibilityObb]) -> Option<DepthMesh> {
    let mut vertices = Vec::with_capacity(geometry.len().saturating_mul(8));
    let mut indices = Vec::with_capacity(geometry.len().saturating_mul(36));
    for obb in geometry {
        let base = vertices.len() as u32;
        for local in __CUBE_VERTICES {
            vertices.push(world_vertex(*obb, local));
        }
        indices.extend(__CUBE_INDICES.map(|index| base + index));
    }
    (!vertices.is_empty()).then(|| DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    })
}

fn world_vertex(obb: VisibilityObb, local: [f32; 3]) -> Vec3 {
    let scaled = [
        local[0] * obb.size.x,
        local[1] * obb.size.y,
        local[2] * obb.size.z,
    ];
    Vec3 {
        x: obb.position.x
            + obb.rotation.data[0] * scaled[0]
            + obb.rotation.data[1] * scaled[1]
            + obb.rotation.data[2] * scaled[2],
        y: obb.position.y
            + obb.rotation.data[3] * scaled[0]
            + obb.rotation.data[4] * scaled[1]
            + obb.rotation.data[5] * scaled[2],
        z: obb.position.z
            + obb.rotation.data[6] * scaled[0]
            + obb.rotation.data[7] * scaled[1]
            + obb.rotation.data[8] * scaled[2],
    }
}

fn alpha(mut color: [u8; 4], value: u8) -> [u8; 4] {
    color[3] = value;
    color
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

const __CUBE_VERTICES: [[f32; 3]; 8] = [
    [-0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5],
    [0.5, 0.5, -0.5],
    [-0.5, 0.5, -0.5],
    [-0.5, -0.5, 0.5],
    [0.5, -0.5, 0.5],
    [0.5, 0.5, 0.5],
    [-0.5, 0.5, 0.5],
];
const __CUBE_INDICES: [u32; 36] = [
    0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5, 3, 0,
    4, 3, 4, 7,
];

#[cfg(test)]
mod tests {
    use super::super::super::mesh_asset::MeshBone;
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
