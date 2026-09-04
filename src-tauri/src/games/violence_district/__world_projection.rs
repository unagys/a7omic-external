use super::*;

pub(super) fn visibility_signature(
    world: &WorldSnapshot,
    matrix: Mat4,
    settings: &ViolenceDistrictVisualSettings,
) -> u64 {
    let mut signature = 0xcbf2_9ce4_8422_2325_u64;

    for entity in world.entities.iter() {
        if !entity_is_valid(entity) || style(entity, settings).is_none() {
            continue;
        }
        if distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        ) <= 0.0
        {
            continue;
        }
        let parts = if entity.kind == WorldEntityKind::Window {
            entity.geometry.get(..1).unwrap_or_default()
        } else if entity_exact_ready(entity) {
            entity.geometry.as_ref()
        } else {
            continue;
        };

        for part in parts {
            if !part_intersects_view(part, matrix) {
                continue;
            }
            signature ^= entity.key.address as u64;
            signature = signature.wrapping_mul(0x0000_0100_0000_01b3);
            signature ^= part.address as u64;
            signature = signature.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    signature
}

pub(super) fn part_intersects_view(part: &WorldPartGeometry, matrix: Mat4) -> bool {
    let mut clip = [[0.0; 4]; 8];
    let Some(corners) = part_world_corners(part) else {
        return false;
    };

    for (index, world) in corners.into_iter().enumerate() {
        for row in 0..4 {
            clip[index][row] = matrix.data[row * 4] * world.x
                + matrix.data[row * 4 + 1] * world.y
                + matrix.data[row * 4 + 2] * world.z
                + matrix.data[row * 4 + 3];
        }
    }
    if clip.iter().flatten().any(|value| !value.is_finite())
        || !clip.iter().any(|point| point[3] > 0.1)
    {
        return false;
    }
    // behind-camera corners still constrain edges that cross the view.
    let outside = |axis: usize, side: f32| {
        clip.iter()
            .all(|point| point[axis] * side > point[3] * (1.0 + __WORLD_VIEW_MARGIN))
    };

    !outside(0, -1.0) && !outside(0, 1.0) && !outside(1, -1.0) && !outside(1, 1.0)
}

pub(super) fn entity_exact_ready(entity: &WorldEntitySnapshot) -> bool {
    !entity.geometry.is_empty() && entity.geometry.iter().any(|part| part.mesh.is_some())
}

pub(super) fn geometry_bounds(
    parts: &[WorldPartGeometry],
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<(Vec2, Vec2)> {
    let mut minimum = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut maximum = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    let mut projected = false;

    for part in parts.iter().filter(|part| part.mesh.is_some()) {
        let Some(corners) = part_world_corners(part) else {
            continue;
        };

        for world in corners {
            let Some(point) =
                world_to_screen(world, matrix, bounds.width as f32, bounds.height as f32)
            else {
                continue;
            };

            projected = true;
            minimum.x = minimum.x.min(point.x);
            minimum.y = minimum.y.min(point.y);
            maximum.x = maximum.x.max(point.x);
            maximum.y = maximum.y.max(point.y);
        }
    }
    projected.then_some((minimum, maximum))
}

fn part_world_corners(part: &WorldPartGeometry) -> Option<[Vec3; 8]> {
    if let Some(mesh) = part.mesh.as_ref() {
        let model = mesh_model(part, mesh.center, mesh.extent)?;
        let mut corners = [Vec3::default(); 8];
        let mut index = 0;

        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    let local = Vec3 {
                        x: mesh.center.x + mesh.extent.x * x,
                        y: mesh.center.y + mesh.extent.y * y,
                        z: mesh.center.z + mesh.extent.z * z,
                    };

                    corners[index] = Vec3 {
                        x: model.data[0] * local.x
                            + model.data[1] * local.y
                            + model.data[2] * local.z
                            + model.data[3],
                        y: model.data[4] * local.x
                            + model.data[5] * local.y
                            + model.data[6] * local.z
                            + model.data[7],
                        z: model.data[8] * local.x
                            + model.data[9] * local.y
                            + model.data[10] * local.z
                            + model.data[11],
                    };
                    index += 1;
                }
            }
        }
        return Some(corners);
    }
    let mut corners = [Vec3::default(); 8];
    let mut index = 0;

    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [-0.5, 0.5] {
                let local = [part.size.x * x, part.size.y * y, part.size.z * z];

                corners[index] = Vec3 {
                    x: part.position.x
                        + part.rotation.data[0] * local[0]
                        + part.rotation.data[1] * local[1]
                        + part.rotation.data[2] * local[2],
                    y: part.position.y
                        + part.rotation.data[3] * local[0]
                        + part.rotation.data[4] * local[1]
                        + part.rotation.data[5] * local[2],
                    z: part.position.z
                        + part.rotation.data[6] * local[0]
                        + part.rotation.data[7] * local[1]
                        + part.rotation.data[8] * local[2],
                };
                index += 1;
            }
        }
    }
    Some(corners)
}

pub(super) fn mesh_model(part: &WorldPartGeometry, center: Vec3, extent: Vec3) -> Option<Mat4> {
    if [extent.x, extent.y, extent.z]
        .into_iter()
        .any(|value| !value.is_finite() || value.abs() < 0.0001)
    {
        return None;
    }
    let (scale, center) = match part.authored_scale {
        Some(scale)
            if [scale.x, scale.y, scale.z]
                .into_iter()
                .all(|value| value.is_finite() && value.abs() >= 0.0001) =>
        {
            (scale, Vec3::default())
        }
        Some(_) => return None,
        None => (
            Vec3 {
                x: part.size.x.abs() / extent.x,
                y: part.size.y.abs() / extent.y,
                z: part.size.z.abs() / extent.z,
            },
            center,
        ),
    };
    let rotation = &part.rotation.data;
    let row_0 = [
        rotation[0] * scale.x,
        rotation[1] * scale.y,
        rotation[2] * scale.z,
    ];
    let row_1 = [
        rotation[3] * scale.x,
        rotation[4] * scale.y,
        rotation[5] * scale.z,
    ];
    let row_2 = [
        rotation[6] * scale.x,
        rotation[7] * scale.y,
        rotation[8] * scale.z,
    ];

    Some(Mat4 {
        data: [
            row_0[0],
            row_0[1],
            row_0[2],
            part.position.x - row_0[0] * center.x - row_0[1] * center.y - row_0[2] * center.z,
            row_1[0],
            row_1[1],
            row_1[2],
            part.position.y - row_1[0] * center.x - row_1[1] * center.y - row_1[2] * center.z,
            row_2[0],
            row_2[1],
            row_2[2],
            part.position.z - row_2[0] * center.x - row_2[1] * center.y - row_2[2] * center.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    })
}
