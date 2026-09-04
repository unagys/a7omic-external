use super::*;

pub(super) fn draw_window(
    commands: &mut Vec<DrawCommand>,
    entity: &WorldEntitySnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    let Some(points) = entity
        .geometry
        .first()
        .and_then(|part| window_points(part, matrix, bounds))
    else {
        return;
    };
    draw_window_arrow(commands, points, color);
}

pub(super) fn window_points(
    part: &WorldPartGeometry,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<[Vec2; 4]> {
    let sizes = [part.size.x, part.size.y, part.size.z];
    let axes = [
        Vec3 {
            x: part.rotation.data[0],
            y: part.rotation.data[3],
            z: part.rotation.data[6],
        },
        Vec3 {
            x: part.rotation.data[1],
            y: part.rotation.data[4],
            z: part.rotation.data[7],
        },
        Vec3 {
            x: part.rotation.data[2],
            y: part.rotation.data[5],
            z: part.rotation.data[8],
        },
    ];
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
    let mut plane = (0..3).filter(|axis| *axis != normal);
    let first = plane.next()?;
    let second = plane.next()?;
    let world_points =
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(first_sign, second_sign)| {
            Vec3 {
                x: part.position.x
                    + axes[first].x * sizes[first] * first_sign
                    + axes[second].x * sizes[second] * second_sign,
                y: part.position.y
                    + axes[first].y * sizes[first] * first_sign
                    + axes[second].y * sizes[second] * second_sign,
                z: part.position.z
                    + axes[first].z * sizes[first] * first_sign
                    + axes[second].z * sizes[second] * second_sign,
            }
        });
    let projected = world_points
        .map(|point| world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32));

    Some([projected[0]?, projected[1]?, projected[2]?, projected[3]?])
}

pub(super) fn window_model(part: &WorldPartGeometry, scale: f32) -> Option<Mat4> {
    let sizes = [part.size.x, part.size.y, part.size.z];

    if sizes
        .into_iter()
        .any(|size| !size.is_finite() || size <= 0.0)
    {
        return None;
    }
    let axes = [
        Vec3 {
            x: part.rotation.data[0],
            y: part.rotation.data[3],
            z: part.rotation.data[6],
        },
        Vec3 {
            x: part.rotation.data[1],
            y: part.rotation.data[4],
            z: part.rotation.data[7],
        },
        Vec3 {
            x: part.rotation.data[2],
            y: part.rotation.data[5],
            z: part.rotation.data[8],
        },
    ];
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
    let mut plane = (0..3).filter(|axis| *axis != normal);
    let first = plane.next()?;
    let second = plane.next()?;
    let vertical = if axes[first].y.abs() >= axes[second].y.abs() {
        first
    } else {
        second
    };
    let horizontal = if vertical == first { second } else { first };
    let width = sizes[horizontal] * scale;
    let height = sizes[vertical] * scale;
    let depth = sizes[normal].max(width.min(height) * 0.035);
    let horizontal = axes[horizontal];
    let vertical = axes[vertical];
    let normal = axes[normal];

    Some(Mat4 {
        data: [
            horizontal.x * width,
            vertical.x * height,
            normal.x * depth,
            part.position.x,
            horizontal.y * width,
            vertical.y * height,
            normal.y * depth,
            part.position.y,
            horizontal.z * width,
            vertical.z * height,
            normal.z * depth,
            part.position.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    })
}

fn draw_window_arrow(commands: &mut Vec<DrawCommand>, points: [Vec2; 4], color: [u8; 4]) {
    let minimum = Vec2 {
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::INFINITY, f32::min),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min),
    };
    let maximum = Vec2 {
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max),
    };
    let width = maximum.x - minimum.x;
    let height = maximum.y - minimum.y;

    if !width.is_finite() || !height.is_finite() || width < 10.0 || height < 18.0 {
        return;
    }
    let center_x = (minimum.x + maximum.x) * 0.5;
    let tip = Vec2 {
        x: center_x,
        y: minimum.y + height * 0.55,
    };
    let shoulder_y = minimum.y + height * 0.68;
    let bottom_y = minimum.y + height * 0.92;
    let half_head = (width * 0.15).min(height * 0.095);
    let core = width.min(height).mul_add(0.012, 0.0).clamp(1.35, 3.2);

    for (alpha, thickness) in [(0.12, core * 4.8), (0.34, core * 2.8), (1.0, core)] {
        let mut layer = color;

        layer[3] = ((layer[3] as f32) * alpha).round() as u8;
        commands.extend([
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x,
                    y: bottom_y,
                },
                end: tip,
                color: layer,
                thickness,
            },
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x - half_head,
                    y: shoulder_y,
                },
                end: tip,
                color: layer,
                thickness,
            },
            DrawCommand::Line {
                start: Vec2 {
                    x: center_x + half_head,
                    y: shoulder_y,
                },
                end: tip,
                color: layer,
                thickness,
            },
        ]);
    }
}
