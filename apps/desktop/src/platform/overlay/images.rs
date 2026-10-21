use std::collections::HashMap;

use egui::{Context, TextureHandle, TextureOptions};

use crate::shared::frame::{DrawCommand, RenderFrame};

const cache_bytes: usize = 16 * 1024 * 1024;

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

                DrawCommand::AvatarCircle { image: Some(image), .. }
                | DrawCommand::TextureRect { image, .. }
                | DrawCommand::StyledTextureRect { image, .. } => image,
                _ => continue,

            };
            if let Some(texture) = self.textures.get_mut(&image.key) {

                texture.used = self.generation;
                continue;

            }
            let bytes =
                (image.width as usize).checked_mul(image.height as usize).and_then(|pixels| pixels.checked_mul(4));
            if image.width == 0 || image.height == 0 || bytes != Some(image.pixels.len()) {
                continue;
            }
            let handle = context.load_texture(
                format!("avatar-{}", image.key),
                egui::ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.pixels),
                TextureOptions::LINEAR,
            );
            self.bytes += image.pixels.len();
            self.textures
                .insert(image.key, ImageTexture { handle, bytes: image.pixels.len(), used: self.generation });
            changed = true;

        }
        if self.bytes > cache_bytes {

            let mut unused = self
                .textures
                .iter()
                .filter(|(_, texture)| texture.used != self.generation)
                .map(|(key, texture)| (*key, texture.used))
                .collect::<Vec<_>>();
            unused.sort_unstable_by_key(|(_, used)| *used);
            for (key, _) in unused {

                if self.bytes <= cache_bytes {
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
#[path = "../../../tests/unit/platform/overlay/images/inline_tests.rs"]
mod tests;
