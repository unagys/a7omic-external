use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::shared::frame::{DepthMesh, ExactScene, SkinnedMesh};
use crate::shared::math::Mat4;

const __DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const __MAX_BONES: usize = 256;

#[path = "exact_overlay_pipeline.rs"]
mod pipeline;
#[cfg(test)]
#[path = "exact_overlay_tests.rs"]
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
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    index_count: u32,
}

struct TargetUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    occluded_bind_group: wgpu::BindGroup,
    index_count: u32,
}

pub(super) struct ExactRenderer {
    pipeline: PipelineState,
    depth_texture: wgpu::Texture,
    depth_width: u32,
    depth_height: u32,
}

impl ExactRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let depth_texture = create_depth_texture(device, 1, 1);

        Self {
            pipeline: pipeline::create(device, color_format),
            depth_texture,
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
            .filter_map(|mesh| self.upload_target(device, scene, mesh))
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
                label: Some("fatomic exact scene depth pass"),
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
                label: Some("fatomic exact occluded avatar pass"),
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
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline.target_occluded);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in &targets {
                pass.set_bind_group(1, &mesh.occluded_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }
        true
    }

    fn upload_depth(
        &self,
        device: &wgpu::Device,
        scene: &ExactScene,
        mesh: &DepthMesh,
    ) -> Option<DepthUpload> {
        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        let camera = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact depth camera"),
            contents: bytemuck::bytes_of(&CameraUniform {
                view_projection: gpu_matrix(scene.view_projection),
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let object = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact depth object"),
            contents: bytemuck::bytes_of(&ObjectUniform {
                model: gpu_matrix(mesh.model),
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact depth vertices"),
            contents: bytemuck::cast_slice(mesh.vertices.as_ref()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact depth indices"),
            contents: bytemuck::cast_slice(mesh.indices.as_ref()),
            usage: wgpu::BufferUsages::INDEX,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fatomic exact depth bind group"),
            layout: &self.pipeline.depth_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: object.as_entire_binding(),
                },
            ],
        });
        Some(DepthUpload {
            vertices,
            indices,
            bind_group,
            index_count: mesh.indices.len() as u32,
        })
    }

    fn upload_target(
        &self,
        device: &wgpu::Device,
        scene: &ExactScene,
        mesh: &SkinnedMesh,
    ) -> Option<TargetUpload> {
        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        if mesh.bones.is_empty()
            || mesh.bones.len() > __MAX_BONES
            || mesh.vertices.iter().any(|vertex| {
                vertex.position.iter().any(|value| !value.is_finite())
                    || vertex.normal.iter().any(|value| !value.is_finite())
                    || vertex.weights.iter().any(|value| !value.is_finite())
                    || vertex
                        .joints
                        .iter()
                        .any(|joint| *joint as usize >= mesh.bones.len())
            })
            || mesh
                .bones
                .iter()
                .any(|bone| bone.data.iter().any(|value| !value.is_finite()))
        {
            return None;
        }
        let camera = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact target camera"),
            contents: bytemuck::bytes_of(&CameraUniform {
                view_projection: gpu_matrix(scene.view_projection),
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bone_data = mesh
            .bones
            .iter()
            .copied()
            .map(gpu_matrix)
            .collect::<Vec<_>>();
        let bones = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact target bones"),
            contents: bytemuck::cast_slice(&bone_data),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact target vertices"),
            contents: bytemuck::cast_slice(mesh.vertices.as_ref()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact target indices"),
            contents: bytemuck::cast_slice(mesh.indices.as_ref()),
            usage: wgpu::BufferUsages::INDEX,
        });
        let occluded_bind_group = self.target_bind_group(
            device,
            "fatomic exact occluded target",
            &camera,
            &bones,
            mesh,
            mesh.occluded_color,
        );
        Some(TargetUpload {
            vertices,
            indices,
            occluded_bind_group,
            index_count: mesh.indices.len() as u32,
        })
    }

    fn target_bind_group(
        &self,
        device: &wgpu::Device,
        label: &str,
        camera: &wgpu::Buffer,
        bones: &wgpu::Buffer,
        mesh: &SkinnedMesh,
        color: [u8; 4],
    ) -> wgpu::BindGroup {
        let alpha = color[3] as f32 / 255.0;
        let target = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(&TargetUniform {
                model: gpu_matrix(mesh.model),
                color: [
                    color[0] as f32 / 255.0 * alpha,
                    color[1] as f32 / 255.0 * alpha,
                    color[2] as f32 / 255.0 * alpha,
                    alpha,
                ],
                bone_count: mesh.bones.len() as u32,
                padding: [0; 3],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.pipeline.target_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: target.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: bones.as_entire_binding(),
                },
            ],
        })
    }

    fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_texture = create_depth_texture(device, width, height);
        self.depth_width = width;
        self.depth_height = height;
    }
}

fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fatomic exact scene depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: __DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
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
