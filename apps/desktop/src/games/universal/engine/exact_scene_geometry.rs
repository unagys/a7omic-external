#![allow(non_upper_case_globals)]

use std::collections::HashMap;
use std::sync::Arc;

use super::super::mesh_asset::{MeshAsset, inverse_affine};
use super::super::{PlayerData, VisibilityObb, parse_color};
use super::assets::MeshFit;
use crate::settings::UniversalEspSettings;
use crate::shared::frame::SkinnedMesh;
use crate::shared::math::{Mat3, Mat4, Vec3};

#[path = "exact_scene_geometry/depth_mesh.rs"]
mod depth;
pub(super) use depth::depth_mesh;

pub(super) fn eligible(player: &&PlayerData, settings: &UniversalEspSettings) -> bool {

    player.health > 0.0
        && (!settings.team_check || !player.teammate)
        && (settings.render_bots || !player.bot)
        && player.distance.is_some_and(|distance| distance <= settings.max_distance)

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

fn skin_pose(asset: &MeshAsset, model: Mat4, live_pose: &HashMap<String, (Vec3, Mat3)>) -> Option<Arc<[Mat4]>> {

    if asset.bones.is_empty() {
        return Some(Arc::from([identity()]));
    }
    let inverse_model = inverse_affine(model)?;
    let mut mapped = vec![None; asset.bones.len()];
    let mut mapped_count = 0;
    for (index, bone) in asset.bones.iter().enumerate() {

        let Some((position, rotation)) = bone.part.and_then(|name| live_pose.get(name).copied()) else {
            continue;
        };
        let joint_position = bone
            .parent
            .and_then(|parent| asset.bones.get(parent as usize))
            .and_then(|parent| parent.part.and_then(|name| live_pose.get(name).copied()))
            .map(|(parent, _)| midpoint(position, parent))
            .unwrap_or(position);
        let current_world = transform(joint_position, rotation);
        mapped[index] = Some(multiply(multiply(inverse_model, current_world), bone.inverse_bind?));
        mapped_count += 1;

    }
    if mapped_count == 0 {
        return None;
    }
    let mut bones = vec![identity(); asset.bones.len()];
    for _ in 0..asset.bones.len() {

        let mut changed = false;
        for (index, bone) in asset.bones.iter().enumerate() {

            let next =
                mapped[index].or_else(|| {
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
            data[row * 4 + column] =
                (0..4).map(|index| left.data[row * 4 + index] * right.data[index * 4 + column]).sum();
        }
    }
    Mat4 { data }

}

fn valid_transform(position: Vec3, rotation: Mat3, size: Vec3) -> bool {

    if [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .any(|value| !value.is_finite())
        || rotation.data.iter().any(|value| !value.is_finite())
        || [size.x, size.y, size.z].into_iter().any(|value| !(0.0001..=10_000.0).contains(&value.abs()))
    {
        return false;
    }
    let axes = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    let length = |axis: [f32; 3]| (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let dot = |left: [f32; 3], right: [f32; 3]| {
        left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
    };
    let cross = [
        axes[1][1] * axes[2][2] - axes[1][2] * axes[2][1],
        axes[1][2] * axes[2][0] - axes[1][0] * axes[2][2],
        axes[1][0] * axes[2][1] - axes[1][1] * axes[2][0],
    ];
    axes.iter().all(|axis| (0.85..=1.15).contains(&length(*axis)))
        && dot(axes[0], axes[1]).abs() < 0.15
        && dot(axes[0], axes[2]).abs() < 0.15
        && dot(axes[1], axes[2]).abs() < 0.15
        && (0.75..=1.25).contains(&dot(axes[0], cross).abs())

}

fn mesh_model(position: Vec3, rotation: Mat3, size: Vec3, fit: MeshFit, center: [f32; 3], extent: [f32; 3]) -> Mat4 {

    let scale = match fit {

        MeshFit::Bounds => [size.x.abs() / extent[0], size.y.abs() / extent[1], size.z.abs() / extent[2]],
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

fn alpha(mut color: [u8; 4], value: u8) -> [u8; 4] {

    color[3] = value;
    color

}

fn identity() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/exact_scene_geometry_tests.rs"]
mod geometry_tests;
