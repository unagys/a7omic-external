use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use super::super::{PlayerData, VisibilityObb};
use super::assets::mesh::MeshAsset;
use super::assets::{MeshFit, NativeShape};
use crate::settings::UniversalEspSettings;
use crate::shared::frame::{DepthMesh, ExactMeshStyle, MeshVertex, SkinnedMesh};
use crate::shared::render::{parse_color, with_alpha};
use crate::shared::shared_math::{Mat3, Mat4, Vec3};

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
        occluded_color: with_alpha(parse_color(&settings.not_visible_color), 210),
        style: ExactMeshStyle::OccludedFill,
    })
}

pub(super) fn native_part(
    shape: NativeShape,
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
    settings: &UniversalEspSettings,
) -> Option<SkinnedMesh> {
    if !valid_transform(position, rotation, size) {
        return None;
    }
    let (vertices, indices) = native_mesh(shape);
    let model = Mat4 {
        data: [
            rotation.data[0] * size.x,
            rotation.data[1] * size.y,
            rotation.data[2] * size.z,
            position.x,
            rotation.data[3] * size.x,
            rotation.data[4] * size.y,
            rotation.data[5] * size.z,
            position.y,
            rotation.data[6] * size.x,
            rotation.data[7] * size.y,
            rotation.data[8] * size.z,
            position.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    };

    Some(SkinnedMesh {
        vertices: Arc::clone(vertices),
        indices: Arc::clone(indices),
        bones: Arc::from([identity()]),
        model,
        occluded_color: with_alpha(parse_color(&settings.not_visible_color), 210),
        style: ExactMeshStyle::OccludedFill,
    })
}

pub(crate) fn native_asset(shape: NativeShape) -> MeshAsset {

    let (vertices, indices) = native_mesh(shape);
    MeshAsset {
        vertices: Arc::clone(vertices),
        indices: Arc::clone(indices),
        bones: Arc::from([]),
        center: [0.0; 3],
        extent: [1.0; 3],
    }

}

#[cfg(test)]
#[path = "__native_geometry_tests.rs"]
mod __native_geometry_tests;

#[path = "__native_mesh.rs"]
mod __native_mesh;
use __native_mesh::native_mesh;

#[path = "__mesh_transform.rs"]
mod __mesh_transform;
use __mesh_transform::*;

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


#[path = "__depth_mesh.rs"]
mod __depth_mesh;
pub(super) use __depth_mesh::{depth_mesh, world_depth_meshes};



#[cfg(test)]
#[path = "geometry_tests.rs"]
mod geometry_tests;
