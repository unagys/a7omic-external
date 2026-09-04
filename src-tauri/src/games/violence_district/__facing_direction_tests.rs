use super::*;
use crate::shared::shared_math::{Mat3, Vec2};

fn player() -> PlayerSnapshot {
    let mut player = PlayerSnapshot::default();
    player.parts.insert(
        "HumanoidRootPart".into(),
        Vec3 {
            x: 0.0,
            y: 3.0,
            z: 0.0,
        },
    );
    player.part_rotations.insert(
        "HumanoidRootPart".into(),
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    );
    player.parts.insert(
        "LeftFoot".into(),
        Vec3 {
            x: -0.5,
            y: 0.5,
            z: 0.0,
        },
    );
    player.part_sizes.insert(
        "LeftFoot".into(),
        Vec3 {
            x: 1.0,
            y: 1.0,
            z: 2.0,
        },
    );
    player
}

fn lines(player: &PlayerSnapshot) -> Vec<(Vec2, Vec2)> {
    let mut matrix = Mat4::default();
    matrix.data[0] = 0.05;
    matrix.data[6] = 0.05;
    matrix.data[15] = 1.0;
    let mut frame = RenderFrame::default();
    draw(
        &mut frame,
        player,
        matrix,
        WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        },
    );
    frame
        .commands
        .into_iter()
        .map(|command| match command {
            DrawCommand::Line {
                start,
                end,
                color: [225, 230, 233, 155],
                thickness: 1.0,
            } => (start, end),
            _ => panic!("facing must contain only thin, muted dashed lines"),
        })
        .collect()
}

#[test]
fn facing_uses_feet_instead_of_root_bottom_and_respects_rotated_feet() {
    let mut player = player();
    assert_eq!(feet_y(&player), Some(0.0));
    player.part_rotations.insert(
        "LeftFoot".into(),
        Mat3 {
            data: [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
        },
    );
    assert_eq!(feet_y(&player), Some(-0.5));
    player.part_sizes.get_mut("LeftFoot").unwrap().y = f32::NAN;
    assert_eq!(feet_y(&player), None);
}

#[test]
fn facing_triangle_follows_root_motion_and_forward_rotation_without_hud_geometry() {
    let mut player = player();
    let initial = lines(&player);
    assert!(initial.len() > 12 && initial.len() < 40);
    assert_eq!(initial[0].0, Vec2 { x: 400.0, y: 250.0 });
    assert!(
        initial
            .iter()
            .flat_map(|(a, b)| [a, b])
            .all(|point| point.x >= 329.9
                && point.x <= 470.1
                && point.y >= 249.9
                && point.y <= 350.1)
    );
    player.parts.get_mut("HumanoidRootPart").unwrap().x = 2.0;
    let moved = lines(&player);
    assert_eq!(initial.len(), moved.len());
    for ((a, b), (c, d)) in initial.iter().zip(&moved) {
        assert!((c.x - a.x - 40.0).abs() < 0.001 && (d.x - b.x - 40.0).abs() < 0.001);
        assert_eq!((a.y, b.y), (c.y, d.y));
    }
    player.parts.get_mut("HumanoidRootPart").unwrap().x = 0.0;
    player
        .part_rotations
        .get_mut("HumanoidRootPart")
        .unwrap()
        .data = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
    let turned = lines(&player);
    assert_eq!(turned[0].0, initial[0].0);
    assert!(
        turned
            .iter()
            .flat_map(|(a, b)| [a, b])
            .all(|point| point.x >= 239.9
                && point.x <= 400.1
                && point.y >= 206.1
                && point.y <= 293.9)
    );
    player
        .part_rotations
        .get_mut("HumanoidRootPart")
        .unwrap()
        .data[2] = f32::NAN;
    assert!(lines(&player).is_empty());
}
