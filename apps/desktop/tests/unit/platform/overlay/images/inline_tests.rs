use super::*;
use crate::shared::{frame::AvatarImage, math::Vec2};
use std::sync::Arc;

fn image(key: u64) -> DrawCommand {

    DrawCommand::StyledTextureRect {
        min: Vec2::default(),
        max: Vec2 { x: 64.0, y: 64.0 },
        alpha: 255,
        radius: 0.0,
        image: AvatarImage {
            key,
            width: 1024,
            height: 1024,
            pixels: Arc::from(vec![255; 1024 * 1024 * 4]),
        },
    }

}

#[test]
fn image_churn_releases_unused_textures_and_preserves_active_handles() {

    let context = Context::default();
    let mut images = Images::default();
    let pinned = image(1);
    let mut pinned_id = None;
    for key in 2..12 {

        let frame = RenderFrame {
            commands: vec![pinned.clone(), image(key)],
            ..Default::default()
        };
        assert!(images.update(&context, &frame));
        let id = images.get(&1).unwrap().id();
        if let Some(previous) = pinned_id {
            assert_eq!(id, previous);
        }
        pinned_id = Some(id);
        assert!(images.bytes <= cache_bytes);
        assert!(!images.update(&context, &frame));

    }
    assert!(images.get(&2).is_none());
    let frame = RenderFrame { commands: vec![image(2)], ..Default::default() };
    assert!(images.update(&context, &frame));
    assert!(images.get(&2).is_some());

}

#[test]
fn the_budget_never_evicts_an_image_used_by_the_current_frame() {

    let context = Context::default();
    let mut images = Images::default();
    let frame = RenderFrame { commands: (1..=5).map(image).collect(), ..Default::default() };
    images.update(&context, &frame);
    assert!((1..=5).all(|key| images.get(&key).is_some()));
    assert!(images.bytes > cache_bytes);
    images.update(&context, &RenderFrame::default());
    assert!(images.bytes <= cache_bytes);

}
