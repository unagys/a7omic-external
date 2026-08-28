#![allow(non_upper_case_globals)]

use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, RawInput, Rect, Stroke,
    StrokeKind, TextureHandle, TextureOptions,
};
use egui_wgpu::{Renderer, ScreenDescriptor};

use super::exact_overlay::ExactRenderer;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont};

const __inter: &str = "inter";

fn preferred_present_mode(available: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox]
        .into_iter()
        .find(|mode| available.contains(mode))
        .unwrap_or(wgpu::PresentMode::Fifo)
}

pub struct OverlayRenderer {
    _window: Arc<tauri::Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    context: Context,
    renderer: Renderer,
    exact_renderer: ExactRenderer,
    avatars: HashMap<u64, TextureHandle>,
}

impl OverlayRenderer {
    pub async fn new(window: Arc<tauri::Window>) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|error| error.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
            })
            .await
            .map_err(|error| error.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("fatomic overlay device"),
                ..Default::default()
            })
            .await
            .map_err(|error| error.to_string())?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        let alpha_mode = capabilities
            .alpha_modes
            .iter()
            .copied()
            .find(|mode| *mode == wgpu::CompositeAlphaMode::PreMultiplied)
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: 1,
            height: 1,
            present_mode: preferred_present_mode(&capabilities.present_modes),
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);
        let context = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            __inter.to_owned(),
            Arc::new(FontData::from_static(include_bytes!(
                "../../assets/inter_variable.ttf"
            ))),
        );
        fonts
            .families
            .insert(FontFamily::Name(__inter.into()), vec![__inter.to_owned()]);
        context.set_fonts(fonts);
        let renderer = Renderer::new(&device, format, None, 1, false);
        let exact_renderer = ExactRenderer::new(&device, format);

        Ok(Self {
            _window: window,
            surface,
            device,
            queue,
            config,
            context,
            renderer,
            exact_renderer,
            avatars: HashMap::new(),
        })
    }

    pub fn render(&mut self, frame: &RenderFrame) -> Result<(), String> {
        if frame.width == 0 || frame.height == 0 {
            return Ok(());
        }
        if self.config.width != frame.width || self.config.height != frame.height {
            self.config.width = frame.width;
            self.config.height = frame.height;
            self.surface.configure(&self.device, &self.config);
        }

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(frame.width as f32, frame.height as f32),
            )),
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
        let paint_jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let descriptor = ScreenDescriptor {
            size_in_pixels: [frame.width, frame.height],
            pixels_per_point: output.pixels_per_point,
        };

        for (id, delta) in &output.textures_delta.set {
            self.renderer
                .update_texture(&self.device, &self.queue, *id, delta);
        }

        let texture = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(error) => return Err(error.to_string()),
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fatomic overlay encoder"),
            });
        let exact_rendered = frame.exact_scene.as_ref().is_some_and(|scene| {
            self.exact_renderer.render(
                &self.device,
                &mut encoder,
                &view,
                scene,
                frame.width,
                frame.height,
            )
        });
        let command_buffers = self.renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &descriptor,
        );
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
            self.renderer
                .render(&mut pass.forget_lifetime(), &paint_jobs, &descriptor);
        }
        self.queue
            .submit(command_buffers.into_iter().chain([encoder.finish()]));
        texture.present();

        for id in &output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        Ok(())
    }

    fn cache_images(&mut self, frame: &RenderFrame) {
        for command in &frame.commands {
            let image = match command {
                DrawCommand::AvatarCircle {
                    image: Some(image), ..
                }
                | DrawCommand::TextureRect { image, .. } => image,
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
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.pixels,
                ),
                TextureOptions::LINEAR,
            );
            self.avatars.insert(image.key, texture);
        }
    }
}

fn paint(painter: &egui::Painter, command: &DrawCommand, avatars: &HashMap<u64, TextureHandle>) {
    match command {
        DrawCommand::TextLine {
            position,
            segments,
            size,
            font,
            centered,
        } => {
            let medium = matches!(font, TextFont::InterMedium);
            let family = FontFamily::Name(__inter.into());
            let font_id = FontId::new(*size, family);
            let galleys = segments
                .iter()
                .map(|segment| {
                    painter.layout_no_wrap(
                        segment.text.clone(),
                        font_id.clone(),
                        color32(segment.color),
                    )
                })
                .collect::<Vec<_>>();
            let width = galleys.iter().map(|galley| galley.size().x).sum::<f32>();
            let height = galleys
                .iter()
                .map(|galley| galley.size().y)
                .fold(0.0_f32, f32::max);
            let start = Pos2::new(
                (position.x - if *centered { width * 0.5 } else { 0.0 }).round(),
                (position.y - height).round(),
            );

            let stroke_offsets = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
            for &(offset_x, offset_y) in &stroke_offsets {
                let mut x = start.x;
                for galley in &galleys {
                    painter.galley_with_override_text_color(
                        Pos2::new(x + offset_x, start.y + offset_y),
                        galley.clone(),
                        Color32::BLACK,
                    );
                    x += galley.size().x;
                }
            }

            if medium {
                for (offset_x, offset_y) in [(-0.5, 0.0), (0.5, 0.0)] {
                    let mut x = start.x;
                    for (segment, galley) in segments.iter().zip(&galleys) {
                        painter.galley(
                            Pos2::new(x + offset_x, start.y + offset_y),
                            galley.clone(),
                            color32(segment.color),
                        );
                        x += galley.size().x;
                    }
                }
            }

            let mut x = start.x;
            for (segment, galley) in segments.iter().zip(galleys) {
                painter.galley(
                    Pos2::new(x, start.y),
                    galley.clone(),
                    color32(segment.color),
                );
                x += galley.size().x;
            }
        }
        DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        } => {
            painter.line_segment(
                [pos(*start), pos(*end)],
                Stroke::new(*thickness, color32(*color)),
            );
        }
        DrawCommand::Rect {
            min,
            max,
            color,
            thickness,
        } => {
            painter.rect_stroke(
                Rect::from_two_pos(pos(*min), pos(*max)),
                0.0,
                Stroke::new(*thickness, color32(*color)),
                StrokeKind::Inside,
            );
        }
        DrawCommand::FilledRoundedRect {
            min,
            max,
            radius,
            color,
        } => {
            painter.rect_filled(
                Rect::from_two_pos(pos(*min), pos(*max)),
                *radius,
                color32(*color),
            );
        }
        DrawCommand::FilledMesh {
            points,
            indices,
            color,
        } => {
            let mut mesh = egui::Mesh::default();
            mesh.vertices
                .extend(points.iter().map(|point| egui::epaint::Vertex {
                    pos: pos(*point),
                    uv: egui::epaint::WHITE_UV,
                    color: color32(*color),
                }));
            mesh.indices.extend(indices);
            painter.add(egui::Shape::mesh(mesh));
        }
        DrawCommand::AvatarCircle {
            center,
            radius,
            image,
            fallback_color,
        } => {
            let texture = image
                .as_ref()
                .and_then(|image| avatars.get(&image.key))
                .map(TextureHandle::id);
            if let Some(texture) = texture {
                paint_avatar(painter, *center, *radius, texture);
            } else {
                painter.circle_filled(pos(*center), *radius, color32(*fallback_color));
            }
        }
        DrawCommand::TextureRect { min, max, image } => {
            if let Some(texture) = avatars.get(&image.key).map(TextureHandle::id) {
                painter.image(
                    texture,
                    Rect::from_two_pos(pos(*min), pos(*max)),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        DrawCommand::Circle {
            center,
            radius,
            color,
            thickness,
        } => {
            painter.circle_stroke(
                pos(*center),
                *radius,
                Stroke::new(*thickness, color32(*color)),
            );
        }
        DrawCommand::FilledCircle {
            center,
            radius,
            color,
        } => {
            painter.circle_filled(pos(*center), *radius, color32(*color));
        }
        DrawCommand::Polygon {
            points,
            color,
            filled,
            thickness,
        } => {
            let points = points.iter().copied().map(pos).collect::<Vec<_>>();
            let stroke = Stroke::new(*thickness, color32(*color));
            if *filled {
                painter.add(egui::Shape::convex_polygon(points, color32(*color), stroke));
            } else {
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
    }
}

fn paint_avatar(
    painter: &egui::Painter,
    center: crate::shared::math::Vec2,
    radius: f32,
    texture: egui::TextureId,
) {
    const SEGMENTS: u32 = 24;
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: pos(center),
        uv: Pos2::new(0.5, 0.5),
        color: Color32::WHITE,
    });
    for index in 0..=SEGMENTS {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let x = angle.cos();
        let y = angle.sin();
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(center.x + x * radius, center.y + y * radius),
            uv: Pos2::new((x + 1.0) * 0.5, (y + 1.0) * 0.5),
            color: Color32::WHITE,
        });
    }
    for index in 0..SEGMENTS {
        mesh.indices.extend([0, index + 1, index + 2]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn pos(value: crate::shared::math::Vec2) -> Pos2 {
    Pos2::new(value.x, value.y)
}

fn color32(color: [u8; 4]) -> Color32 {
    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}

#[cfg(test)]
mod tests {
    use super::preferred_present_mode;

    #[test]
    fn overlay_prefers_immediate_present_without_fifo_backpressure() {
        let available = [
            wgpu::PresentMode::Fifo,
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::Mailbox,
        ];

        assert_eq!(
            preferred_present_mode(&available),
            wgpu::PresentMode::Immediate
        );
    }

    #[test]
    fn overlay_uses_immediate_when_mailbox_is_unavailable() {
        let available = [wgpu::PresentMode::Fifo, wgpu::PresentMode::Immediate];

        assert_eq!(
            preferred_present_mode(&available),
            wgpu::PresentMode::Immediate
        );
    }
}
