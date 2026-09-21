use std::collections::HashMap;

use egui::{Context, TextureHandle, TextureOptions};

use crate::shared::frame::{DrawCommand, RenderFrame};

const __cache_bytes: usize = 16 * 1024 * 1024;

struct ImageTexture {
    handle: TextureHandle,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
pub(super) struct Images {
    textures: HashMap<u64, ImageTexture>,
    bytes: usize,
    generation: u64,
}

impl Images {
    pub(super) fn get(&self, key: &u64) -> Option<&TextureHandle> {
        self.textures.get(key).map(|texture| &texture.handle)
    }

    pub(super) fn update(&mut self, context: &Context, frame: &RenderFrame) -> bool {
        self.generation = self.generation.wrapping_add(1);
        let mut changed = false;
        for command in &frame.commands {
            let image = match command {
                DrawCommand::AvatarCircle {
                    image: Some(image), ..
                }
                | DrawCommand::TextureRect { image, .. } => image,
                _ => continue,
            };
            if let Some(texture) = self.textures.get_mut(&image.key) {
                texture.used = self.generation;
                continue;
            }
            let bytes = (image.width as usize)
                .checked_mul(image.height as usize)
                .and_then(|pixels| pixels.checked_mul(4));
            if image.width == 0 || image.height == 0 || bytes != Some(image.pixels.len()) {
                continue;
            }
            let handle = context.load_texture(
                format!("avatar-{}", image.key),
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.pixels,
                ),
                TextureOptions::LINEAR,
            );
            self.bytes += image.pixels.len();
            self.textures.insert(
                image.key,
                ImageTexture {
                    handle,
                    bytes: image.pixels.len(),
                    used: self.generation,
                },
            );
            changed = true;
        }
        if self.bytes > __cache_bytes {
            let mut unused = self
                .textures
                .iter()
                .filter(|(_, texture)| texture.used != self.generation)
                .map(|(key, texture)| (*key, texture.used))
                .collect::<Vec<_>>();
            unused.sort_unstable_by_key(|(_, used)| *used);
            for (key, _) in unused {
                if self.bytes <= __cache_bytes {
                    break;
                }
                if let Some(texture) = self.textures.remove(&key) {
                    self.bytes -= texture.bytes;
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{frame::AvatarImage, shared_math::Vec2};
    use std::sync::Arc;

    fn image(key: u64) -> DrawCommand {
        DrawCommand::TextureRect {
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
            assert!(images.bytes <= __cache_bytes);
            assert!(!images.update(&context, &frame));
        }
        assert!(images.get(&2).is_none());
        let frame = RenderFrame {
            commands: vec![image(2)],
            ..Default::default()
        };
        assert!(images.update(&context, &frame));
        assert!(images.get(&2).is_some());
    }

    #[test]
    fn the_budget_never_evicts_an_image_used_by_the_current_frame() {
        let context = Context::default();
        let mut images = Images::default();
        let frame = RenderFrame {
            commands: (1..=5).map(image).collect(),
            ..Default::default()
        };
        images.update(&context, &frame);
        assert!((1..=5).all(|key| images.get(&key).is_some()));
        assert!(images.bytes > __cache_bytes);
        images.update(&context, &RenderFrame::default());
        assert!(images.bytes <= __cache_bytes);
    }
}
