use std::mem::size_of;

use wgpu::util::DeviceExt;

use crate::shared::frame::{DepthMesh, WorldMeshInstance, WorldScene};
use crate::shared::shared_math::{Mat4, Vec3};

use super::{
    DepthSignature, DepthUpload, GeometryUpload, InstanceData, SceneUniform, WorldRenderer,
    create_depth_texture,
};

impl WorldRenderer {
    pub(super) fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {

        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_camera = None;
        self.depth_texture = create_depth_texture(device, width, height);
        self.depth_view = self
            .depth_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.depth_width = width;
        self.depth_height = height;

    }

    pub(super) fn prepare_depth(&mut self, device: &wgpu::Device, scene: &WorldScene) {

        if std::sync::Arc::ptr_eq(&self.depth_source, &scene.depth_meshes) {
            return;
        }
        self.depth_bundle = None;
        self.depth_camera = None;
        self.depth_visibility.invalidate();
        let mut current = scene.depth_meshes.iter().collect::<Vec<_>>();
        current.sort_unstable_by_key(|mesh| depth_signature(mesh));
        let mut previous = std::mem::take(&mut self.depth_signatures)
            .into_iter()
            .zip(std::mem::take(&mut self.depth_uploads))
            .peekable();
        for mesh in current {
            let signature = depth_signature(mesh);
            while previous.peek().is_some_and(|(key, _)| *key < signature) {
                previous.next();
            }
            let upload = if previous.peek().is_some_and(|(key, _)| *key == signature) {
                previous.next().unwrap().1
            } else {
                if !valid_depth(&mesh) {
                    continue;
                }
                let Some(upload) = upload_depth_batches(device, &[mesh]).pop() else {
                    continue;
                };
                upload
            };
            self.depth_signatures.push(signature);
            self.depth_uploads.push(upload);
        }
        // retaining the immutable snapshot also prevents pointer reuse.
        self.depth_source = std::sync::Arc::clone(&scene.depth_meshes);

    }
}

pub(super) fn upload_geometry(
    device: &wgpu::Device,
    batch: &crate::shared::frame::WorldMeshBatch,
    instance_capacity: u64,
) -> GeometryUpload {
    GeometryUpload {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic world esp vertices"),
            contents: bytemuck::cast_slice(batch.vertices.as_ref()),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic world esp indices"),
            contents: bytemuck::cast_slice(batch.indices.as_ref()),
            usage: wgpu::BufferUsages::INDEX,
        }),
        instances: create_instance_buffer(device, instance_capacity),
        index_count: batch.indices.len() as u32,
        instance_capacity,
        instance_count: 0,
        source_vertices: std::sync::Arc::clone(&batch.vertices),
        source_indices: std::sync::Arc::clone(&batch.indices),
        instance_data: Vec::new(),
        generation: u64::MAX,
        bounds: super::__clip::bounds(&batch.vertices),
    }
}

pub(super) fn upload_depth_batches(
    device: &wgpu::Device,
    meshes: &[&DepthMesh],
) -> Vec<DepthUpload> {

    if let [mesh] = meshes {
        if mesh.model.data
            == [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]
        {
            return vec![upload_depth_batch(device, &mesh.vertices, &mesh.indices)];
        }
    }
    let mut uploads = Vec::new();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for mesh in meshes {
        if vertices.len().saturating_add(mesh.vertices.len()) > u32::MAX as usize
            || indices.len().saturating_add(mesh.indices.len()) > u32::MAX as usize
        {
            uploads.push(upload_depth_batch(device, &vertices, &indices));
            vertices.clear();
            indices.clear();
        }
        let base = vertices.len() as u32;
        vertices.extend(
            mesh.vertices
                .iter()
                .copied()
                .map(|vertex| transform_point(mesh.model, vertex)),
        );
        indices.extend(mesh.indices.iter().map(|index| base + index));
    }
    if !indices.is_empty() {
        uploads.push(upload_depth_batch(device, &vertices, &indices));
    }
    uploads

}

fn upload_depth_batch(device: &wgpu::Device, vertices: &[Vec3], indices: &[u32]) -> DepthUpload {
    DepthUpload {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic world esp depth vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic world esp depth indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        }),
        index_count: indices.len() as u32,
        bounds: crate::shared::__view::vertex_bounds(vertices),
    }
}

pub(super) struct ArcPointer;

impl ArcPointer {
    fn from_depth_vertices(vertices: &std::sync::Arc<[crate::shared::shared_math::Vec3]>) -> usize {
        std::sync::Arc::as_ptr(vertices) as *const () as usize
    }

    fn from_indices(indices: &std::sync::Arc<[u32]>) -> usize {
        std::sync::Arc::as_ptr(indices) as *const () as usize
    }
}

pub(super) fn create_instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("a7omic world esp instances"),
        size: size.max(size_of::<InstanceData>() as u64),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn valid_batch(vertex_count: usize, indices: &[u32], instance_count: usize) -> bool {
    vertex_count >= 3
        && vertex_count <= u32::MAX as usize
        && indices.len() >= 3
        && indices.len() <= u32::MAX as usize
        && indices.len() % 3 == 0
        && instance_count > 0
        && instance_count <= u32::MAX as usize
        && indices.iter().all(|index| (*index as usize) < vertex_count)
}

pub(super) fn valid_depth(mesh: &&DepthMesh) -> bool {

    #[cfg(test)]
    __depth_validations.with(|count| count.set(count.get() + 1));

    mesh.vertices.len() >= 3
        && mesh.vertices.len() <= u32::MAX as usize
        && mesh.indices.len() >= 3
        && mesh.indices.len() <= u32::MAX as usize
        && mesh.indices.len() % 3 == 0
        && mesh
            .indices
            .iter()
            .all(|index| (*index as usize) < mesh.vertices.len())
        && mesh.vertices.iter().all(|vertex| {
            [vertex.x, vertex.y, vertex.z]
                .into_iter()
                .all(f32::is_finite)
        })

}

#[cfg(test)]
thread_local! {
    pub(super) static __depth_validations: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn depth_signature(mesh: &DepthMesh) -> DepthSignature {
    DepthSignature {
        source: ArcPointer::from_depth_vertices(&mesh.vertices),
        index_source: ArcPointer::from_indices(&mesh.indices),
        vertex_count: mesh.vertices.len(),
        index_count: mesh.indices.len() as u32,
        model_bits: gpu_matrix(mesh.model).map(f32::to_bits),
    }
}

fn transform_point(matrix: Mat4, point: Vec3) -> Vec3 {
    Vec3 {
        x: point.x * matrix.data[0]
            + point.y * matrix.data[1]
            + point.z * matrix.data[2]
            + matrix.data[3],
        y: point.x * matrix.data[4]
            + point.y * matrix.data[5]
            + point.z * matrix.data[6]
            + matrix.data[7],
        z: point.x * matrix.data[8]
            + point.y * matrix.data[9]
            + point.z * matrix.data[10]
            + matrix.data[11],
    }
}

pub(super) fn instance_data(instance: &WorldMeshInstance) -> InstanceData {
    InstanceData {
        model: gpu_matrix(instance.model),
        fill_color: premultiplied(instance.fill_color),
        outline_color: premultiplied(instance.outline_color),
    }
}

pub(super) fn scene_uniform(
    matrix: Mat4,
    viewport_scale: [f32; 2],
    outline_width: f32,
    use_outline: bool,
    color_scale: f32,
) -> SceneUniform {
    SceneUniform {
        view_projection: gpu_matrix(matrix),
        viewport_scale,
        outline_width,
        use_outline: u32::from(use_outline),
        color_scale: [color_scale; 4],
    }
}

pub(super) fn premultiplied(color: [u8; 4]) -> [f32; 4] {

    let alpha = color[3] as f32 / 255.0;

    [
        color[0] as f32 / 255.0 * alpha,
        color[1] as f32 / 255.0 * alpha,
        color[2] as f32 / 255.0 * alpha,
        alpha,
    ]

}

pub(super) fn gpu_matrix(matrix: Mat4) -> [f32; 16] {

    let mut transposed = [0.0; 16];

    for row in 0..4 {
        for column in 0..4 {
            transposed[column * 4 + row] = matrix.data[row * 4 + column];
        }
    }
    transposed

}
