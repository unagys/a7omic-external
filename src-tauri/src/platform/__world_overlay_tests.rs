use std::sync::Arc;

use super::{depth_cull_mode, WorldRenderer};
use crate::shared::frame::{DepthMesh, MeshVertex, WorldMeshBatch, WorldMeshInstance, WorldScene};
use crate::shared::shared_math::{Mat4, Vec3};

#[test]
fn unchanged_world_depth_does_not_rescan_geometry_per_frame() {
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
        let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let count = 173_469 * 3;
        let mut scene = WorldScene {
            generation: 1,
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from(vec![point(0.0, 0.0, 0.5); count]),
                indices: Arc::from((0..count as u32).collect::<Vec<_>>()),
                model: identity(),
            }]),
            batches: Arc::from([]),
        };
        renderer.prepare_depth(&device, &scene);
        super::__DEPTH_VALIDATIONS.with(|count| count.set(0));
        let started = std::time::Instant::now();
        for frame in 0..16 {
            scene.generation += 1;
            scene.view_projection = translation(frame as f32 * 0.01, 0.0, 0.0);
            renderer.prepare_depth(&device, &scene);
        }
        let validations = super::__DEPTH_VALIDATIONS.with(std::cell::Cell::get);

        println!(
            "warm depth preparation: {:?}, full rescans: {validations}",
            started.elapsed()
        );
        assert_eq!(
            validations, 0,
            "immutable map geometry must not be traversed on every presentation"
        );
    });
}

#[test]
fn replacement_depth_indices_and_transforms_invalidate_the_cache() {
    pollster::block_on(async {
        let (device, mut renderer, mut scene) = depth_fixture().await;
        renderer.prepare_depth(&device, &scene);
        let original_indices = renderer.depth_signatures[0].index_source;
        let mut mesh = scene.depth_meshes[0].clone();
        mesh.indices = Arc::from([0, 2, 1]);
        mesh.model = translation(0.25, 0.5, 0.0);
        scene.depth_meshes = Arc::from([mesh]);
        super::__DEPTH_VALIDATIONS.with(|count| count.set(0));

        renderer.prepare_depth(&device, &scene);

        assert_eq!(super::__DEPTH_VALIDATIONS.with(std::cell::Cell::get), 1);
        assert_ne!(renderer.depth_signatures[0].index_source, original_indices);
        assert_eq!(
            renderer.depth_signatures[0].model_bits,
            super::gpu_matrix(scene.depth_meshes[0].model).map(f32::to_bits)
        );
    });
}

#[test]
fn world_depth_meshes_share_one_draw_upload() {
    pollster::block_on(async {
        let (device, mut renderer, mut scene) = depth_fixture().await;
        let mut second = scene.depth_meshes[0].clone();
        second.model = translation(1.0, 0.0, 0.0);
        scene.depth_meshes = Arc::from([scene.depth_meshes[0].clone(), second]);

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
fn invalid_replacement_depth_removes_the_previous_upload() {
    pollster::block_on(async {
        let (device, mut renderer, mut scene) = depth_fixture().await;
        renderer.prepare_depth(&device, &scene);
        assert_eq!(renderer.depth_uploads.len(), 1);
        let mut mesh = scene.depth_meshes[0].clone();
        mesh.indices = Arc::from([0, 1, 3]);
        scene.depth_meshes = Arc::from([mesh]);
        super::__DEPTH_VALIDATIONS.with(|count| count.set(0));

        renderer.prepare_depth(&device, &scene);
        renderer.prepare_depth(&device, &scene);

        assert!(renderer.depth_uploads.is_empty());
        assert_eq!(super::__DEPTH_VALIDATIONS.with(std::cell::Cell::get), 1);
    });
}

#[test]
fn clearing_depth_releases_the_retained_snapshot() {
    pollster::block_on(async {
        let (device, mut renderer, mut scene) = depth_fixture().await;
        let previous = Arc::downgrade(&scene.depth_meshes);
        renderer.prepare_depth(&device, &scene);
        scene.depth_meshes = Arc::from([]);
        assert!(previous.upgrade().is_some());

        renderer.prepare_depth(&device, &scene);

        assert!(renderer.depth_uploads.is_empty());
        assert!(previous.upgrade().is_none());
    });
}

async fn depth_fixture() -> (wgpu::Device, WorldRenderer, WorldScene) {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .unwrap();
    let (device, _) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .unwrap();
    let renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let scene = WorldScene {
        generation: 1,
        view_projection: identity(),
        depth_meshes: Arc::from([DepthMesh {
            vertices: Arc::from([
                point(0.0, 0.0, 0.5),
                point(0.5, 0.0, 0.5),
                point(0.0, 0.5, 0.5),
            ]),
            indices: Arc::from([0, 1, 2]),
            model: identity(),
        }]),
        batches: Arc::from([]),
    };
    (device, renderer, scene)
}

#[test]
fn wall_depth_is_two_sided() {
    assert_eq!(depth_cull_mode(), None);
}

#[test]
fn wall_depth_hard_splits_occluded_fill_from_visible_outline() {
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
        let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic world depth split test"),
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = WorldScene {
            generation: 1,
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from([
                    point(0.0, -1.0, 0.5),
                    point(1.0, -1.0, 0.5),
                    point(1.0, 1.0, 0.5),
                    point(0.0, 1.0, 0.5),
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3]),
                model: translation(-1.0, 0.0, 0.0),
            }]),
            batches: Arc::from([WorldMeshBatch {
                key: 1,
                vertices: Arc::from([
                    vertex(-0.8, -0.8, 0.25),
                    vertex(0.8, -0.8, 0.25),
                    vertex(0.8, 0.8, 0.25),
                    vertex(-0.8, 0.8, 0.25),
                    vertex(-0.8, -0.8, 0.2),
                    vertex(0.8, -0.8, 0.2),
                    vertex(0.8, 0.8, 0.2),
                    vertex(-0.8, 0.8, 0.2),
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6]),
                instances: Arc::from([WorldMeshInstance {
                    model: identity(),
                    fill_color: [32, 128, 255, 96],
                    outline_color: [255, 255, 255, 255],
                }]),
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic world depth split readback"),
            size: 32 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());

        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 32, 32, false,));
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
                    rows_per_image: Some(32),
                },
            },
            wgpu::Extent3d {
                width: 32,
                height: 32,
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
        let bytes = readback.slice(..).get_mapped_range();
        let occluded = pixel(&bytes, 8, 16);
        let visible = pixel(&bytes, 24, 16);

        assert!(
            occluded[3] > 0 && occluded[2] > occluded[0],
            "occluded generator fragment did not receive its translucent fill: {occluded:?}"
        );
        assert_eq!(
            visible[3], 0,
            "visible generator interior must stay stroke-only: {visible:?}"
        );
    });
}

#[test]
fn unobstructed_closed_mesh_center_stays_transparent() {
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
        let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic world silhouette cutout test"),
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = WorldScene {
            generation: 1,
            view_projection: identity(),
            depth_meshes: Arc::from([]),
            batches: Arc::from([WorldMeshBatch {
                key: 1,
                vertices: Arc::from([
                    vertex(-0.6, -0.6, 0.25),
                    vertex(0.6, -0.6, 0.25),
                    vertex(0.6, 0.6, 0.25),
                    vertex(-0.6, 0.6, 0.25),
                    vertex_with_normal(-0.6, -0.6, 0.2, [1.0, 0.0, 0.0]),
                    vertex_with_normal(0.6, -0.6, 0.2, [1.0, 0.0, 0.0]),
                    vertex_with_normal(0.6, 0.6, 0.2, [1.0, 0.0, 0.0]),
                    vertex_with_normal(-0.6, 0.6, 0.2, [1.0, 0.0, 0.0]),
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6]),
                instances: Arc::from([WorldMeshInstance {
                    model: identity(),
                    fill_color: [32, 128, 255, 96],
                    outline_color: [255, 255, 255, 255],
                }]),
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic world silhouette cutout readback"),
            size: 32 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());

        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 32, 32, false,));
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
                    rows_per_image: Some(32),
                },
            },
            wgpu::Extent3d {
                width: 32,
                height: 32,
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
        let bytes = readback.slice(..).get_mapped_range();
        let center = pixel(&bytes, 16, 16);
        let rim = pixel(&bytes, 26, 16);

        assert_eq!(
            center[3], 0,
            "an unobstructed closed mesh center must be transparent, not outline-filled: {center:?}"
        );
        assert!(
            rim[3] > 0,
            "silhouette cutout removed the exterior outline ring: {rim:?}"
        );
    });
}

#[test]
fn near_coplanar_depth_noise_does_not_fill_a_zoomed_visible_target() {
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
        let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a7omic world depth precision test"),
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scene = WorldScene {
            generation: 1,
            view_projection: identity(),
            depth_meshes: Arc::from([DepthMesh {
                vertices: Arc::from([
                    point(-0.8, -0.8, 0.250_000_06),
                    point(0.8, -0.8, 0.250_000_06),
                    point(0.8, 0.8, 0.250_000_06),
                    point(-0.8, 0.8, 0.250_000_06),
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3]),
                model: identity(),
            }]),
            batches: Arc::from([WorldMeshBatch {
                key: 1,
                vertices: Arc::from([
                    vertex(-0.8, -0.8, 0.25),
                    vertex(0.8, -0.8, 0.25),
                    vertex(0.8, 0.8, 0.25),
                    vertex(-0.8, 0.8, 0.25),
                ]),
                indices: Arc::from([0, 1, 2, 0, 2, 3]),
                instances: Arc::from([WorldMeshInstance {
                    model: identity(),
                    fill_color: [32, 128, 255, 96],
                    outline_color: [255, 255, 255, 255],
                }]),
            }]),
        };
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic world depth precision readback"),
            size: 32 * 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&Default::default());

        assert!(renderer.render(&device, &queue, &mut encoder, &view, &scene, 32, 32, false,));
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
                    rows_per_image: Some(32),
                },
            },
            wgpu::Extent3d {
                width: 32,
                height: 32,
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
        let bytes = readback.slice(..).get_mapped_range();
        let center = pixel(&bytes, 16, 16);

        assert_eq!(
            center[3], 0,
            "subpixel depth noise must not turn a visible zoomed target into hidden fill: {center:?}"
        );
    });
}

#[test]
fn overlapping_parts_have_one_outline_without_internal_seams() {
    pollster::block_on(async {
        let vertices: Arc<[MeshVertex]> = Arc::from([
            vertex(-0.45, -0.55, 0.25),
            vertex(0.45, -0.55, 0.25),
            vertex(0.45, 0.55, 0.25),
            vertex(-0.45, 0.55, 0.25),
            vertex_with_normal(-0.45, -0.55, 0.2, [-1.0, -1.0, 0.0]),
            vertex_with_normal(0.45, -0.55, 0.2, [1.0, -1.0, 0.0]),
            vertex_with_normal(0.45, 0.55, 0.2, [1.0, 1.0, 0.0]),
            vertex_with_normal(-0.45, 0.55, 0.2, [-1.0, 1.0, 0.0]),
        ]);
        let indices: Arc<[u32]> = Arc::from([0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6]);
        let instances = [-0.25, 0.25].map(|x| WorldMeshInstance {
            model: translation(x, 0.0, 0.0),
            fill_color: [71, 138, 247, 46],
            outline_color: [71, 138, 247, 255],
        });
        for separate_batches in [false, true] {
            let batches = if separate_batches {
                instances
                    .iter()
                    .enumerate()
                    .map(|(index, instance)| WorldMeshBatch {
                        key: index as u64 + 1,
                        vertices: Arc::clone(&vertices),
                        indices: Arc::clone(&indices),
                        instances: Arc::from([*instance]),
                    })
                    .collect::<Vec<_>>()
            } else {
                vec![WorldMeshBatch {
                    key: 1,
                    vertices: Arc::clone(&vertices),
                    indices: Arc::clone(&indices),
                    instances: Arc::from(instances),
                }]
            };
            let scene = WorldScene {
                generation: 1,
                view_projection: identity(),
                depth_meshes: Arc::from([]),
                batches: Arc::from(batches),
            };
            let bytes = render_scene(&scene).await;
            for x in 5..27 {
                assert_eq!(
                    pixel(&bytes, x, 16)[3],
                    0,
                    "mesh interior/seam must be transparent at x={x}, separate_batches={separate_batches}"
                );
            }
            for x in [4, 27] {
                let rim = pixel(&bytes, x, 16);
                assert!(
                    rim[3] > 0 && rim[2] > rim[0],
                    "blue exterior silhouette missing at x={x}, separate_batches={separate_batches}: {rim:?}"
                );
            }
        }
    });
}

async fn render_scene(scene: &WorldScene) -> Vec<u8> {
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
    let mut renderer = WorldRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let size = wgpu::Extent3d {
        width: 32,
        height: 32,
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a7omic world outline union test"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("a7omic world outline union readback"),
        size: 32 * 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = color.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    assert!(renderer.render(&device, &queue, &mut encoder, &view, scene, 32, 32, false));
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
                rows_per_image: Some(32),
            },
        },
        size,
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
    let bytes = readback.slice(..).get_mapped_range().to_vec();
    readback.unmap();
    bytes
}

fn pixel(bytes: &[u8], x: usize, y: usize) -> [u8; 4] {
    let offset = y * 256 + x * 4;

    bytes[offset..offset + 4].try_into().unwrap()
}

fn point(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

fn vertex(x: f32, y: f32, z: f32) -> MeshVertex {
    vertex_with_normal(x, y, z, [0.0, 0.0, -1.0])
}

fn vertex_with_normal(x: f32, y: f32, z: f32, normal: [f32; 3]) -> MeshVertex {
    MeshVertex {
        position: [x, y, z],
        normal,
        joints: [0; 4],
        weights: [0.0; 4],
    }
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}
