use super::*;
use crate::shared::frame::MeshVertex;
use crate::shared::math::Vec3;

#[test]
fn cached_meshes_keep_buffers_across_pose_and_camera_updates() {
    let (device, queue) = test_device();
    let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut scene = test_scene();
    assert!(renderer.prepare(&device, &queue, &scene));
    let target = renderer.targets[0].as_ref().unwrap();
    let buffers = (
        target.vertices.clone(),
        target.indices.clone(),
        target.bones.clone(),
        target.target.clone(),
        target.occluded_bind_group.clone(),
    );
    let depth = renderer.depth[0].as_ref().unwrap();
    let depth_buffers = (
        depth.vertices.clone(),
        depth.indices.clone(),
        depth.object.clone(),
    );
    change_pose(&mut scene);
    assert!(renderer.prepare(&device, &queue, &scene));
    let target = renderer.targets[0].as_ref().unwrap();
    assert_eq!(buffers.0, target.vertices);
    assert_eq!(buffers.1, target.indices);
    assert_eq!(buffers.2, target.bones);
    assert_eq!(buffers.3, target.target);
    assert_eq!(buffers.4, target.occluded_bind_group);
    let depth = renderer.depth[0].as_ref().unwrap();
    assert_eq!(depth_buffers.0, depth.vertices);
    assert_eq!(depth_buffers.1, depth.indices);
    assert_eq!(depth_buffers.2, depth.object);
    assert_eq!(target.bone_data[0], gpu_matrix(scene.avatars[0].bones[0]));
    assert!(renderer.prepare(&device, &queue, &scene));
    assert_eq!(buffers.0, renderer.targets[0].as_ref().unwrap().vertices);
    queue.submit([]);
    device.poll(wgpu::PollType::wait()).unwrap();
}

#[test]
fn cached_updates_match_fresh_pixels_and_keep_shared_mesh_poses_separate() {
    let (device, queue) = test_device();
    let mut cached = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut scene = test_scene();
    let first = render_pixels(&device, &queue, &mut cached, &scene);
    assert!(first.chunks_exact(4).any(|pixel| pixel[3] != 0));
    change_pose(&mut scene);
    let updated = render_pixels(&device, &queue, &mut cached, &scene);
    let mut fresh = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    assert_eq!(updated, render_pixels(&device, &queue, &mut fresh, &scene));
    assert_ne!(first, updated);

    let left = scene.avatars[0].clone();
    let mut right = left.clone();
    right.model.data[3] += 0.45;
    right.occluded_color = [30, 240, 110, 210];
    scene.avatars = Arc::from([left, right]);
    let paired = render_pixels(&device, &queue, &mut cached, &scene);
    let mut fresh = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    assert_eq!(paired, render_pixels(&device, &queue, &mut fresh, &scene));
    assert_ne!(updated, paired);
    assert_ne!(
        cached.targets[0].as_ref().unwrap().target,
        cached.targets[1].as_ref().unwrap().target,
    );

    let mut avatar = scene.avatars[1].clone();
    let mut vertices = avatar.vertices.to_vec();
    vertices[2].position[1] = 0.15;
    avatar.vertices = vertices.into();
    scene.avatars = Arc::from([avatar]);
    let replacement = render_pixels(&device, &queue, &mut cached, &scene);
    let mut fresh = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    assert_eq!(
        replacement,
        render_pixels(&device, &queue, &mut fresh, &scene)
    );
    assert_ne!(paired, replacement);
    assert_eq!(cached.targets.len(), 1);
}

#[test]
fn cached_geometry_and_pose_changes_still_fail_closed() {
    let (device, queue) = test_device();
    let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut scene = test_scene();
    let mut mesh = scene.avatars[0].clone();
    let mut vertices = mesh.vertices.to_vec();
    for vertex in &mut vertices {
        vertex.joints[0] = 1;
    }
    mesh.vertices = vertices.into();
    mesh.bones = Arc::from([identity(), identity()]);
    scene.avatars = Arc::from([mesh.clone()]);
    assert!(renderer.prepare(&device, &queue, &scene));

    mesh.bones = Arc::from([identity()]);
    scene.avatars = Arc::from([mesh]);
    assert!(!renderer.prepare(&device, &queue, &scene));
    assert!(renderer.targets.is_empty());

    scene = test_scene();
    assert!(renderer.prepare(&device, &queue, &scene));
    let mut mesh = scene.avatars[0].clone();
    let mut bone = identity();
    bone.data[3] = f32::NAN;
    mesh.bones = Arc::from([bone]);
    scene.avatars = Arc::from([mesh]);
    assert!(!renderer.prepare(&device, &queue, &scene));

    scene = test_scene();
    assert!(renderer.prepare(&device, &queue, &scene));
    let mut mesh = scene.avatars[0].clone();
    mesh.indices = Arc::from([0, 1, 99]);
    scene.avatars = Arc::from([mesh]);
    assert!(!renderer.prepare(&device, &queue, &scene));
    assert!(renderer.depth.is_empty());
    queue.submit([]);
    device.poll(wgpu::PollType::wait()).unwrap();
}

#[test]
fn inactive_cache_releases_sources_and_rebuilds_the_same_image() {
    let (device, queue) = test_device();
    let mut renderer = ExactRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let scene = test_scene();
    let target_source = Arc::downgrade(&scene.avatars[0].vertices);
    let depth_source = Arc::downgrade(&scene.depth_meshes[0].vertices);
    let before = render_pixels(&device, &queue, &mut renderer, &scene);
    drop(scene);
    assert!(target_source.upgrade().is_some());
    assert!(depth_source.upgrade().is_some());
    renderer.deactivate();
    assert!(target_source.upgrade().is_none());
    assert!(depth_source.upgrade().is_none());
    assert!(renderer.depth.is_empty());
    assert!(renderer.targets.is_empty());
    assert_eq!(
        before,
        render_pixels(&device, &queue, &mut renderer, &test_scene())
    );
    let empty = ExactScene {
        view_projection: identity(),
        depth_meshes: Arc::from([]),
        avatars: Arc::from([]),
    };
    assert!(!renderer.prepare(&device, &queue, &empty));
    assert!(renderer.depth.is_empty());
    assert!(renderer.targets.is_empty());
}

fn test_device() -> (wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance = super::tests::test_instance();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap()
    })
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

fn test_scene() -> ExactScene {
    let vertices = [(-0.5, -0.5), (0.5, -0.5), (0.0, 0.5)].map(|(x, y)| MeshVertex {
        position: [x, y, 0.8],
        normal: [0.0, 0.0, 1.0],
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    });
    ExactScene {
        view_projection: identity(),
        depth_meshes: Arc::from([DepthMesh {
            vertices: Arc::from([
                Vec3 {
                    x: -1.0,
                    y: -1.0,
                    z: 0.4,
                },
                Vec3 {
                    x: 1.0,
                    y: -1.0,
                    z: 0.4,
                },
                Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 0.4,
                },
                Vec3 {
                    x: -1.0,
                    y: 1.0,
                    z: 0.4,
                },
            ]),
            indices: Arc::from([0, 1, 2, 0, 2, 3]),
            model: identity(),
        }]),
        avatars: Arc::from([SkinnedMesh {
            vertices: Arc::from(vertices),
            indices: Arc::from([0, 1, 2]),
            bones: Arc::from([identity()]),
            model: identity(),
            occluded_color: [240, 60, 90, 170],
        }]),
    }
}

fn change_pose(scene: &mut ExactScene) {
    scene.view_projection.data[7] = 0.1;
    let mut mesh = scene.avatars[0].clone();
    let mut bone = identity();
    bone.data[3] = -0.1;
    mesh.bones = Arc::from([bone]);
    mesh.model.data[3] = -0.25;
    mesh.occluded_color = [80, 120, 250, 230];
    scene.avatars = Arc::from([mesh]);
    let mut depth = scene.depth_meshes[0].clone();
    depth.model.data[3] = 0.7;
    scene.depth_meshes = Arc::from([depth]);
}

fn render_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ExactRenderer,
    scene: &ExactScene,
) -> Vec<u8> {
    let size = wgpu::Extent3d {
        width: 64,
        height: 64,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("exact cache pixel comparison"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("exact cache pixel readback"),
        size: 64 * 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    assert!(renderer.render(device, queue, &mut encoder, &view, scene, 64, 64));
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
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
        size,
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
    let pixels = readback.slice(..).get_mapped_range().to_vec();
    readback.unmap();
    pixels
}
