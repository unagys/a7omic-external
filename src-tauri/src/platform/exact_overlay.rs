use bytemuck::{Pod, Zeroable};

use crate::shared::frame::{DepthMesh, ExactMeshStyle, ExactScene, SkinnedMesh};
use crate::shared::shared_math::Mat4;

const __DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const __MAX_BONES: usize = 256;

#[path = "exact_overlay_pipeline.rs"]
mod pipeline;
#[path = "exact_overlay/__renderer.rs"]
mod __renderer;
#[cfg(test)]
#[path = "exact_overlay_tests.rs"]
mod tests;

use pipeline::PipelineState;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CameraUniform {
    view_projection: [f32; 16],
    viewport_scale: [f32; 2],
    padding: [f32; 2],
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
    outline_width: f32,
    padding: [u32; 2],
}

struct DepthUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    index_count: u32,
}

struct TargetUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    occluded_bind_group: wgpu::BindGroup,
    glow_outer_bind_group: wgpu::BindGroup,
    glow_inner_bind_group: wgpu::BindGroup,
    outline_bind_group: wgpu::BindGroup,
    cutout_bind_group: wgpu::BindGroup,
    index_count: u32,
    style: ExactMeshStyle,
}

pub(super) struct ExactRenderer {
    pipeline: PipelineState,
    depth_texture: wgpu::Texture,
    silhouette_depth: Option<wgpu::Texture>,
    depth_width: u32,
    depth_height: u32,
}

impl ExactRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let depth_texture = create_depth_texture(device, 1, 1);

        Self {
            pipeline: pipeline::create(device, color_format),
            depth_texture,
            silhouette_depth: None,
            depth_width: 1,
            depth_height: 1,
        }
    }

    pub(super) fn render(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        scene: &ExactScene,
        width: u32,
        height: u32,
    ) -> bool {
        let depth = scene
            .depth_meshes
            .iter()
            .filter_map(|mesh| self.upload_depth(device, scene, mesh))
            .collect::<Vec<_>>();
        let targets = scene
            .avatars
            .iter()
            .filter_map(|mesh| self.upload_target(device, scene, mesh, width, height))
            .collect::<Vec<_>>();
        if targets.is_empty() {
            return false;
        }
        self.resize_depth(device, width, height);
        let depth_view = self
            .depth_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic exact scene depth pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline.depth);
            for mesh in &depth {
                pass.set_bind_group(0, &mesh.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic exact occluded avatar pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline.target_occluded);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in targets
                .iter()
                .filter(|mesh| mesh.style == ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.occluded_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }

            pass.set_pipeline(&self.pipeline.target_outline);
            for mesh in targets
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.glow_outer_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            for mesh in targets
                .iter()
                .filter(|mesh| mesh.style == ExactMeshStyle::SilhouetteGlow)
            {
                pass.set_bind_group(1, &mesh.glow_inner_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            for mesh in targets
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.outline_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            pass.set_pipeline(&self.pipeline.target_cutout);
            for mesh in targets
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.cutout_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }
        if !depth.is_empty() && targets.iter().any(|mesh| mesh.style == ExactMeshStyle::Silhouette) {
            self.render_silhouette_fill(device, encoder, color_view, &depth_view, &targets);
        }
        true
    }

}

fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a7omic exact scene depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: __DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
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

fn layer_color(mut color: [u8; 4], scale: f32) -> [u8; 4] {
    color[3] = (color[3] as f32 * scale).round().clamp(0.0, 255.0) as u8;
    color
}
