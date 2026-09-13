use std::collections::{HashMap, HashSet};
use std::mem::size_of;

use bytemuck::{Pod, Zeroable};

use crate::shared::frame::{DepthMesh, WorldScene};

const __shader: &str = include_str!("__world_overlay.wgsl");
const __depth_format: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

#[path = "__world_overlay/__bundles.rs"]
mod __bundles;
mod __clip;
#[path = "__world_overlay/__pipeline.rs"]
mod __pipeline;
#[path = "__world_overlay/__upload.rs"]
mod __upload;

use __pipeline::*;
use __upload::*;

#[cfg(test)]
#[path = "__world_overlay_tests.rs"]
mod tests;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct SceneUniform {
    view_projection: [f32; 16],
    viewport_scale: [f32; 2],
    outline_width: f32,
    use_outline: u32,
    color_scale: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
struct InstanceData {
    model: [f32; 16],
    fill_color: [f32; 4],
    outline_color: [f32; 4],
}

struct GeometryUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    index_count: u32,
    instance_capacity: u64,
    instance_count: u32,
    source_vertices: std::sync::Arc<[crate::shared::frame::MeshVertex]>,
    source_indices: std::sync::Arc<[u32]>,
    instance_data: Vec<InstanceData>,
    generation: u64,
    bounds: [crate::shared::shared_math::Vec3; 2],
}

struct DepthUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    bounds: [crate::shared::shared_math::Vec3; 2],
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct DepthSignature {
    source: usize,
    index_source: usize,
    vertex_count: usize,
    index_count: u32,
    model_bits: [u32; 16],
}

pub(super) struct WorldRenderer {
    depth_pipeline: wgpu::RenderPipeline,
    visible_pipeline: wgpu::RenderPipeline,
    fill_pipeline: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    depth_uniform: wgpu::Buffer,
    depth_bind_group: wgpu::BindGroup,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    depth_width: u32,
    depth_height: u32,
    depth_camera: Option<[f32; 16]>,
    depth_clip: [u32; 4],
    #[cfg(test)]
    pub(super) depth_clip_disabled: bool,
    depth_uploads: Vec<DepthUpload>,
    pub(super) depth_visibility: super::__depth_view::DepthView,
    depth_signatures: Vec<DepthSignature>,
    depth_source: std::sync::Arc<[DepthMesh]>,
    fill_uniform: wgpu::Buffer,
    outline_uniform: wgpu::Buffer,
    fill_bind_group: wgpu::BindGroup,
    outline_bind_group: wgpu::BindGroup,
    geometry: HashMap<u64, GeometryUpload>,
    active: HashSet<u64>,
    generation: Option<u64>,
    color_format: wgpu::TextureFormat,
    depth_bundle: Option<wgpu::RenderBundle>,
    object_bundle: Option<wgpu::RenderBundle>,
    draws: Vec<(u64, u32)>,
    next_draws: Vec<(u64, u32)>,
    scene_active: bool,
}

impl WorldRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("a7omic world esp shader"),
            source: wgpu::ShaderSource::Wgsl(__shader.into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("a7omic world esp scene layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("a7omic world esp pipeline layout"),
            bind_group_layouts: &[&bind_layout],
            push_constant_ranges: &[],
        });
        let depth_pipeline = create_depth_pipeline(device, color_format, &shader, &pipeline_layout);
        let visible_pipeline = create_pipeline(
            device,
            color_format,
            &shader,
            &pipeline_layout,
            None,
            wgpu::CompareFunction::GreaterEqual,
            visible_stencil(),
            fill_depth_bias(),
            wgpu::ColorWrites::empty(),
            "a7omic world esp visible surface mask",
        );
        let fill_pipeline = create_pipeline(
            device,
            color_format,
            &shader,
            &pipeline_layout,
            None,
            wgpu::CompareFunction::Less,
            fill_stencil(),
            fill_depth_bias(),
            wgpu::ColorWrites::ALL,
            "a7omic world esp fill pipeline",
        );
        let outline_pipeline = create_pipeline(
            device,
            color_format,
            &shader,
            &pipeline_layout,
            Some(wgpu::Face::Front),
            wgpu::CompareFunction::Always,
            outline_stencil(),
            Default::default(),
            wgpu::ColorWrites::ALL,
            "a7omic world esp outline pipeline",
        );
        let create_uniform = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size_of::<SceneUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let fill_uniform = create_uniform("a7omic world esp fill scene");
        let outline_uniform = create_uniform("a7omic world esp outline scene");
        let depth_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a7omic world esp depth scene"),
            size: size_of::<SceneUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let create_bind_group = |label: &str, buffer: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &bind_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            })
        };
        let fill_bind_group = create_bind_group("a7omic world esp fill bind", &fill_uniform);
        let outline_bind_group =
            create_bind_group("a7omic world esp outline bind", &outline_uniform);
        let depth_bind_group = create_bind_group("a7omic world esp depth bind", &depth_uniform);

        let depth_texture = create_depth_texture(device, 1, 1);
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            depth_pipeline,
            visible_pipeline,
            fill_pipeline,
            outline_pipeline,
            depth_uniform,
            depth_bind_group,
            depth_texture,
            depth_view,
            depth_width: 1,
            depth_height: 1,
            depth_camera: None,
            depth_clip: [0; 4],
            #[cfg(test)]
            depth_clip_disabled: false,
            depth_uploads: Vec::new(),
            depth_visibility: super::__depth_view::DepthView::default(),
            depth_signatures: Vec::new(),
            depth_source: std::sync::Arc::from([]),
            fill_uniform,
            outline_uniform,
            fill_bind_group,
            outline_bind_group,
            geometry: HashMap::new(),
            active: HashSet::new(),
            generation: None,
            color_format,
            depth_bundle: None,
            object_bundle: None,
            draws: Vec::new(),
            next_draws: Vec::new(),
            scene_active: false,
        }
    }

    pub(super) fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        scene: &WorldScene,
        width: u32,
        height: u32,
        load: bool,
    ) -> bool {
        self.scene_active = true;
        let targets_changed = self.generation != Some(scene.generation);
        if !self.prepare(device, queue, scene) {
            return false;
        }
        self.prepare_depth(device, scene);
        self.resize_depth(device, width, height);
        if self.depth_visibility.update(
            scene.view_projection,
            self.depth_uploads.iter().map(|upload| upload.bounds),
        ) {
            self.depth_bundle = None;
        }
        self.prepare_bundles(device);
        let clip = if !targets_changed && self.depth_camera == Some(scene.view_projection.data) {
            self.depth_clip
        } else {
            self.depth_clip(scene, width, height)
        };
        let redraw_depth = self.depth_camera != Some(scene.view_projection.data)
            || !__clip::contains(self.depth_clip, clip);
        let depth_view = &self.depth_view;
        let viewport_scale = [2.0 / width.max(1) as f32, 2.0 / height.max(1) as f32];

        queue.write_buffer(
            &self.depth_uniform,
            0,
            bytemuck::bytes_of(&scene_uniform(
                scene.view_projection,
                [0.0; 2],
                0.0,
                false,
                1.0,
            )),
        );

        queue.write_buffer(
            &self.fill_uniform,
            0,
            bytemuck::bytes_of(&scene_uniform(
                scene.view_projection,
                viewport_scale,
                0.0,
                false,
                1.0,
            )),
        );
        queue.write_buffer(
            &self.outline_uniform,
            0,
            bytemuck::bytes_of(&scene_uniform(
                scene.view_projection,
                viewport_scale,
                1.55,
                true,
                1.0,
            )),
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("a7omic world esp pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if load {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: if redraw_depth {
                        wgpu::LoadOp::Clear(0.0)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        if redraw_depth && clip[2] > 0 && clip[3] > 0 {
            pass.set_scissor_rect(clip[0], clip[1], clip[2], clip[3]);
            pass.execute_bundles(self.depth_bundle.iter());
        }
        pass.set_scissor_rect(0, 0, width, height);
        // wgpu forwards stencil reference only after a stencil-using pipeline is active.
        pass.set_pipeline(&self.fill_pipeline);
        pass.set_stencil_reference(1);
        pass.execute_bundles(self.object_bundle.iter());
        self.depth_camera = Some(scene.view_projection.data);
        if redraw_depth {
            self.depth_clip = clip;
        }
        true
    }

    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &WorldScene) -> bool {
        self.scene_active = true;
        if self.generation == Some(scene.generation) {
            return !self.geometry.is_empty();
        }

        self.active.clear();
        let mut has_geometry = false;

        for batch in scene.batches.iter() {
            if batch.instances.is_empty() || batch.instances.len() > u32::MAX as usize {
                continue;
            }
            let required = (batch.instances.len() * size_of::<InstanceData>()) as u64;
            let reusable = self.geometry.get(&batch.key).is_some_and(|upload| {
                std::sync::Arc::ptr_eq(&upload.source_vertices, &batch.vertices)
                    && std::sync::Arc::ptr_eq(&upload.source_indices, &batch.indices)
            });
            if !reusable {
                if !valid_batch(batch.vertices.len(), &batch.indices, batch.instances.len()) {
                    continue;
                }
                self.geometry
                    .insert(batch.key, upload_geometry(device, batch, required));
                self.object_bundle = None;
            }
            let Some(upload) = self.geometry.get_mut(&batch.key) else {
                continue;
            };
            if upload.instance_capacity < required {
                upload.instances = create_instance_buffer(device, required);
                upload.instance_capacity = required;
                self.object_bundle = None;
            }
            if upload.generation != scene.generation {
                if !batch
                    .instances
                    .iter()
                    .map(instance_data)
                    .eq(upload.instance_data.iter().copied())
                {
                    upload.instance_data.clear();
                    upload
                        .instance_data
                        .extend(batch.instances.iter().map(instance_data));
                    queue.write_buffer(
                        &upload.instances,
                        0,
                        bytemuck::cast_slice(&upload.instance_data),
                    );
                }
                upload.instance_count = upload.instance_data.len() as u32;
                upload.generation = scene.generation;
            }
            has_geometry |= upload.instance_count > 0;
            self.active.insert(batch.key);
        }
        self.geometry.retain(|key, _| self.active.contains(key));
        self.next_draws.clear();
        self.next_draws
            .extend(scene.batches.iter().filter_map(|batch| {
                let upload = self.geometry.get(&batch.key)?;
                Some((batch.key, upload.instance_count))
            }));
        if self.draws != self.next_draws {
            self.object_bundle = None;
            std::mem::swap(&mut self.draws, &mut self.next_draws);
        }
        self.generation = Some(scene.generation);
        has_geometry
    }

    pub(super) fn deactivate(&mut self) {
        if !self.scene_active {
            return;
        }
        self.scene_active = false;
        self.depth_camera = None;
        self.depth_clip = [0; 4];
        self.depth_uploads = Vec::new();
        self.depth_visibility.clear();
        self.depth_signatures = Vec::new();
        self.depth_source = std::sync::Arc::from([]);
        self.geometry = HashMap::new();
        self.active = HashSet::new();
        self.generation = None;
        self.depth_bundle = None;
        self.object_bundle = None;
        self.draws = Vec::new();
        self.next_draws = Vec::new();
    }
}
