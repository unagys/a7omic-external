use super::*;

impl OverlayRenderer {
    pub(crate) fn acquire(&mut self, width: u32, height: u32) -> Result<Option<wgpu::SurfaceTexture>, String> {

        self.timings = [Duration::ZERO; 5];
        if width == 0 || height == 0 {
            return Ok(None);
        }

        let acquired = Instant::now();
        if self.config.width != width || self.config.height != height {

            self.config.width = width;
            self.config.height = height;
            self.prepared_generation = None;
            self.buffer_generation = None;
            self.surface.configure(&self.device, &self.config);
            if let Some(composition) = &self.composition {
                composition.commit()?;
            }

        }
        let texture = match self.surface.get_current_texture() {

            Ok(texture) => Some(texture),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {

                self.surface.configure(&self.device, &self.config);
                if let Some(composition) = &self.composition {
                    composition.commit()?;
                }
                None

            }
            Err(wgpu::SurfaceError::Timeout) => None,
            Err(error) => return Err(error.to_string()),

        };
        self.timings[1] = acquired.elapsed();

        Ok(texture)

    }

    pub(crate) fn render(
        &mut self,
        frame: &Arc<RenderFrame>,
        generation: u64,
        texture: wgpu::SurfaceTexture,
    ) -> Result<bool, String> {

        // a resize published during the readiness wait must never render into the old extent.
        if self.config.width != frame.width || self.config.height != frame.height {
            return Ok(false);
        }
        let started = Instant::now();

        // scene generations can advance while every visible command stays identical.
        if self.prepared_generation != Some(generation)
            && self.prepared_frame.as_ref().is_some_and(|previous| same_commands(previous, frame))
        {

            if self.buffer_generation == self.prepared_generation {
                self.buffer_generation = Some(generation);
            }
            self.prepared_generation = Some(generation);
            self.prepared_frame = Some(frame.clone());

        }
        if self.prepared_generation != Some(generation) {

            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(frame.width as f32, frame.height as f32))),
                ..Default::default()
            };
            self.cache_images(frame);
            let avatars = &self.avatars;
            let output = self.context.run(input, |context| {

                let painter = context.layer_painter(egui::LayerId::background());
                for command in &frame.commands {
                    paint(&painter, command, avatars);
                }

            });
            self.paint_jobs = self.context.tessellate(output.shapes, output.pixels_per_point);
            self.pixels_per_point = output.pixels_per_point;
            for (id, delta) in &output.textures_delta.set {
                self.renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
            self.free_textures.extend(output.textures_delta.free);
            self.prepared_generation = Some(generation);
            self.prepared_frame = Some(frame.clone());

        }

        let descriptor = ScreenDescriptor {
            size_in_pixels: [frame.width, frame.height],
            pixels_per_point: self.pixels_per_point,
        };

        self.timings[0] = started.elapsed();

        let encoded = Instant::now();
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fatomic overlay encoder") });

        let exact_rendered = if let Some(scene) = &frame.exact_scene {
            self.exact_renderer
                .render(&self.device, &self.queue, &mut encoder, &view, scene, frame.width, frame.height)
        } else {

            self.exact_renderer.deactivate();
            false

        };

        let command_buffers = if self.buffer_generation != Some(generation) {
            self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &self.paint_jobs, &descriptor)
        } else {
            Vec::new()
        };

        {

            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fatomic overlay pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if exact_rendered {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.renderer.render(&mut pass.forget_lifetime(), &self.paint_jobs, &descriptor);

        }

        self.timings[2] = encoded.elapsed();
        let submitted = Instant::now();
        self.queue.submit(command_buffers.into_iter().chain([encoder.finish()]));
        self.buffer_generation = Some(generation);
        self.timings[3] = submitted.elapsed();

        let presented = Instant::now();
        texture.present();
        self.timings[4] = presented.elapsed();

        for id in self.free_textures.drain(..) {
            self.renderer.free_texture(&id);
        }
        Ok(true)

    }

    pub(crate) fn timings(&self) -> [Duration; 5] {

        self.timings

    }

    fn cache_images(&mut self, frame: &RenderFrame) {

        for command in &frame.commands {

            let image = match command {

                DrawCommand::AvatarCircle { image: Some(image), .. }
                | DrawCommand::TextureRect { image, .. }
                | DrawCommand::StyledTextureRect { image, .. } => image,
                _ => continue,

            };

            if self.avatars.contains_key(&image.key)
                || image.width == 0
                || image.height == 0
                || image.pixels.len() != image.width as usize * image.height as usize * 4
            {
                continue;
            }

            let texture = self.context.load_texture(
                format!("avatar-{}", image.key),
                egui::ColorImage::from_rgba_unmultiplied([image.width as usize, image.height as usize], &image.pixels),
                TextureOptions::LINEAR,
            );
            self.avatars.insert(image.key, texture);

        }

    }
}

fn same_commands(previous: &RenderFrame, frame: &RenderFrame) -> bool {

    previous.width == frame.width && previous.height == frame.height && previous.commands == frame.commands

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/overlay/reuse.rs"]
mod tests;
