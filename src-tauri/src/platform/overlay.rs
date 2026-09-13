#![allow(non_upper_case_globals)]

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use egui::{
    ClippedPrimitive, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2,
    RawInput, Rect, Stroke, StrokeKind, TextureHandle,
};
use egui_wgpu::{Renderer, ScreenDescriptor};

use super::__world_overlay::WorldRenderer;
use super::exact_overlay::ExactRenderer;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont};

const __inter: &str = "inter";
const __inter_medium: &str = "inter_medium";

mod __images;
use __images::Images;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PaintSignature {
    commands: usize,
    hash: u64,
}

pub struct OverlayRenderReceipt {
    pub presented: bool,
    pub world_drawn: bool,
    pub phases: Option<[u64; 5]>,
}

fn phase_elapsed(started: &mut Option<Instant>) -> u64 {
    let Some(previous) = started.as_mut() else {
        return 0;
    };
    let now = Instant::now();
    let elapsed = now.saturating_duration_since(*previous);
    *previous = now;
    elapsed.as_micros().min(u64::MAX as u128) as u64
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            __inter,
            include_bytes!("../../assets/inter_variable.ttf").as_slice(),
        ),
        (
            __inter_medium,
            include_bytes!("../../assets/inter_medium.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    fonts
}

fn preferred_present_mode(available: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    [wgpu::PresentMode::Immediate, wgpu::PresentMode::Mailbox]
        .into_iter()
        .find(|mode| available.contains(mode))
        .unwrap_or(wgpu::PresentMode::Fifo)
}

fn device_errors(device: &wgpu::Device) -> Arc<OnceLock<String>> {
    let error = Arc::new(OnceLock::new());
    let lost = Arc::clone(&error);
    device.set_device_lost_callback(move |reason, message| {
        let _ = lost.set(format!("overlay GPU device lost ({reason:?}): {message}"));
    });
    let uncaptured = Arc::clone(&error);
    device.on_uncaptured_error(Box::new(move |value: wgpu::Error| {
        let _ = uncaptured.set(format!("overlay GPU error: {value}"));
    }));
    error
}

pub struct OverlayRenderer {
    _window: Arc<tauri::Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    device_error: Arc<OnceLock<String>>,
    config: wgpu::SurfaceConfiguration,
    context: Context,
    renderer: Renderer,
    exact_renderer: ExactRenderer,
    world_renderer: Option<WorldRenderer>,
    world_renderer_error: Option<String>,
    avatars: Images,
    paint_signature: Option<PaintSignature>,
    paint_size: (u32, u32),
    paint_pixels_per_point: f32,
    paint_jobs: Vec<ClippedPrimitive>,
}

impl OverlayRenderer {
    pub async fn new(window: Arc<tauri::Window>) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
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
                label: Some("a7omic overlay device"),
                ..Default::default()
            })
            .await
            .map_err(|error| error.to_string())?;
        let device_error = device_errors(&device);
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
        context.set_fonts(fonts());
        let renderer = Renderer::new(&device, format, None, 1, false);
        let exact_renderer = ExactRenderer::new(&device, format);
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let world_candidate = WorldRenderer::new(&device, format);
        let world_renderer_error = device
            .pop_error_scope()
            .await
            .map(|error| error.to_string());
        let world_renderer = world_renderer_error.is_none().then_some(world_candidate);
        if let Some(error) = device_error.get() {
            return Err(error.clone());
        }

        Ok(Self {
            _window: window,
            surface,
            device,
            queue,
            device_error,
            config,
            context,
            renderer,
            exact_renderer,
            world_renderer,
            world_renderer_error,
            avatars: Images::default(),
            paint_signature: None,
            paint_size: (0, 0),
            paint_pixels_per_point: 1.0,
            paint_jobs: Vec::new(),
        })
    }

    pub fn world_ready(&self) -> bool {
        self.world_renderer.is_some()
    }

    pub fn world_error(&self) -> Option<&str> {
        self.world_renderer_error.as_deref()
    }

    pub fn render(
        &mut self,
        frame: &RenderFrame,
        trace: bool,
        before_present: impl FnOnce(),
    ) -> Result<OverlayRenderReceipt, String> {
        if frame.exact_scene.is_none() {
            self.exact_renderer.deactivate();
        }
        if frame.world_scene.is_none()
            && let Some(renderer) = self.world_renderer.as_mut()
        {
            renderer.deactivate();
        }
        self.check_device()?;
        if frame.width == 0 || frame.height == 0 {
            return Ok(OverlayRenderReceipt {
                presented: false,
                world_drawn: false,
                phases: None,
            });
        }
        if self.config.width != frame.width || self.config.height != frame.height {
            self.config.width = frame.width;
            self.config.height = frame.height;
            self.surface.configure(&self.device, &self.config);
            self.check_device()?;
            self.paint_signature = None;
        }

        let mut phase_started = trace.then(Instant::now);
        let texture = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.check_device()?;
                self.surface.configure(&self.device, &self.config);
                self.check_device()?;
                self.paint_signature = None;
                return Ok(OverlayRenderReceipt {
                    presented: false,
                    world_drawn: false,
                    phases: None,
                });
            }
            Err(wgpu::SurfaceError::Timeout) => {
                return Ok(OverlayRenderReceipt {
                    presented: false,
                    world_drawn: false,
                    phases: None,
                });
            }
            Err(error) => return Err(error.to_string()),
        };
        let acquire_us = phase_elapsed(&mut phase_started);

        let images_changed = self.avatars.update(&self.context, frame);
        let signature = paint_signature(frame);
        let repaint = self.paint_signature != Some(signature)
            || self.paint_size != (frame.width, frame.height)
            || images_changed;
        let mut free_textures = Vec::new();
        let mut texture_upload_us = 0;
        let pixels_per_point = if repaint {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(frame.width as f32, frame.height as f32),
                )),
                ..Default::default()
            };
            let avatars = &self.avatars;
            let output = self.context.run(input, |context| {
                let painter = context.layer_painter(egui::LayerId::background());
                for command in &frame.commands {
                    paint(&painter, command, avatars);
                }
            });
            let mut upload_started =
                (trace && !output.textures_delta.set.is_empty()).then(Instant::now);
            for (id, delta) in &output.textures_delta.set {
                self.renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
            texture_upload_us = phase_elapsed(&mut upload_started);
            free_textures = output.textures_delta.free;
            let pixels_per_point = output.pixels_per_point;
            self.paint_jobs = self.context.tessellate(output.shapes, pixels_per_point);
            self.paint_signature = Some(signature);
            self.paint_size = (frame.width, frame.height);
            self.paint_pixels_per_point = pixels_per_point;
            pixels_per_point
        } else {
            self.paint_pixels_per_point
        };
        let descriptor = ScreenDescriptor {
            size_in_pixels: [frame.width, frame.height],
            pixels_per_point,
        };
        let paint_us = phase_elapsed(&mut phase_started).saturating_sub(texture_upload_us);

        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("a7omic overlay encoder"),
            });
        let exact_rendered = frame.exact_scene.as_ref().is_some_and(|scene| {
            self.exact_renderer.render(
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                scene,
                frame.width,
                frame.height,
            )
        });
        let world_rendered = match (&frame.world_scene, self.world_renderer.as_mut()) {
            (Some(scene), Some(renderer)) => renderer.render(
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                scene,
                frame.width,
                frame.height,
                exact_rendered,
            ),
            _ => false,
        };
        let command_buffers = if repaint {
            self.renderer.update_buffers(
                &self.device,
                &self.queue,
                &mut encoder,
                &self.paint_jobs,
                &descriptor,
            )
        } else {
            Vec::new()
        };
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic overlay pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if exact_rendered || world_rendered {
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
                .render(&mut pass.forget_lifetime(), &self.paint_jobs, &descriptor);
        }
        let commands = encoder.finish();
        let encode_us = phase_elapsed(&mut phase_started).saturating_add(texture_upload_us);
        self.queue
            .submit(command_buffers.into_iter().chain([commands]));
        let submit_us = phase_elapsed(&mut phase_started);
        self.check_device()?;
        before_present();
        self.check_device()?;
        // the planned display wait is not gpu presentation work.
        phase_started = trace.then(Instant::now);
        texture.present();
        let present_us = phase_elapsed(&mut phase_started);
        self.check_device()?;

        for id in free_textures {
            self.renderer.free_texture(&id);
        }
        Ok(OverlayRenderReceipt {
            presented: true,
            world_drawn: world_rendered,
            phases: trace.then_some([acquire_us, paint_us, encode_us, submit_us, present_us]),
        })
    }

    fn check_device(&self) -> Result<(), String> {
        match self.device_error.get() {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

fn paint_signature(frame: &RenderFrame) -> PaintSignature {
    let mut hasher = DefaultHasher::new();

    for command in &frame.commands {
        hash_command(command, &mut hasher);
    }

    PaintSignature {
        commands: frame.commands.len(),
        hash: hasher.finish(),
    }
}

fn hash_command(command: &DrawCommand, hasher: &mut impl Hasher) {
    match command {
        DrawCommand::TextLine {
            position,
            segments,
            size,
            font,
            centered,
            outline,
        } => {
            0_u8.hash(hasher);
            hash_vec2(*position, hasher);
            size.to_bits().hash(hasher);
            font.hash(hasher);
            centered.hash(hasher);
            outline.hash(hasher);
            segments.len().hash(hasher);
            for segment in segments {
                segment.text.hash(hasher);
                segment.color.hash(hasher);
            }
        }
        DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        } => {
            1_u8.hash(hasher);
            hash_vec2(*start, hasher);
            hash_vec2(*end, hasher);
            color.hash(hasher);
            thickness.to_bits().hash(hasher);
        }
        DrawCommand::Rect {
            min,
            max,
            color,
            thickness,
        } => {
            2_u8.hash(hasher);
            hash_vec2(*min, hasher);
            hash_vec2(*max, hasher);
            color.hash(hasher);
            thickness.to_bits().hash(hasher);
        }
        DrawCommand::FilledRoundedRect {
            min,
            max,
            radius,
            color,
        } => {
            3_u8.hash(hasher);
            hash_vec2(*min, hasher);
            hash_vec2(*max, hasher);
            radius.to_bits().hash(hasher);
            color.hash(hasher);
        }
        DrawCommand::FilledMesh {
            points,
            indices,
            color,
        } => {
            4_u8.hash(hasher);
            points.len().hash(hasher);
            for point in points {
                hash_vec2(*point, hasher);
            }
            indices.hash(hasher);
            color.hash(hasher);
        }
        DrawCommand::AvatarCircle {
            center,
            radius,
            alpha,
            image,
            fallback_color,
        } => {
            5_u8.hash(hasher);
            hash_vec2(*center, hasher);
            radius.to_bits().hash(hasher);
            alpha.hash(hasher);
            image.as_ref().map(|image| image.key).hash(hasher);
            fallback_color.hash(hasher);
        }
        DrawCommand::TextureRect {
            min,
            max,
            alpha,
            radius,
            image,
        } => {
            6_u8.hash(hasher);
            hash_vec2(*min, hasher);
            hash_vec2(*max, hasher);
            alpha.hash(hasher);
            radius.to_bits().hash(hasher);
            image.key.hash(hasher);
        }
        DrawCommand::Circle {
            center,
            radius,
            color,
            thickness,
        } => {
            7_u8.hash(hasher);
            hash_vec2(*center, hasher);
            radius.to_bits().hash(hasher);
            color.hash(hasher);
            thickness.to_bits().hash(hasher);
        }
        DrawCommand::FilledCircle {
            center,
            radius,
            color,
        } => {
            8_u8.hash(hasher);
            hash_vec2(*center, hasher);
            radius.to_bits().hash(hasher);
            color.hash(hasher);
        }
        DrawCommand::Polygon {
            points,
            color,
            filled,
            thickness,
        } => {
            9_u8.hash(hasher);
            points.len().hash(hasher);
            for point in points {
                hash_vec2(*point, hasher);
            }
            color.hash(hasher);
            filled.hash(hasher);
            thickness.to_bits().hash(hasher);
        }
    }
}

fn hash_vec2(value: crate::shared::shared_math::Vec2, hasher: &mut impl Hasher) {
    value.x.to_bits().hash(hasher);
    value.y.to_bits().hash(hasher);
}

mod paint;
use paint::paint;

#[cfg(test)]
#[path = "overlay/__text_tests.rs"]
mod text_tests;

#[cfg(test)]
#[path = "overlay/__error_tests.rs"]
mod error_tests;

#[cfg(test)]
mod __icon_tests;
