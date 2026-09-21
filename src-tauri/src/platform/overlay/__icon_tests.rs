use super::*;
use crate::shared::render::icons;
use crate::shared::shared_math::Vec2;

#[test]
fn central_icons_keep_their_svg_details_on_the_gpu() {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let width = 1152;
        let height = 224;
        let context = Context::default();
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
                let shapes = [
                    icons::pallet,
                    icons::window,
                    icons::user,
                    icons::hook,
                    icons::door,
                    icons::bolt,
                    icons::heart,
                    icons::broken_heart,
                    icons::compass_pointer,
                ];
                for (column, shape) in shapes.into_iter().enumerate() {
                    for (y, size) in [(24.0, 12.0), (64.0, 24.0), (152.0, 96.0)] {
                        let mesh = shape(
                            Vec2 {
                                x: column as f32 * 128.0 + 64.0,
                                y,
                            },
                            size,
                        );
                        paint(
                            &painter,
                            &DrawCommand::FilledMesh {
                                points: mesh.points,
                                indices: mesh.indices,
                                color: [255; 4],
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
            label: Some("centralicons regression"),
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
                label: Some("centralicons regression"),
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
            label: Some("centralicons pixels"),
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

        let filled = |column: u32, x: f32, y: f32| {
            let x = column * 128 + (64.0 + (x - 12.0) * 4.0) as u32;
            let y = (152.0 + (y - 12.0) * 4.0) as u32;
            pixels[((y * width + x) * 4) as usize] > 200
        };
        for (x, y) in [(7.0, 7.0), (17.0, 7.0), (7.0, 17.0), (17.0, 17.0)] {
            assert!(
                filled(0, x, y),
                "pallet panel is missing from the GPU render"
            );
        }
        assert!(!filled(0, 12.0, 12.0));
        assert!(filled(1, 3.75, 12.0));
        assert!(!filled(1, 5.25, 8.75));
        assert!(filled(1, 7.5, 7.25));
        assert!(filled(2, 12.0, 7.25));
        assert!(filled(2, 12.0, 18.0));
        assert!(!filled(3, 9.25, 5.75));
        assert!(filled(3, 9.25, 16.0));

        if std::env::var_os("A7OMIC_ICON_REPORT").is_some() {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap();
            let output = root.join("work/central_icons_gpu.png");
            image::save_buffer(output, &pixels, width, height, image::ColorType::Rgba8).unwrap();
        }
    });
}
