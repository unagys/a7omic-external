#![allow(non_upper_case_globals)]

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::shared::frame::{DepthMesh, ExactScene, SkinnedMesh};
use crate::shared::math::Mat4;

const depth_format: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const max_bones: usize = 256;

#[path = "cache.rs"]
mod cache;
mod draw;
mod mesh_upload;
use mesh_upload::create_depth_texture;
#[cfg(test)]
#[path = "../../../../tests/unit/platform/overlay/exact/cache/tests.rs"]
mod cache_tests;
#[path = "pipeline.rs"]
mod pipeline;
#[cfg(test)]
#[path = "../../../../tests/unit/platform/overlay/exact/tests.rs"]
mod tests;

use pipeline::PipelineState;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CameraUniform {
    view_projection: [f32; 16],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ObjectUniform {
    model: [f32; 16],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct TargetUniform {
    model: [f32; 16],
    color: [f32; 4],
    bone_count: u32,
    padding: [u32; 3],
}

struct DepthUpload {
    source: DepthMesh,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    object: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    index_count: u32,
}

struct TargetUpload {
    source: SkinnedMesh,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bones: wgpu::Buffer,
    bone_data: Vec<[f32; 16]>,
    target: wgpu::Buffer,
    occluded_bind_group: wgpu::BindGroup,
    index_count: u32,
}

pub(super) struct ExactRenderer {
    pipeline: PipelineState,
    camera: wgpu::Buffer,
    view_projection: Option<[f32; 16]>,
    depth: Vec<Option<DepthUpload>>,
    targets: Vec<Option<TargetUpload>>,
    depth_source: Option<Arc<[DepthMesh]>>,
    target_source: Option<Arc<[SkinnedMesh]>>,
    depth_texture: wgpu::Texture,
    depth_width: u32,
    depth_height: u32,
}

impl ExactRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {

        let depth_texture = create_depth_texture(device, 1, 1);

        Self {
            pipeline: pipeline::create(device, color_format),
            camera: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("fatomic exact camera"),
                contents: bytemuck::bytes_of(&CameraUniform::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
            view_projection: None,
            depth: Vec::new(),
            targets: Vec::new(),
            depth_source: None,
            target_source: None,
            depth_texture,
            depth_width: 1,
            depth_height: 1,
        }

    }
}

fn valid_mesh(vertex_count: usize, indices: &[u32]) -> Option<()> {

    if vertex_count < 3
        || vertex_count > u32::MAX as usize
        || indices.len() < 3
        || indices.len() > u32::MAX as usize
        || indices.len() % 3 != 0
        || indices.iter().any(|index| *index as usize >= vertex_count)
    {
        return None;
    }
    Some(())

}

fn gpu_matrix(matrix: Mat4) -> [f32; 16] {

    let mut transposed = [0.0; 16];
    for row in 0..4 {
        for column in 0..4 {
            transposed[column * 4 + row] = matrix.data[row * 4 + column];
        }
    }
    transposed

}
