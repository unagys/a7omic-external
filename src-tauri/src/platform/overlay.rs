#![allow(non_upper_case_globals)]

use std::sync::Arc;

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, RawInput, Rect, Stroke,
    StrokeKind,
};
use egui_wgpu::{Renderer, ScreenDescriptor};

use crate::shared::frame::{DrawCommand, RenderFrame, TextFont};

const __inter: &str = "inter";

pub struct OverlayRenderer {
    _window: Arc<tauri::Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    context: Context,
    renderer: Renderer,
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
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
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

        Ok(Self {
            _window: window,
            surface,
            device,
            queue,
            config,
            context,
            renderer,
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
        let output = self.context.run(input, |context| {
            let painter = context.layer_painter(egui::LayerId::background());
            for command in &frame.commands {
                paint(&painter, command);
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
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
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
}

fn paint(painter: &egui::Painter, command: &DrawCommand) {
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
        DrawCommand::Polyline {
            points,
            color,
            thickness,
        } => {
            painter.add(egui::Shape::line(
                points.iter().copied().map(pos).collect(),
                Stroke::new(*thickness, color32(*color)),
            ));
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
        DrawCommand::FilledRect { min, max, color } => {
            painter.rect_filled(
                Rect::from_two_pos(pos(*min), pos(*max)),
                0.0,
                color32(*color),
            );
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

fn pos(value: crate::shared::math::Vec2) -> Pos2 {
    Pos2::new(value.x, value.y)
}

fn color32(color: [u8; 4]) -> Color32 {
    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}
