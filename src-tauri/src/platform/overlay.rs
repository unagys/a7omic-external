#![allow(non_upper_case_globals)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, RawInput, Rect, Stroke,
    StrokeKind, TextureHandle, TextureOptions,
};
use egui_wgpu::{Renderer, ScreenDescriptor};

use super::exact_overlay::ExactRenderer;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont};

mod __composition;
use __composition::Composition;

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
    composition: Option<Composition>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    context: Context,
    renderer: Renderer,
    exact_renderer: ExactRenderer,
    avatars: HashMap<u64, TextureHandle>,
    timings: [Duration; 5],
}

impl OverlayRenderer {
    pub async fn new(window: Arc<tauri::Window>) -> Result<Self, String> {
        if let Some(backends) = wgpu::Backends::from_env() {
            return Self::with_backend(window, backends).await;
        }
        match Self::with_backend(window.clone(), wgpu::Backends::DX12).await {
            Ok(renderer) => Ok(renderer),
            Err(error) => {
                eprintln!("[overlay] DirectComposition unavailable: {error}; trying Vulkan");
                Self::with_backend(window, wgpu::Backends::VULKAN).await
            }
        }
    }

    async fn with_backend(
        window: Arc<tauri::Window>,
        backends: wgpu::Backends,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let composition = (backends == wgpu::Backends::DX12)
            .then(|| Composition::new(&window))
            .transpose()?;
        let surface = if let Some(composition) = &composition {
            composition.surface(&instance)?
        } else {
            instance
                .create_surface(window.clone())
                .map_err(|error| error.to_string())?
        };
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
        if let Some(composition) = &composition {
            composition.commit()?;
        }
        eprintln!(
            "[overlay] adapter={:?} present_mode={:?} maximum_frame_latency={}",
            adapter.get_info(),
            config.present_mode,
            config.desired_maximum_frame_latency
        );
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
            composition,
            device,
            queue,
            config,
            context,
            renderer,
            exact_renderer,
            avatars: HashMap::new(),
            timings: [Duration::ZERO; 5],
        })
    }

    pub fn render(&mut self, frame: &RenderFrame) -> Result<bool, String> {
        let started = Instant::now();
        self.timings = [Duration::ZERO; 5];
        if frame.width == 0 || frame.height == 0 {
            return Ok(false);
        }
        if self.config.width != frame.width || self.config.height != frame.height {
            self.config.width = frame.width;
            self.config.height = frame.height;
            self.surface.configure(&self.device, &self.config);
            if let Some(composition) = &self.composition {
                composition.commit()?;
            }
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

        self.timings[0] = started.elapsed();
        let acquired = Instant::now();
        let texture = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                if let Some(composition) = &self.composition {
                    composition.commit()?;
                }
                return Ok(false);
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(false),
            Err(error) => return Err(error.to_string()),
        };
        self.timings[1] = acquired.elapsed();
        let encoded = Instant::now();
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("fatomic overlay encoder"),
            });
        let exact_rendered = if let Some(scene) = &frame.exact_scene {
            self.exact_renderer.render(
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                scene,
                frame.width,
                frame.height,
            )
        } else {
            self.exact_renderer.deactivate();
            false
        };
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
        self.timings[2] = encoded.elapsed();
        let submitted = Instant::now();
        self.queue
            .submit(command_buffers.into_iter().chain([encoder.finish()]));
        self.timings[3] = submitted.elapsed();
        let presented = Instant::now();
        texture.present();
        self.timings[4] = presented.elapsed();

        for id in &output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        Ok(true)
    }

    pub(crate) fn timings(&self) -> [Duration; 5] {
        self.timings
    }

    pub(crate) fn native_pacing(&self) -> bool {
        // wgpu's dx12 acquire waits on the frame-latency handle with latency set to one.
        self.composition.is_some()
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

mod paint;
use paint::paint;
