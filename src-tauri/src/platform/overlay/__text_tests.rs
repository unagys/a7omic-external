use super::*;
use crate::shared::frame::TextSegment;
use crate::shared::shared_math::Vec2;

fn context() -> Context {
    let context = Context::default();
    context.set_fonts(fonts());
    context
}

#[test]
#[ignore = "manual label preparation timing; not a live cadence gate"]
fn moving_label_timing() {
    let context = context();
    let avatars = Images::default();
    let mut labels = (0..64)
        .map(|index| DrawCommand::TextLine {
            position: Vec2 {
                x: 180.0 + (index % 8) as f32 * 260.0,
                y: 100.0 + (index / 8) as f32 * 120.0,
            },
            segments: vec![
                TextSegment {
                    text: format!("Generator {index} "),
                    color: [100, 210, 250, 255],
                },
                TextSegment {
                    text: "42 m".into(),
                    color: [220, 230, 240, 255],
                },
            ],
            size: 13.0,
            font: TextFont::InterMedium,
            centered: true,
            outline: true,
        })
        .collect::<Vec<_>>();
    let mut samples = Vec::new();
    for frame in 0..160 {
        for label in &mut labels {
            if let DrawCommand::TextLine { position, .. } = label {
                position.x += 0.3;
                position.y += 0.1;
            }
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(2560.0, 1440.0))),
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let output = context.run(input, |context| {
            let painter = context.layer_painter(egui::LayerId::background());
            for label in &labels {
                paint(&painter, label, &avatars);
            }
        });
        let jobs = context.tessellate(output.shapes, output.pixels_per_point);
        assert!(!jobs.is_empty());
        if frame >= 32 {
            samples.push(started.elapsed().as_micros());
        }
    }
    samples.sort_unstable();
    eprintln!(
        "moving labels CPU: p50={}us p95={}us, 64 labels, 128 frames",
        samples[64], samples[121]
    );
}

#[test]
#[ignore = "manual native text raster preview"]
fn label_preview() {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let width = 768;
        let height = 240;
        let context = context();
        let images = Images::default();
        let mut renderer = Renderer::new(&device, format, None, 1, false);
        let output = context.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(width as f32, height as f32),
                )),
                ..Default::default()
            },
            |context| {
                let painter = context.layer_painter(egui::LayerId::background());
                for (row, size) in [12.0, 13.0, 14.0, 16.0].into_iter().enumerate() {
                    for (column, outline) in [true, false].into_iter().enumerate() {
                        paint(
                            &painter,
                            &DrawCommand::TextLine {
                                position: Vec2 {
                                    x: 24.0 + column as f32 * 380.0,
                                    y: 40.0 + row as f32 * 50.0,
                                },
                                segments: vec![
                                    TextSegment {
                                        text: "Generator 87% ".into(),
                                        color: [120, 220, 250, 255],
                                    },
                                    TextSegment {
                                        text: "42 m".into(),
                                        color: [255; 4],
                                    },
                                ],
                                size,
                                font: TextFont::InterMedium,
                                centered: false,
                                outline,
                            },
                            &images,
                        );
                    }
                }
            },
        );
        for (id, delta) in &output.textures_delta.set {
            renderer.update_texture(&device, &queue, *id, delta);
        }
        let jobs = context.tessellate(output.shapes, output.pixels_per_point);
        let descriptor = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: 1.0,
        };
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("text raster preview"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = color.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        let buffers = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &descriptor);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("text raster preview"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.025,
                            g: 0.025,
                            b: 0.025,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            renderer.render(&mut pass.forget_lifetime(), &jobs, &descriptor);
        }
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text raster pixels"),
            size: u64::from(width * height * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(buffers.into_iter().chain([encoder.finish()]));
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap()
            });
        device.poll(wgpu::PollType::wait()).unwrap();
        receiver.recv().unwrap().unwrap();
        let pixels = readback.slice(..).get_mapped_range().to_vec();
        readback.unmap();

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let name =
            std::env::var("A7OMIC_TEXT_REPORT").unwrap_or_else(|_| "esp_text_gpu.png".into());
        let name = std::path::Path::new(&name).file_name().unwrap();
        let output = root.join("work").join(name);
        image::save_buffer(&output, &pixels, width, height, image::ColorType::Rgba8).unwrap();
        eprintln!("text raster preview: {}", output.display());
    });
}
