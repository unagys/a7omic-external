use std::collections::HashSet;
use std::sync::Arc;

use super::*;
use crate::shared::frame::MeshVertex;

#[test]
fn exact_world_depth_meshes_share_one_draw_upload() {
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
        assert_eq!(renderer.depth_uploads.len(), 1);
        assert_eq!(renderer.depth_uploads[0].index_count, 6);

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
                        z: 0.8,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: -1.0,
                        z: 0.8,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 0.8,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: 1.0,
                        z: 0.8,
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
                        z: 0.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: -1.0,
                        z: 0.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: 1.0,
                        y: 1.0,
                        z: 0.0,
                    },
                    crate::shared::shared_math::Vec3 {
                        x: -1.0,
                        y: 1.0,
                        z: 0.0,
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
fn reversed_z_silhouette_only_fills_front_surfaces_hidden_by_two_sided_walls() {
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
        for (wall_present, front_visible) in [(false, false), (true, false), (true, true)] {
            let mut avatars = vec![target.clone()];
            if front_visible {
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
                avatars.push(front);
            }
            let scene = ExactScene {
                view_projection: identity(),
                depth_meshes: if wall_present {
                    Arc::from([wall.clone()])
                } else {
                    Arc::from([])
                },
                avatars: Arc::from(avatars),
            };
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
                if wall_present && !front_visible {
                    20
                } else {
                    0
                }
            );
            assert_eq!(pixel(32, 32)[3], 0, "fill crossed the exact wall edge");
            assert!(
                pixels
                    .chunks_exact(4)
                    .any(|pixel| pixel == [85, 230, 234, 255]),
                "outline was shaded or missing"
            );
            assert_eq!(pixel(11, 32)[3], 0, "wide glow leaked outside the outline");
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
fn row_major_matrices_are_transposed_for_wgsl() {
    let matrix = Mat4 {
        data: [
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0,
        ],
    };
    assert_eq!(
        gpu_matrix(matrix),
        [1.0, 5.0, 9.0, 13.0, 2.0, 6.0, 10.0, 14.0, 3.0, 7.0, 11.0, 15.0, 4.0, 8.0, 12.0, 16.0,]
    );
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
