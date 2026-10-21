use std::sync::Arc;

use super::{__world_overlay::WorldRenderer, exact_overlay::ExactRenderer};
use crate::shared::frame::{
    DepthMesh, ExactMeshStyle, ExactScene, MeshVertex, SkinnedMesh, WorldMeshBatch,
    WorldMeshInstance, WorldScene,
};
use crate::shared::shared_math::{Mat4, Vec3};

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn vertex(x: f32, y: f32, z: f32) -> MeshVertex {
    MeshVertex {
        position: [x, y, z],
        normal: [x, y, 0.0],
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    }
}

fn scenes() -> (WorldScene, ExactScene) {

    let vertices = Arc::from([
        vertex(-0.6, -0.6, 0.4),
        vertex(0.6, -0.6, 0.4),
        vertex(0.6, 0.6, 0.4),
        vertex(-0.6, 0.6, 0.4),
    ]);
    let indices = Arc::from([0, 1, 2, 0, 2, 3]);
    let depth: Arc<[DepthMesh]> = Arc::from([DepthMesh {
        vertices: Arc::from([
            Vec3 {
                x: -1.0,
                y: -1.0,
                z: 0.7,
            },
            Vec3 {
                x: 0.0,
                y: -1.0,
                z: 0.7,
            },
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.7,
            },
            Vec3 {
                x: -1.0,
                y: 1.0,
                z: 0.7,
            },
        ]),
        indices: Arc::clone(&indices),
        model: identity(),
    }]);
    let world = WorldScene {
        generation: 1,
        view_projection: identity(),
        depth_meshes: Arc::clone(&depth),
        batches: Arc::from([WorldMeshBatch {
            key: 1,
            vertices: Arc::clone(&vertices),
            indices: Arc::clone(&indices),
            instances: Arc::from([WorldMeshInstance {
                model: identity(),
                fill_color: [70, 140, 240, 96],
                outline_color: [70, 140, 240, 255],
            }]),
        }]),
    };
    let exact = ExactScene {
        view_projection: identity(),
        depth_meshes: depth,
        avatars: Arc::from([SkinnedMesh {
            vertices,
            indices,
            bones: Arc::from([identity()]),
            model: identity(),
            occluded_color: [70, 140, 240, 255],
            style: ExactMeshStyle::Silhouette,
        }]),
    };
    (world, exact)

}

fn target(device: &wgpu::Device, size: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth reuse pixels"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    color: &wgpu::Texture,
    mut encoder: wgpu::CommandEncoder,
    size: u32,
) -> Vec<u8> {

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("depth reuse readback"),
        size: u64::from(size) * 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: color,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(size),
            },
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            sender.send(result).unwrap()
        });
    device.poll(wgpu::PollType::wait()).unwrap();
    receiver.recv().unwrap().unwrap();
    let bytes = readback
        .slice(..)
        .get_mapped_range()
        .chunks_exact(256)
        .flat_map(|row| row[..size as usize * 4].iter().copied())
        .collect();
    readback.unmap();
    bytes

}

#[test]
fn reused_depth_matches_fresh_pixels_through_scene_changes() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        for is_world in [true, false] {
            let mut world_renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mut exact_renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mut world_reference = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            let mut exact_reference = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
            world_reference.depth_visibility.set_enabled(false);
            world_reference.depth_clip_disabled = true;
            exact_reference.depth_visibility.set_enabled(false);
            let (mut world, mut exact) = scenes();
            let original_depth = Arc::clone(&world.depth_meshes);
            let mut size = 32;
            for step in 0..20 {
                match step {
                    2 => {
                        Arc::make_mut(&mut Arc::make_mut(&mut world.batches)[0].instances)[0]
                            .model
                            .data[3] = 0.125;
                        Arc::make_mut(&mut exact.avatars)[0].model.data[3] = 0.125;
                        world.generation += 1;
                    }
                    3 => {
                        world.view_projection.data[3] = 0.25;
                        exact.view_projection = world.view_projection;
                    }
                    4 => {
                        Arc::make_mut(&mut world.depth_meshes)[0].model.data[3] = 0.375;
                        exact.depth_meshes = Arc::clone(&world.depth_meshes);
                    }
                    5 => {
                        Arc::make_mut(&mut world.depth_meshes)[0].vertices = Arc::from([
                            Vec3 {
                                x: -1.0,
                                y: -1.0,
                                z: 0.2,
                            },
                            Vec3 {
                                x: 1.0,
                                y: -1.0,
                                z: 0.2,
                            },
                            Vec3 {
                                x: 0.0,
                                y: 1.0,
                                z: 0.2,
                            },
                        ]);
                        Arc::make_mut(&mut world.depth_meshes)[0].indices = Arc::from([0, 1, 2]);
                        exact.depth_meshes = Arc::clone(&world.depth_meshes);
                    }
                    6 => {
                        world.depth_meshes = Arc::from([]);
                        exact.depth_meshes = Arc::clone(&world.depth_meshes);
                    }
                    7 => {
                        size = 64;
                        world.depth_meshes = Arc::clone(&original_depth);
                        exact.depth_meshes = Arc::clone(&original_depth);
                    }
                    8 => {
                        size = 32;
                    }
                    10 => {
                        Arc::make_mut(&mut world.depth_meshes)[0].model.data[3] = 5.0;
                        exact.depth_meshes = Arc::clone(&world.depth_meshes);
                    }
                    11 => {
                        world.view_projection.data[3] = -4.75;
                        exact.view_projection = world.view_projection;
                        Arc::make_mut(&mut Arc::make_mut(&mut world.batches)[0].instances)[0]
                            .model
                            .data[3] = 4.5;
                        Arc::make_mut(&mut exact.avatars)[0].model.data[3] = 4.5;
                        world.generation += 1;
                    }
                    12 => {
                        world.view_projection = identity();
                        exact.view_projection = identity();
                        world.depth_meshes = Arc::clone(&original_depth);
                        exact.depth_meshes = Arc::clone(&original_depth);
                        Arc::make_mut(&mut Arc::make_mut(&mut world.batches)[0].instances)[0]
                            .model = identity();
                        Arc::make_mut(&mut exact.avatars)[0].model = identity();
                        world.generation += 1;
                    }
                    13 => {
                        let wall = &mut Arc::make_mut(&mut world.depth_meshes)[0];
                        wall.model.data[0] = 100.0;
                        wall.model.data[5] = 100.0;
                        wall.model.data[3] = 50.0;
                        exact.depth_meshes = Arc::clone(&world.depth_meshes);
                    }
                    14 => {
                        world.depth_meshes = Arc::clone(&original_depth);
                        let model =
                            &mut Arc::make_mut(&mut Arc::make_mut(&mut world.batches)[0].instances)
                                [0]
                            .model;
                        *model = identity();
                        model.data[0] = 0.08;
                        model.data[5] = 0.12;
                        model.data[3] = -0.35;
                        world.generation += 1;
                    }
                    15 => {
                        Arc::make_mut(&mut Arc::make_mut(&mut world.batches)[0].instances)[0]
                            .model
                            .data[3] = 0.4;
                        world.generation += 1;
                    }
                    16 => {
                        let batch = &mut Arc::make_mut(&mut world.batches)[0];
                        let mut other = batch.instances[0];
                        other.model.data[3] = -0.6;
                        batch.instances = Arc::from([batch.instances[0], other]);
                        world.generation += 1;
                    }
                    17 => {
                        let batch = &mut Arc::make_mut(&mut world.batches)[0];
                        batch.vertices = scenes().0.batches[0].vertices.clone();
                        let mut instance = batch.instances[0];
                        instance.model = identity();
                        instance.model.data[5] = 0.8_f32.cos();
                        instance.model.data[6] = -0.8_f32.sin();
                        instance.model.data[9] = 0.8_f32.sin();
                        instance.model.data[10] = 0.8_f32.cos();
                        instance.model.data[11] = -0.3;
                        batch.instances = Arc::from([instance]);
                        world.generation += 1;
                    }
                    18 => {
                        world.view_projection.data[14] = 1.0;
                        world.view_projection.data[15] = 0.0;
                    }
                    19 => {
                        world.batches = scenes().0.batches;
                        world.view_projection = identity();
                        world.generation += 1;
                    }
                    _ => {}
                }
                let color = target(&device, size);
                let view = color.create_view(&Default::default());
                let mut encoder = device.create_command_encoder(&Default::default());
                if is_world {
                    assert!(world_renderer.render(
                        &device,
                        &queue,
                        &mut encoder,
                        &view,
                        &world,
                        size,
                        size,
                        false
                    ));
                    if step == 14 {
                        assert!(world_renderer.depth_clip(&world, size, size)[2] < size / 2);
                    }
                    if step == 18 {
                        assert_eq!(
                            world_renderer.depth_clip(&world, size, size),
                            [0, 0, size, size]
                        );
                    }
                } else {
                    assert!(exact_renderer.render(
                        &device,
                        &queue,
                        &mut encoder,
                        &view,
                        &exact,
                        size,
                        size
                    ));
                }
                let cached = pixels(&device, &queue, &color, encoder, size);
                if step == 10 || step == 11 || step == 13 {
                    let visible = if is_world {
                        world_renderer.depth_visibility.visible(0)
                    } else {
                        exact_renderer.depth_visibility.visible(0)
                    };
                    assert_eq!(visible, step != 10, "depth chunk visibility at step {step}");
                }
                let mut encoder = device.create_command_encoder(&Default::default());
                let mut fresh_world = world.clone();
                let mut fresh_exact = exact.clone();
                fresh_world.depth_meshes = world.depth_meshes.to_vec().into();
                fresh_exact.depth_meshes = exact.depth_meshes.to_vec().into();
                if is_world {
                    assert!(world_reference.render(
                        &device,
                        &queue,
                        &mut encoder,
                        &view,
                        &fresh_world,
                        size,
                        size,
                        false
                    ));
                } else {
                    assert!(exact_reference.render(
                        &device,
                        &queue,
                        &mut encoder,
                        &view,
                        &fresh_exact,
                        size,
                        size
                    ));
                }
                let fresh = pixels(&device, &queue, &color, encoder, size);
                assert_eq!(
                    cached, fresh,
                    "depth reuse changed pixels: world={is_world}, step={step}"
                );
                if step == 0 {
                    assert!(cached.chunks_exact(4).any(|pixel| pixel[3] > 0));
                }
            }
        }
    });
}

#[test]
fn native_avatar_cache_matches_fresh_pixels_through_roster_changes() {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let mut cached_renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut fresh_renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let (_, mut scene) = scenes();
        let original = scene.avatars[0].clone();
        let mut meshes = (0..4)
            .map(|index| {
                let mut mesh = original.clone();
                mesh.vertices = mesh.vertices.to_vec().into();
                mesh.indices = mesh.indices.to_vec().into();
                mesh.model.data[0] = 0.35;
                mesh.model.data[5] = 0.75;
                mesh.model.data[3] = index as f32 * 0.3 - 0.6;
                mesh.occluded_color = [40 + index * 50, 180 - index * 30, 230, 255];
                mesh
            })
            .collect::<Vec<_>>();
        let mut duplicate = meshes[0].clone();
        duplicate.model.data[3] = 0.55;
        duplicate.occluded_color = [240, 180, 60, 255];
        meshes.push(duplicate);
        let wall = scene.depth_meshes[0].clone();
        let orders = [
            vec![0, 1, 2, 4],
            vec![3, 0, 1, 2, 4],
            vec![0, 1, 3, 2, 4],
            vec![4, 2, 0, 1, 3],
            vec![4, 0],
            [vec![3; 32], vec![4, 0]].concat(),
            vec![3, 4, 0],
        ];
        for (step, order) in orders.into_iter().enumerate() {
            if step == 6 {
                meshes[3].bones = Arc::from([identity(); 16]);
                Arc::make_mut(&mut meshes[3].bones)[0].data[3] = 0.125;
            }
            scene.avatars = order
                .iter()
                .map(|&index| meshes[index].clone())
                .collect::<Vec<_>>()
                .into();
            let mut moved_wall = wall.clone();
            moved_wall.model.data[3] = step as f32 * 0.025;
            scene.depth_meshes = if step % 2 == 0 {
                Arc::from([wall.clone(), moved_wall, wall.clone()])
            } else {
                Arc::from([moved_wall, wall.clone(), wall.clone()])
            };
            let color = target(&device, 32);
            let view = color.create_view(&Default::default());
            let mut encoder = device.create_command_encoder(&Default::default());
            assert!(cached_renderer.render(&device, &queue, &mut encoder, &view, &scene, 32, 32));
            let cached = pixels(&device, &queue, &color, encoder, 32);
            assert!(cached.chunks_exact(4).any(|pixel| pixel[3] != 0));
            fresh_renderer.deactivate();
            let mut encoder = device.create_command_encoder(&Default::default());
            assert!(fresh_renderer.render(&device, &queue, &mut encoder, &view, &scene, 32, 32));
            let fresh = pixels(&device, &queue, &color, encoder, 32);
            assert_eq!(
                cached, fresh,
                "cached avatar pixels changed at step {step}, order {order:?}"
            );
        }
    });
}

#[test]
#[ignore = "manual GPU timestamp comparison; not a live cadence gate"]
fn depth_reuse_gpu_timing() {
    depth_gpu_timing(false);
}

#[test]
#[ignore = "manual GPU timestamp comparison; not a live cadence gate"]
fn depth_culling_gpu_timing() {
    depth_gpu_timing(true);
}

fn depth_gpu_timing(culling: bool) {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance.request_adapter(&Default::default()).await.unwrap();
        let features =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        assert!(
            adapter.features().contains(features),
            "GPU timestamps are unavailable"
        );
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: features,
                ..Default::default()
            })
            .await
            .unwrap();
        let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth GPU comparison"),
            size: wgpu::Extent3d {
                width: 2560,
                height: 1440,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = color.create_view(&Default::default());
        let query = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("depth GPU duration"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolved = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("depth GPU timestamps"),
            size: 256,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("depth GPU timing readback"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let (mut world, _) = scenes();
        let (columns, rows) = if culling { (128, 64) } else { (1024, 512) };
        let vertices: Arc<[Vec3]> = (0..=rows)
            .flat_map(|y| {
                (0..=columns).map(move |x| Vec3 {
                    x: x as f32 / columns as f32 - 1.0,
                    y: y as f32 / (rows / 2) as f32 - 1.0,
                    z: 0.7,
                })
            })
            .collect::<Vec<_>>()
            .into();
        let indices: Arc<[u32]> = (0..rows)
            .flat_map(|y| {
                (0..columns).flat_map(move |x| {
                    let start = y * (columns + 1) + x;
                    [
                        start,
                        start + 1,
                        start + columns + 2,
                        start,
                        start + columns + 2,
                        start + columns + 1,
                    ]
                })
            })
            .collect::<Vec<u32>>()
            .into();
        world.depth_meshes = (0..if culling { 64 } else { 1 })
            .map(|index| {
                let mut model = identity();
                if index % 4 != 0 {
                    model.data[3] = 8.0 + index as f32;
                }
                DepthMesh {
                    vertices: Arc::clone(&vertices),
                    indices: Arc::clone(&indices),
                    model,
                }
            })
            .collect::<Vec<_>>()
            .into();
        let mut before = Vec::new();
        let mut after = Vec::new();
        for frame in 0..96 {
            for force_depth in if frame % 2 == 0 {
                [true, false]
            } else {
                [false, true]
            } {
                if culling {
                    world.view_projection.data[3] = (frame as f32 * 0.1).sin() * 0.02;
                    renderer.depth_visibility.set_enabled(!force_depth);
                    renderer.depth_clip_disabled = force_depth;
                }
                if force_depth || culling {
                    world.depth_meshes = world.depth_meshes.to_vec().into();
                }
                let mut encoder = device.create_command_encoder(&Default::default());
                encoder.write_timestamp(&query, 0);
                assert!(renderer.render(
                    &device,
                    &queue,
                    &mut encoder,
                    &view,
                    &world,
                    2560,
                    1440,
                    false
                ));
                encoder.write_timestamp(&query, 1);
                encoder.resolve_query_set(&query, 0..2, &resolved, 0);
                encoder.copy_buffer_to_buffer(&resolved, 0, &readback, 0, 16);
                queue.submit([encoder.finish()]);
                let (sender, receiver) = std::sync::mpsc::sync_channel(1);
                readback
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| {
                        sender.send(result).unwrap()
                    });
                device.poll(wgpu::PollType::wait()).unwrap();
                receiver.recv().unwrap().unwrap();
                let times = readback.slice(..).get_mapped_range();
                let start = u64::from_le_bytes(times[..8].try_into().unwrap());
                let end = u64::from_le_bytes(times[8..16].try_into().unwrap());
                let duration =
                    (end - start) as f64 * f64::from(queue.get_timestamp_period()) / 1000.0;
                drop(times);
                readback.unmap();
                if frame >= 16 {
                    if force_depth {
                        before.push(duration);
                    } else {
                        after.push(duration);
                    }
                }
            }
        }
        before.sort_unstable_by(f64::total_cmp);
        after.sort_unstable_by(f64::total_cmp);
        eprintln!(
            "depth GPU: adapter={}, 2560x1440, 1048576 triangles, {}, 80 interleaved samples per mode; before p50={:.1}us p95={:.1}us; after p50={:.1}us p95={:.1}us",
            adapter.get_info().name,
            if culling {
                "moving camera, 48 of 64 chunks offscreen"
            } else {
                "stationary camera"
            },
            before[40],
            before[76],
            after[40],
            after[76]
        );
    });
}
