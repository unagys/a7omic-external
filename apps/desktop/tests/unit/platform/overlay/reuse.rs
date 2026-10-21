use super::*;
use crate::shared::frame::{AvatarImage, ExactScene};
use crate::shared::math::Vec2;

fn frame() -> RenderFrame {

    RenderFrame {
        width: 800,
        height: 600,
        commands: vec![DrawCommand::Line {
            start: Vec2 { x: 10.0, y: 20.0 },
            end: Vec2 { x: 30.0, y: 40.0 },
            color: [255; 4],
            thickness: 1.0,
        }],
        exact_scene: None,
    }

}

#[test]
fn unchanged_commands_can_reuse_geometry_across_scene_generations() {

    let previous = frame();
    let mut current = frame();
    current.exact_scene = Some(ExactScene {
        view_projection: Default::default(),
        depth_meshes: Arc::from([]),
        avatars: Arc::from([]),
    });
    assert!(same_commands(&previous, &current));

}

#[test]
fn moved_commands_and_resized_surfaces_require_fresh_geometry() {

    let previous = frame();
    let mut current = frame();
    current.width += 1;
    assert!(!same_commands(&previous, &current));
    current.width = previous.width;
    if let DrawCommand::Line { start, .. } = &mut current.commands[0] {
        start.x += 1.0;
    }
    assert!(!same_commands(&previous, &current));

}

#[test]
fn changed_image_pixels_require_fresh_geometry_even_when_the_key_is_reused() {

    let mut previous = frame();
    previous.commands = vec![DrawCommand::TextureRect {
        min: Vec2::default(),
        max: Vec2 { x: 1.0, y: 1.0 },
        image: AvatarImage { key: 1, width: 1, height: 1, pixels: Arc::from([255; 4]) },
    }];
    let mut current = previous.clone();
    assert!(same_commands(&previous, &current));
    if let DrawCommand::TextureRect { image, .. } = &mut current.commands[0] {
        image.pixels = Arc::from([0; 4]);
    }
    assert!(!same_commands(&previous, &current));

}
