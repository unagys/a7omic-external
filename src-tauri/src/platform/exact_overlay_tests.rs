use std::collections::HashSet;
use std::sync::Arc;

use super::*;
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::Vec3;

#[test]
fn replaced_render_bundles_release_gpu_resources() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, _) = adapter.request_device(&Default::default()).await.unwrap();
        let baseline = instance
            .generate_report()
            .unwrap()
            .hub
            .render_bundles
            .num_kept_from_user;
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let static_buffers = instance
            .generate_report()
            .unwrap()
            .hub
            .buffers
            .num_kept_from_user;
        for generation in 0..128 {
            let scene = ExactScene {
                view_projection: identity(),
                depth_meshes: Arc::from([DepthMesh {
                    vertices: Arc::from([
                        Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.5,
                        },
                        Vec3 {
                            x: 0.5,
                            y: 0.0,
                            z: 0.5,
                        },
                        Vec3 {
                            x: 0.0,
                            y: 0.5,
                            z: 0.5,
                        },
                    ]),
                    indices: Arc::from([0, 1, 2]),
                    model: identity(),
                }]),
                avatars: Arc::from([]),
            };
            renderer.prepare_depth(&device, &scene);
            renderer.prepare_bundles(&device);
            if generation == 0 {
                assert!(
                    instance
                        .generate_report()
                        .unwrap()
                        .hub
                        .buffers
                        .num_kept_from_user
                        > static_buffers
                );
            }
            let retained = instance
                .generate_report()
                .unwrap()
                .hub
                .render_bundles
                .num_kept_from_user;
            assert_eq!(
                retained,
                baseline + 4,
                "old depth bundle survived generation {generation}"
            );
        }
        renderer.deactivate();
        renderer.deactivate();
        device.poll(wgpu::PollType::wait()).unwrap();
        let released = instance.generate_report().unwrap().hub;

        assert_eq!(released.render_bundles.num_kept_from_user, baseline);
        assert_eq!(released.buffers.num_kept_from_user, static_buffers);
        assert!(renderer.depth_uploads.is_empty());
        assert_eq!(renderer.depth_signatures.capacity(), 0);
        assert!(renderer.depth_source.is_empty());
        assert!(renderer.target_uploads.is_empty());
        assert!(renderer.uploads.buffer.is_none());
        drop(renderer);
        device.poll(wgpu::PollType::wait()).unwrap();
        assert_eq!(
            instance
                .generate_report()
                .unwrap()
                .hub
                .render_bundles
                .num_kept_from_user,
            baseline
        );
    });
}

#[test]
#[ignore = "manual CPU upload timing; not a live presentation acceptance test"]
fn moving_avatar_upload_timing() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut avatars = (0..32)
            .map(|_| SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-0.5, -0.5, 0.5),
                    skin_vertex(0.5, -0.5, 0.5),
                    skin_vertex(0.0, 0.5, 0.5),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity(); 16]),
                model: identity(),
                occluded_color: [255, 64, 32, 255],
                style: ExactMeshStyle::Silhouette,
            })
            .collect::<Vec<_>>();
        let mut samples = Vec::new();
        for frame in 0..160 {
            for mesh in &mut avatars {
                mesh.model.data[3] = frame as f32 * 0.001;
                Arc::make_mut(&mut mesh.bones)[0].data[7] = frame as f32 * 0.001;
            }
            let scene = ExactScene {
                view_projection: identity(),
                depth_meshes: Arc::from([]),
                avatars: Arc::from(avatars.clone()),
            };
            let started = std::time::Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            renderer.prepare_targets(&device, &queue, &scene);
            renderer.uploads.flush(&device, &queue, &mut encoder);
            if frame >= 32 {
                samples.push(started.elapsed().as_micros());
            }
            queue.submit([encoder.finish()]);
            device.poll(wgpu::PollType::wait()).unwrap();
        }
        samples.sort_unstable();
        eprintln!(
            "avatar upload CPU: p50={}us p95={}us, 32 moving meshes, 128 measured frames",
            samples[64], samples[121]
        );
    });
}

#[test]
#[ignore = "manual render encoding timing; not a live presentation acceptance test"]
fn moving_avatar_render_timing() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = ExactRenderer::new(&device, format);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("exact render timing"),
            size: wgpu::Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = color.create_view(&Default::default());
        let mut avatars = (0..32)
            .map(|_| SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-0.5, -0.5, 0.5),
                    skin_vertex(0.5, -0.5, 0.5),
                    skin_vertex(0.0, 0.5, 0.5),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity(); 16]),
                model: identity(),
                occluded_color: [255, 64, 32, 255],
                style: ExactMeshStyle::Silhouette,
            })
            .collect::<Vec<_>>();
        let depth = Arc::from([DepthMesh {
            vertices: Arc::from([
                crate::shared::shared_math::Vec3 {
                    x: -1.0,
                    y: -1.0,
                    z: 0.8,
                },
                crate::shared::shared_math::Vec3 {
                    x: 1.0,
                    y: -1.0,
                    z: 0.8,
                },
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.8,
                },
            ]),
            indices: Arc::from([0, 1, 2]),
            model: identity(),
        }]);
        let mut samples = Vec::new();
        for frame in 0..160 {
            for mesh in &mut avatars {
                mesh.model.data[3] = frame as f32 * 0.001;
                Arc::make_mut(&mut mesh.bones)[0].data[7] = frame as f32 * 0.001;
            }
            let scene = ExactScene {
                view_projection: identity(),
                depth_meshes: Arc::clone(&depth),
                avatars: Arc::from(avatars.clone()),
            };
            let mut encoder = device.create_command_encoder(&Default::default());
            let started = std::time::Instant::now();
            assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 128, 128));
            let commands = encoder.finish();
            if frame >= 32 {
                samples.push(started.elapsed().as_micros());
            }
            queue.submit([commands]);
            device.poll(wgpu::PollType::wait()).unwrap();
        }
        samples.sort_unstable();
        eprintln!(
            "avatar render CPU: p50={}us p95={}us, 32 moving meshes, 128 measured frames",
            samples[64], samples[121]
        );
    });
}

#[test]
fn exact_world_depth_preserves_independent_chunk_uploads() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        let (device, _) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mesh = DepthMesh {
            vertices: Arc::from([
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.5,
                },
                crate::shared::shared_math::Vec3 {
                    x: 0.5,
                    y: 0.0,
                    z: 0.5,
                },
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: 0.5,
                    z: 0.5,
                },
            ]),
            indices: Arc::from([0, 1, 2]),
            model: identity(),
        };
        let mut moved = mesh.clone();
        moved.model.data[3] = 1.0;
        let mut scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([mesh, moved]),
            avatars: Arc::from([]),
        };

        renderer.prepare_depth(&device, &scene);

        assert_eq!(renderer.depth_signatures.len(), 2);
        assert_eq!(renderer.depth_uploads.len(), 2);
        assert_eq!(
            renderer
                .depth_uploads
                .iter()
                .map(|upload| upload.index_count)
                .sum::<u32>(),
            6
        );

        let signatures = renderer.depth_signatures.clone();
        scene.depth_meshes =
            Arc::from([scene.depth_meshes[1].clone(), scene.depth_meshes[0].clone()]);
        renderer.prepare_depth(&device, &scene);

        assert_eq!(renderer.depth_signatures, signatures);
    });
}

#[test]
fn gpu_pipelines_compile() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, _) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("a7omic exact renderer test"),
                ..Default::default()
            })
            .await
            .unwrap();
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let _renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        if let Some(error) = device.pop_error_scope().await {
            panic!("exact renderer validation failed: {error}");
        }
    });
}

#[test]
fn gpu_depth_and_skin_passes_encode() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic exact renderer color test"),
            size: wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from([
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: -1.0,
                        z: 0.5,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: -1.0,
                        z: 0.5,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 0.0,
                        y: 1.0,
                        z: 0.5,
                    },
                ]),
                indices: Arc::from([0, 1, 2]),
                model: identity(),
            }]),
            avatars: Arc::from([SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-1.0, -1.0, 0.8),
                    skin_vertex(1.0, -1.0, 0.8),
                    skin_vertex(0.0, 1.0, 0.8),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [255, 255, 255, 192],
                style: crate::shared::frame::ExactMeshStyle::OccludedFill,
            }]),
        };
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 16, 16));
        queue.submit([encoder.finish()]);
        if let Some(error) = device.pop_error_scope().await {
            panic!("exact renderer pass failed: {error}");
        }
    });
}

#[test]
fn visible_exact_mesh_stays_transparent() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic visible exact target test"),
            size: wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([]),
            avatars: Arc::from([SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-1.0, -1.0, 0.5),
                    skin_vertex(1.0, -1.0, 0.5),
                    skin_vertex(0.0, 1.0, 0.5),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [0, 255, 0, 255],
                style: crate::shared::frame::ExactMeshStyle::OccludedFill,
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic visible exact target readback"),
            size: 16 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 16, 16));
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
                    bytes_per_row: Some(256),
                    rows_per_image: Some(16),
                },
            },
            wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait()).unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = readback.slice(..).get_mapped_range();
        let colored = bytes.chunks_exact(4).filter(|pixel| pixel[3] != 0).count();

        assert_eq!(colored, 0, "visible exact target leaked {colored} pixels");
    });
}

#[test]
fn silhouette_glow_keeps_the_avatar_interior_transparent() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic silhouette glow test"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([]),
            avatars: Arc::from([SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex_with_normal(-0.45, -0.45, 0.5, [-0.7, -0.7, 0.0]),
                    skin_vertex_with_normal(0.45, -0.45, 0.5, [0.7, -0.7, 0.0]),
                    skin_vertex_with_normal(0.0, 0.45, 0.5, [0.0, 1.0, 0.0]),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [85, 230, 234, 255],
                style: ExactMeshStyle::SilhouetteGlow,
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic silhouette glow readback"),
            size: 64 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());

        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 64, 64));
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
                    bytes_per_row: Some(256),
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait()).unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = readback.slice(..).get_mapped_range();
        let colored = bytes.chunks_exact(4).filter(|pixel| pixel[3] != 0).count();
        let center_alpha = bytes[32 * 256 + 32 * 4 + 3];

        assert!(colored > 0, "silhouette glow produced no visible ring");
        assert_eq!(
            center_alpha, 0,
            "silhouette glow filled the avatar interior"
        );
    });
}

#[test]
fn exact_mesh_in_front_of_wall_stays_transparent() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic exact target in front of wall test"),
            size: wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from([
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: -1.0,
                        z: 0.2,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: -1.0,
                        z: 0.2,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 0.2,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: 1.0,
                        z: 0.2,
                    },
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3]),
                model: identity(),
            }]),
            avatars: Arc::from([SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-1.0, -1.0, 0.5),
                    skin_vertex(1.0, -1.0, 0.5),
                    skin_vertex(0.0, 1.0, 0.5),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [255, 0, 0, 255],
                style: crate::shared::frame::ExactMeshStyle::OccludedFill,
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic exact target in front of wall readback"),
            size: 16 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 16, 16));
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
                    bytes_per_row: Some(256),
                    rows_per_image: Some(16),
                },
            },
            wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait()).unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = readback.slice(..).get_mapped_range();
        let colored = bytes.chunks_exact(4).filter(|pixel| pixel[3] != 0).count();

        assert_eq!(
            colored, 0,
            "exact target in front of wall leaked {colored} pixels"
        );
    });
}

#[test]
fn occluded_surfaces_keep_3d_depth_shading() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic exact shading test"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from([
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: -1.0,
                        z: 1.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: -1.0,
                        z: 1.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: 1.0,
                        z: 1.0,
                    },
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3]),
                model: identity(),
            }]),
            avatars: Arc::from([SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-0.9, -0.8, 0.5),
                    skin_vertex(-0.1, -0.8, 0.5),
                    skin_vertex(-0.5, 0.8, 0.5),
                    skin_vertex(0.1, -0.8, 0.2),
                    skin_vertex(0.9, -0.8, 0.8),
                    skin_vertex(0.5, 0.8, 0.5),
                ]),
                indices: Arc::from([0, 1, 2, 3, 4, 5]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [255, 64, 32, 255],
                style: crate::shared::frame::ExactMeshStyle::OccludedFill,
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic exact shading readback"),
            size: 64 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 64, 64));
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
                    bytes_per_row: Some(256),
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
        device.poll(wgpu::PollType::wait()).unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = readback.slice(..).get_mapped_range();
        let colors = bytes
            .chunks_exact(4)
            .filter(|pixel| pixel[3] != 0)
            .map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect::<HashSet<_>>();

        assert!(
            colors.len() >= 2,
            "tilted 3d surfaces collapsed to one flat color: {colors:?}"
        );
    });
}

#[test]
fn invalid_triangle_indices_fail_closed() {
    assert_eq!(valid_mesh(3, &[0, 1, 3]), None);
    assert_eq!(valid_mesh(3, &[0, 1, 2]), Some(()));
}

#[test]
fn silhouettes_keep_outlines_while_only_hidden_fronts_receive_fill() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("quiet silhouette regression"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = SkinnedMesh {
            vertices: Arc::from([
                skin_vertex_with_normal(-0.5, -0.5, 0.5, [-0.7, -0.7, 0.0]),
                skin_vertex_with_normal(0.5, -0.5, 0.5, [0.7, -0.7, 0.0]),
                skin_vertex_with_normal(0.5, 0.5, 0.5, [0.7, 0.7, 0.0]),
                skin_vertex_with_normal(-0.5, 0.5, 0.5, [-0.7, 0.7, 0.0]),
            ]),
            indices: Arc::from([0, 1, 2, 0, 2, 3]),
            bones: Arc::from([identity()]),
            model: identity(),
            occluded_color: [85, 230, 234, 255],
            style: ExactMeshStyle::Silhouette,
        };
        let wall = DepthMesh {
            vertices: Arc::from([
                crate::shared::shared_math::Vec3 {
                    x: -1.0,
                    y: -1.0,
                    z: 0.75,
                },
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: -1.0,
                    z: 0.75,
                },
                crate::shared::shared_math::Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.75,
                },
                crate::shared::shared_math::Vec3 {
                    x: -1.0,
                    y: 1.0,
                    z: 0.75,
                },
            ]),
            indices: Arc::from([2, 1, 0, 3, 2, 0]),
            model: identity(),
        };
        let mut front = target.clone();
        front.vertices = Arc::from(
            front
                .vertices
                .iter()
                .copied()
                .map(|mut vertex| {
                    vertex.position[2] = 0.9;
                    vertex
                })
                .collect::<Vec<_>>(),
        );
        for (step, (wall_present, front_visible, outline_only, distant)) in [
            (false, false, false, false),
            (true, false, false, false),
            (true, true, false, false),
            (true, true, false, false),
            (true, false, true, false),
            (true, true, true, false),
            (false, false, true, false),
            (true, false, false, false),
            (true, false, false, true),
            (true, true, false, true),
            (true, false, true, true),
            (false, false, false, true),
        ]
        .into_iter()
        .enumerate()
        {
            let mut avatars = vec![target.clone()];
            if front_visible {
                avatars.push(front.clone());
                if step % 2 != 0 {
                    avatars.reverse();
                }
            }
            let tint = if step % 2 == 0 {
                [85, 230, 234, 255]
            } else {
                [234, 110, 85, 255]
            };
            for avatar in &mut avatars {
                avatar.occluded_color = tint;
                avatar.model.data[3] = if step % 2 == 0 { 0.0 } else { 0.0625 };
            }
            if outline_only {
                for avatar in &mut avatars {
                    avatar.style = ExactMeshStyle::Outline;
                }
            }
            let mut matrix = identity();
            if distant {
                let target_depth = 0.1 / 500.0;
                let wall_depth = 0.1 / 490.0;
                matrix.data[10] = (wall_depth - target_depth) / 0.25;
                matrix.data[11] = target_depth - 0.5 * matrix.data[10];
            }
            let scene = ExactScene {
                view_projection: matrix,
                depth_meshes: if wall_present {
                    Arc::from([wall.clone()])
                } else {
                    Arc::from([])
                },
                avatars: Arc::from(avatars),
            };
            for repeat in 0..4 {
                let readback = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("quiet silhouette pixels"),
                    size: 64 * 256,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let view = color.create_view(&Default::default());
                let mut encoder = device.create_command_encoder(&Default::default());
                assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 64, 64));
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
                            bytes_per_row: Some(256),
                            rows_per_image: Some(64),
                        },
                    },
                    wgpu::Extent3d {
                        width: 64,
                        height: 64,
                        depth_or_array_layers: 1,
                    },
                );
                queue.submit([encoder.finish()]);
                let (sender, receiver) = std::sync::mpsc::sync_channel(1);
                readback
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| {
                        sender.send(result).unwrap();
                    });
                device.poll(wgpu::PollType::wait()).unwrap();
                receiver.recv().unwrap().unwrap();
                let pixels = readback.slice(..).get_mapped_range();
                let pixel = |x: usize, y: usize| &pixels[y * 256 + x * 4..y * 256 + x * 4 + 4];
                assert_eq!(pixel(40, 32)[3], 0, "visible half was filled");
                assert_eq!(
                    pixel(31, 32)[3],
                    if wall_present && !front_visible && !outline_only {
                        20
                    } else {
                        0
                    }
                );
                assert_eq!(pixel(32, 32)[3], 0, "fill crossed the exact wall edge");
                if wall_present && !front_visible {
                    assert!(
                        (0..64).any(|y| (0..32).any(|x| pixel(x, y) == tint)),
                        "the wall hid the silhouette outline at step {step}, stationary frame {repeat}"
                    );
                }
                assert!(
                    pixels.chunks_exact(4).any(|pixel| pixel == tint),
                    "outline was shaded or missing at step {step}, stationary frame {repeat}"
                );
                assert_eq!(pixel(11, 32)[3], 0, "wide glow leaked outside the outline");
            }
        }
    });
}

#[test]
fn invalid_skin_joint_fails_closed() {
    let mut vertex = skin_vertex(0.0, 0.0, 0.0);
    vertex.joints[0] = 1;
    let mesh = SkinnedMesh {
        vertices: Arc::from([vertex, vertex, vertex]),
        indices: Arc::from([0, 1, 2]),
        bones: Arc::from([identity()]),
        model: identity(),
        occluded_color: [255; 4],
        style: crate::shared::frame::ExactMeshStyle::OccludedFill,
    };

    assert!(!valid_target(&mesh));
}

#[test]
fn reused_avatar_upload_checks_new_poses_and_replaced_geometry() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mesh = SkinnedMesh {
            vertices: Arc::from([
                skin_vertex(-1.0, -1.0, 0.5),
                skin_vertex(1.0, -1.0, 0.5),
                skin_vertex(0.0, 1.0, 0.5),
            ]),
            indices: Arc::from([0, 1, 2]),
            bones: Arc::from([identity()]),
            model: identity(),
            occluded_color: [255; 4],
            style: ExactMeshStyle::Silhouette,
        };
        let mut scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([]),
            avatars: Arc::from([mesh.clone()]),
        };
        renderer.prepare_targets(&device, &queue, &scene);
        let preparations = renderer.target_preparations;
        assert_eq!(renderer.target_uploads.len(), 1);
        renderer.prepare_targets(&device, &queue, &scene);
        assert_eq!(
            renderer.target_preparations, preparations,
            "the same avatar snapshot was rescanned"
        );
        renderer.prepare_bundles(&device);
        let avatar_bundle = renderer.avatar_bundle.clone();
        let fill_bundle = renderer.fill_bundle.clone();
        Arc::make_mut(&mut scene.avatars)[0].model.data[3] = 2.0;
        renderer.prepare_targets(&device, &queue, &scene);
        assert_eq!(
            renderer.target_preparations,
            preparations + 1,
            "Arc COW pose was skipped"
        );
        assert_eq!(renderer.target_uploads.len(), 1);
        assert_eq!(renderer.target_uploads[0].occluded.value.model[12], 2.0);
        renderer.prepare_bundles(&device);
        assert_eq!(renderer.avatar_bundle, avatar_bundle);
        assert_eq!(renderer.fill_bundle, fill_bundle);
        renderer.resize_depth(&device, 64, 64);
        renderer.prepare_bundles(&device);
        assert_eq!(renderer.avatar_bundle, avatar_bundle);
        assert_ne!(renderer.fill_bundle, fill_bundle);
        assert!(Arc::ptr_eq(
            &renderer.target_uploads[0].source_vertices,
            &mesh.vertices
        ));
        let mut restyled = scene.avatars[0].clone();

        restyled.style = ExactMeshStyle::Outline;
        scene.avatars = Arc::from([restyled]);
        renderer.prepare_targets(&device, &queue, &scene);
        assert_eq!(renderer.target_uploads[0].style, ExactMeshStyle::Outline);
        assert!(renderer.avatar_bundle.is_none());
        assert!(renderer.front_bundle.is_none());
        assert!(renderer.fill_bundle.is_none());
        renderer.prepare_bundles(&device);
        let mut invalid = mesh.clone();
        Arc::make_mut(&mut invalid.bones)[0].data[0] = f32::NAN;
        scene.avatars = Arc::from([invalid]);
        renderer.prepare_targets(&device, &queue, &scene);
        assert!(renderer.target_uploads.is_empty());
        assert!(renderer.avatar_bundle.is_none());
        assert!(renderer.front_bundle.is_none());
        assert!(renderer.fill_bundle.is_none());
        scene.avatars = Arc::from([mesh.clone()]);
        renderer.prepare_targets(&device, &queue, &scene);
        let mut invalid = mesh;
        Arc::make_mut(&mut invalid.vertices)[0].joints[0] = 1;
        scene.avatars = Arc::from([invalid]);
        renderer.prepare_targets(&device, &queue, &scene);
        assert!(renderer.target_uploads.is_empty());
    });
}

#[test]
fn row_major_matrices_are_transposed_for_wgsl() {
    let matrix = Mat4 {
        data: [
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
        ],
    };
    assert_eq!(
        gpu_matrix(matrix),
        [
            1.0, 5.0, 9.0, 13.0, 2.0, 6.0, 10.0, 14.0, 3.0, 7.0, 11.0, 15.0, 4.0, 8.0, 12.0, 16.0,
        ]
    );
}

#[test]
fn native_avatar_cache_preserves_geometry_through_roster_changes() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let meshes = (0..4)
            .map(|_| SkinnedMesh {
                vertices: Arc::from([
                    skin_vertex(-1.0, -1.0, 0.5),
                    skin_vertex(1.0, -1.0, 0.5),
                    skin_vertex(0.0, 1.0, 0.5),
                ]),
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [255; 4],
                style: ExactMeshStyle::Silhouette,
            })
            .collect::<Vec<_>>();
        let cases = [
            vec![3, 0, 1, 2, 0],
            vec![0, 3, 1, 2, 0],
            vec![1, 2, 0],
            vec![2, 0, 1, 0],
            vec![0, 1, 2, 0],
            [vec![3; 32], vec![0, 1, 2, 0]].concat(),
        ];
        for order in cases {
            let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mut scene = ExactScene {
                view_projection: identity(),
                depth_meshes: Arc::from([]),
                avatars: [0, 1, 2, 0].map(|index| meshes[index].clone()).into(),
            };
            renderer.prepare_targets(&device, &queue, &scene);
            let mut retained = renderer
                .target_uploads
                .iter()
                .map(|upload| {
                    (
                        Arc::clone(&upload.source_vertices),
                        upload.vertices.clone(),
                        upload.indices.clone(),
                    )
                })
                .collect::<Vec<_>>();
            scene.avatars = order
                .iter()
                .map(|&index| meshes[index].clone())
                .collect::<Vec<_>>()
                .into();
            renderer.prepare_targets(&device, &queue, &scene);
            assert_eq!(renderer.target_uploads.len(), order.len());
            for (slot, (mesh, upload)) in scene
                .avatars
                .iter()
                .zip(&renderer.target_uploads)
                .enumerate()
            {
                assert!(upload.matches(mesh));
                assert_eq!(upload.bone_offset, slot * renderer.uploads.stride);
                assert_eq!(
                    upload.uniform_offset,
                    upload.bone_offset + renderer.uploads.bone_bytes
                );
                assert_eq!(Some(&upload.bones), renderer.uploads.buffer.as_ref());
                if let Some(index) = retained
                    .iter()
                    .position(|(source, _, _)| Arc::ptr_eq(source, &mesh.vertices))
                {
                    let (_, vertices, indices) = retained.remove(index);
                    assert_eq!(
                        upload.vertices, vertices,
                        "vertex upload lost for order {order:?}"
                    );
                    assert_eq!(
                        upload.indices, indices,
                        "index upload lost for order {order:?}"
                    );
                }
            }
            let old = renderer.target_uploads.last().unwrap().vertices.clone();
            let neighbor = renderer.target_uploads[0].vertices.clone();
            let unchanged = scene.avatars[0].clone();
            let old_stride = renderer.uploads.stride;
            let mut changed = scene.avatars.last().unwrap().clone();
            changed.bones = Arc::from([identity(); 16]);
            scene.avatars = Arc::from([changed, unchanged]);
            renderer.prepare_targets(&device, &queue, &scene);
            assert!(renderer.uploads.stride > old_stride);
            assert_eq!(renderer.target_uploads[0].bone_count, 16);
            assert_ne!(renderer.target_uploads[0].vertices, old);
            assert_eq!(renderer.target_uploads[0].bone_data.len(), 16);
            assert_eq!(renderer.target_uploads[1].vertices, neighbor);
            assert_eq!(
                renderer.target_uploads[1].bone_offset,
                renderer.uploads.stride
            );
            assert_eq!(
                Some(&renderer.target_uploads[0].bones),
                renderer.uploads.buffer.as_ref()
            );
            assert_eq!(
                Some(&renderer.target_uploads[1].bones),
                renderer.uploads.buffer.as_ref()
            );
        }
    });
}

#[test]
fn native_exact_depth_cache_preserves_duplicate_uploads() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, _) = adapter.request_device(&Default::default()).await.unwrap();
        let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mesh = DepthMesh {
            vertices: Arc::from([
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.5,
                },
                Vec3 {
                    x: 0.5,
                    y: 0.0,
                    z: 0.5,
                },
                Vec3 {
                    x: 0.0,
                    y: 0.5,
                    z: 0.5,
                },
            ]),
            indices: Arc::from([0, 1, 2]),
            model: identity(),
        };
        let mut moved = mesh.clone();
        moved.model.data[3] = 0.25;
        let mut scene = ExactScene {
            view_projection: identity(),
            depth_meshes: Arc::from([mesh.clone(), moved.clone(), mesh.clone()]),
            avatars: Arc::from([]),
        };
        renderer.prepare_depth(&device, &scene);
        let retained = renderer
            .depth_signatures
            .iter()
            .copied()
            .zip(
                renderer
                    .depth_uploads
                    .iter()
                    .map(|upload| (upload.vertices.clone(), upload.indices.clone())),
            )
            .collect::<Vec<_>>();
        for depth in [
            vec![mesh.clone(), mesh.clone(), moved.clone()],
            vec![mesh.clone(), moved.clone()],
        ] {
            scene.depth_meshes = depth.into();
            renderer.prepare_depth(&device, &scene);
            let mut available = retained.clone();
            for (signature, upload) in renderer
                .depth_signatures
                .iter()
                .zip(&renderer.depth_uploads)
            {
                let index = available
                    .iter()
                    .position(|(key, _)| key == signature)
                    .unwrap();
                let (_, (vertices, indices)) = available.remove(index);
                assert_eq!(upload.vertices, vertices);
                assert_eq!(upload.indices, indices);
            }
        }
        moved.model.data[3] = 0.5;
        scene.depth_meshes = Arc::from([mesh, moved]);
        renderer.prepare_depth(&device, &scene);
        assert_eq!(renderer.depth_uploads.len(), 2);
        assert_eq!(
            renderer
                .depth_uploads
                .iter()
                .filter(|upload| retained
                    .iter()
                    .any(|(_, (vertices, _))| *vertices == upload.vertices))
                .count(),
            1
        );
    });
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn skin_vertex(x: f32, y: f32, z: f32) -> MeshVertex {
    MeshVertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    }
}

fn skin_vertex_with_normal(x: f32, y: f32, z: f32, normal: [f32; 3]) -> MeshVertex {
    MeshVertex {
        position: [x, y, z],
        normal,
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    }
}

#[test]
#[ignore = "manual depth matching CPU timing; not a live cadence gate"]
fn native_depth_matcher_cpu_timing() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, _) = adapter.request_device(&Default::default()).await.unwrap();
        for count in [64, 256, 1024] {
            let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mesh = DepthMesh {
                vertices: Arc::from([
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.5,
                    },
                    Vec3 {
                        x: 0.5,
                        y: 0.0,
                        z: 0.5,
                    },
                    Vec3 {
                        x: 0.0,
                        y: 0.5,
                        z: 0.5,
                    },
                ]),
                indices: Arc::from([0, 1, 2]),
                model: identity(),
            };
            let first: Arc<[DepthMesh]> = (0..count)
                .map(|index| {
                    let mut mesh = mesh.clone();
                    mesh.model.data[3] = index as f32;
                    mesh
                })
                .collect::<Vec<_>>()
                .into();
            let second: Arc<[DepthMesh]> = first.to_vec().into();
            let mut scene = ExactScene {
                view_projection: identity(),
                depth_meshes: Arc::clone(&second),
                avatars: Arc::from([]),
            };
            renderer.prepare_depth(&device, &scene);
            let original = renderer
                .depth_uploads
                .iter()
                .map(|upload| upload.vertices.clone())
                .collect::<Vec<_>>();
            let mut samples = Vec::new();
            for frame in 0..144 {
                scene.depth_meshes = Arc::clone(if frame % 2 == 0 { &first } else { &second });
                let started = std::time::Instant::now();
                renderer.prepare_depth(&device, &scene);
                if frame >= 16 {
                    samples.push(started.elapsed().as_nanos());
                }
            }
            assert!(
                original
                    .iter()
                    .zip(&renderer.depth_uploads)
                    .all(|(vertices, upload)| *vertices == upload.vertices)
            );
            samples.sort_unstable();
            eprintln!(
                "exact depth matching CPU: meshes={count}, samples=128, p50={}ns, p95={}ns",
                samples[64], samples[121]
            );
        }
    });
}
