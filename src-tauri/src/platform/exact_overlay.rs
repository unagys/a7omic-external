use std::mem::size_of;
use std::sync::Arc;

use crate::shared::frame::{DepthMesh, ExactMeshStyle, ExactScene, MeshVertex, SkinnedMesh};
use crate::shared::shared_math::Mat4;
use bytemuck::{Pod, Zeroable};

const __depth_format: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const __max_bones: usize = 256;

#[path = "exact_overlay/__bundles.rs"]
mod __bundles;
#[path = "exact_overlay/__renderer.rs"]
mod __renderer;
mod __uploads;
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
    viewport_scale: [f32; 2],
    padding: [f32; 2],
}

#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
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
    index_count: u32,
    bounds: [crate::shared::shared_math::Vec3; 2],
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct DepthSignature {
    vertices: usize,
    indices: usize,
    vertex_count: usize,
    index_count: usize,
    model: [u32; 16],
}

struct TargetBinding {
    bind_group: wgpu::BindGroup,
    value: TargetUniform,
}

struct TargetUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bones: wgpu::Buffer,
    bone_offset: usize,
    bone_data: Vec<[f32; 16]>,
    uniform_offset: usize,
    uniform_stride: usize,
    uniform_data: Vec<u8>,
    occluded: TargetBinding,
    glow_outer: TargetBinding,
    glow_inner: TargetBinding,
    outline: TargetBinding,
    cutout: TargetBinding,
    index_count: u32,
    source_vertices: Arc<[MeshVertex]>,
    source_indices: Arc<[u32]>,
    bone_count: usize,
    style: ExactMeshStyle,
}

pub(super) struct ExactRenderer {
    pipeline: PipelineState,
    camera: wgpu::Buffer,
    depth_bind_group: wgpu::BindGroup,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    silhouette_depth: wgpu::Texture,
    silhouette_view: wgpu::TextureView,
    world_depth_bind_group: wgpu::BindGroup,
    depth_width: u32,
    depth_height: u32,
    depth_camera: Option<[f32; 16]>,
    depth_source: Arc<[DepthMesh]>,
    depth_signatures: Vec<DepthSignature>,
    depth_uploads: Vec<DepthUpload>,
    pub(super) depth_visibility: super::__depth_view::DepthView,
    target_source: Arc<[SkinnedMesh]>,
    target_uploads: Vec<TargetUpload>,
    color_format: wgpu::TextureFormat,
    depth_bundle: Option<wgpu::RenderBundle>,
    avatar_bundle: Option<wgpu::RenderBundle>,
    front_bundle: Option<wgpu::RenderBundle>,
    fill_bundle: Option<wgpu::RenderBundle>,
    uploads: __uploads::Uploads,
    scene_active: bool,
    #[cfg(test)]
    target_preparations: usize,
}

impl ExactRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let pipeline = pipeline::create(device, color_format);
        let depth_texture = create_depth_texture(device, 1, 1);
        let depth_view = depth_texture.create_view(&Default::default());
        let silhouette_depth = create_depth_texture(device, 1, 1);
        let silhouette_view = silhouette_depth.create_view(&Default::default());
        let world_depth_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a7omic silhouette world depth"),
            layout: &pipeline.world_depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&depth_view),
            }],
        });
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic exact scene camera"),
            size: size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let depth_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a7omic exact depth bind group"),
            layout: &pipeline.depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });

        Self {
            pipeline,
            camera,
            depth_bind_group,
            depth_texture,
            depth_view,
            silhouette_depth,
            silhouette_view,
            world_depth_bind_group,
            depth_width: 1,
            depth_height: 1,
            depth_camera: None,
            depth_source: Arc::from([]),
            depth_signatures: Vec::new(),
            depth_uploads: Vec::new(),
            depth_visibility: super::__depth_view::DepthView::default(),
            target_source: Arc::from([]),
            target_uploads: Vec::new(),
            color_format,
            depth_bundle: None,
            avatar_bundle: None,
            front_bundle: None,
            fill_bundle: None,
            uploads: Default::default(),
            scene_active: false,
            #[cfg(test)]
            target_preparations: 0,
        }
    }

    pub(super) fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        scene: &ExactScene,
        width: u32,
        height: u32,
    ) -> bool {
        queue.write_buffer(
            &self.camera,
            0,
            bytemuck::bytes_of(&CameraUniform {
                view_projection: gpu_matrix(scene.view_projection),
                viewport_scale: [2.0 / width.max(1) as f32, 2.0 / height.max(1) as f32],
                padding: [0.0; 2],
            }),
        );
        self.prepare_depth(device, scene);
        self.prepare_targets(device, queue, scene);
        self.uploads.flush(device, queue, encoder);
        if self.target_uploads.is_empty() {
            return false;
        }
        self.resize_depth(device, width, height);
        if self.depth_visibility.update(
            scene.view_projection,
            self.depth_uploads.iter().map(|upload| upload.bounds),
        ) {
            self.depth_bundle = None;
        }
        self.prepare_bundles(device);
        let depth_view = &self.depth_view;

        if self.depth_camera != Some(scene.view_projection.data) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic exact scene depth pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.execute_bundles(self.depth_bundle.iter());
            self.depth_camera = Some(scene.view_projection.data);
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
            pass.execute_bundles(self.avatar_bundle.iter());
        }
        if !self.depth_uploads.is_empty()
            && self
                .target_uploads
                .iter()
                .any(|mesh| mesh.style == ExactMeshStyle::Silhouette)
        {
            self.render_silhouette_fill(encoder, color_view);
        }
        true
    }

    pub(super) fn deactivate(&mut self) {
        if !self.scene_active {
            return;
        }
        self.scene_active = false;
        self.depth_camera = None;
        self.depth_source = Arc::from([]);
        self.depth_signatures = Vec::new();
        self.depth_uploads = Vec::new();
        self.depth_visibility.clear();
        self.target_source = Arc::from([]);
        self.target_uploads = Vec::new();
        self.depth_bundle = None;
        self.avatar_bundle = None;
        self.front_bundle = None;
        self.fill_bundle = None;
        self.uploads.clear();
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
        format: __depth_format,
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

fn valid_target(mesh: &SkinnedMesh) -> bool {
    valid_mesh(mesh.vertices.len(), mesh.indices.as_ref()).is_some()
        && valid_pose(mesh)
        && mesh.vertices.iter().all(|vertex| {
            vertex.position.iter().all(|value| value.is_finite())
                && vertex.normal.iter().all(|value| value.is_finite())
                && vertex.weights.iter().all(|value| value.is_finite())
                && vertex
                    .joints
                    .iter()
                    .all(|joint| (*joint as usize) < mesh.bones.len())
        })
}

fn valid_pose(mesh: &SkinnedMesh) -> bool {
    !mesh.bones.is_empty()
        && mesh.bones.len() <= __max_bones
        && mesh
            .bones
            .iter()
            .all(|bone| bone.data.iter().all(|value| value.is_finite()))
}

fn target_uniform(mesh: &SkinnedMesh, color: [u8; 4], outline_width: f32) -> TargetUniform {
    let alpha = color[3] as f32 / 255.0;

    TargetUniform {
        model: gpu_matrix(mesh.model),
        color: [
            color[0] as f32 / 255.0 * alpha,
            color[1] as f32 / 255.0 * alpha,
            color[2] as f32 / 255.0 * alpha,
            alpha,
        ],
        bone_count: mesh.bones.len() as u32,
        outline_width,
        padding: [
            u32::from(matches!(
                mesh.style,
                ExactMeshStyle::Silhouette | ExactMeshStyle::Outline
            )),
            0,
        ],
    }
}

impl TargetUpload {
    fn matches(&self, mesh: &SkinnedMesh) -> bool {
        Arc::ptr_eq(&self.source_vertices, &mesh.vertices)
            && Arc::ptr_eq(&self.source_indices, &mesh.indices)
            && self.index_count == mesh.indices.len() as u32
            && self.bone_count == mesh.bones.len()
    }

    fn update(&mut self, uploads: &mut __uploads::Uploads, mesh: &SkinnedMesh, force: bool) {
        let mut bones_changed = force || self.bone_data.len() != mesh.bones.len();
        if self.bone_data.len() != mesh.bones.len() {
            self.bone_data.clear();
            self.bone_data
                .extend(mesh.bones.iter().copied().map(gpu_matrix));
        } else {
            for (cached, bone) in self.bone_data.iter_mut().zip(mesh.bones.iter().copied()) {
                let next = gpu_matrix(bone);

                bones_changed |= *cached != next;
                *cached = next;
            }
        }
        if bones_changed {
            uploads.push(self.bone_offset, bytemuck::cast_slice(&self.bone_data));
        }
        let occluded = if matches!(
            mesh.style,
            ExactMeshStyle::Silhouette | ExactMeshStyle::Outline
        ) {
            layer_color(mesh.occluded_color, 0.08)
        } else {
            mesh.occluded_color
        };
        let glow_outer = if matches!(
            mesh.style,
            ExactMeshStyle::Silhouette | ExactMeshStyle::Outline
        ) {
            [5, 11, 14, mesh.occluded_color[3]]
        } else {
            layer_color(mesh.occluded_color, 0.18)
        };
        let mut changed = update_target(&mut self.occluded, mesh, occluded, 0.0);
        self.style = mesh.style;
        if mesh.style != ExactMeshStyle::OccludedFill {
            changed |= update_target(
                &mut self.glow_outer,
                mesh,
                glow_outer,
                if matches!(
                    mesh.style,
                    ExactMeshStyle::Silhouette | ExactMeshStyle::Outline
                ) {
                    2.6
                } else {
                    7.0
                },
            );
            if mesh.style == ExactMeshStyle::SilhouetteGlow {
                changed |= update_target(
                    &mut self.glow_inner,
                    mesh,
                    layer_color(mesh.occluded_color, 0.34),
                    4.0,
                );
            }
            changed |= update_target(&mut self.outline, mesh, mesh.occluded_color, 1.65);
            changed |= update_target(&mut self.cutout, mesh, [0; 4], 0.0);
        }
        if changed || force {
            for (slot, binding) in [
                &self.occluded,
                &self.glow_outer,
                &self.glow_inner,
                &self.outline,
                &self.cutout,
            ]
            .into_iter()
            .enumerate()
            {
                let offset = slot * self.uniform_stride;
                self.uniform_data[offset..offset + size_of::<TargetUniform>()]
                    .copy_from_slice(bytemuck::bytes_of(&binding.value));
            }
            uploads.push(self.uniform_offset, &self.uniform_data);
        }
    }
}

fn update_target(
    binding: &mut TargetBinding,
    mesh: &SkinnedMesh,
    color: [u8; 4],
    outline_width: f32,
) -> bool {
    let value = target_uniform(mesh, color, outline_width);
    if binding.value == value {
        return false;
    }
    binding.value = value;
    true
}
