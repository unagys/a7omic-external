use std::collections::{HashMap, HashSet};
use std::mem::size_of;

use bytemuck::{Pod, Zeroable};

use crate::shared::frame::{DepthMesh, WorldScene};

const __SHADER: &str = include_str!("__world_overlay.wgsl");
const __DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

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

#[derive(Clone, Copy, Pod, Zeroable)]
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
    vertex_count: usize,
    index_count: u32,
    instance_capacity: u64,
    instance_count: u32,
    source: usize,
    generation: u64,
}

struct DepthUpload {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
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
    fill_pipeline: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    depth_uniform: wgpu::Buffer,
    depth_bind_group: wgpu::BindGroup,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    depth_width: u32,
    depth_height: u32,
    depth_uploads: Vec<DepthUpload>,
    depth_signatures: Vec<DepthSignature>,
    depth_source: std::sync::Arc<[DepthMesh]>,
    fill_uniform: wgpu::Buffer,
    outline_uniform: wgpu::Buffer,
    fill_bind_group: wgpu::BindGroup,
    outline_bind_group: wgpu::BindGroup,
    geometry: HashMap<u64, GeometryUpload>,
    generation: Option<u64>,
}

impl WorldRenderer {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("a7omic world esp shader"),
            source: wgpu::ShaderSource::Wgsl(__SHADER.into()),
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
        let fill_pipeline = create_pipeline(
            device,
            color_format,
            &shader,
            &pipeline_layout,
            None,
            wgpu::CompareFunction::Less,
            fill_stencil(),
            fill_depth_bias(),
            "a7omic world esp fill pipeline",
        );
        let outline_pipeline = create_pipeline(
            device,
            color_format,
            &shader,
            &pipeline_layout,
            Some(wgpu::Face::Front),
            wgpu::CompareFunction::GreaterEqual,
            outline_stencil(),
            Default::default(),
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
            fill_pipeline,
            outline_pipeline,
            depth_uniform,
            depth_bind_group,
            depth_texture,
            depth_view,
            depth_width: 1,
            depth_height: 1,
            depth_uploads: Vec::new(),
            depth_signatures: Vec::new(),
            depth_source: std::sync::Arc::from([]),
            fill_uniform,
            outline_uniform,
            fill_bind_group,
            outline_bind_group,
            geometry: HashMap::new(),
            generation: None,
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
        if !self.prepare(device, queue, scene) {
            return false;
        }
        self.prepare_depth(device, scene);
        self.resize_depth(device, width, height);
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
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_pipeline(&self.depth_pipeline);
        pass.set_bind_group(0, &self.depth_bind_group, &[]);
        for upload in &self.depth_uploads {
            pass.set_vertex_buffer(0, upload.vertices.slice(..));
            pass.set_index_buffer(upload.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..upload.index_count, 0, 0..1);
        }
        pass.set_stencil_reference(1);
        pass.set_pipeline(&self.fill_pipeline);
        pass.set_bind_group(0, &self.fill_bind_group, &[]);
        draw_batches(&mut pass, &self.geometry, scene);
        pass.set_pipeline(&self.outline_pipeline);
        pass.set_bind_group(0, &self.outline_bind_group, &[]);
        draw_batches(&mut pass, &self.geometry, scene);
        true
    }

    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &WorldScene) -> bool {
        if self.generation == Some(scene.generation) {
            return !self.geometry.is_empty();
        }

        let generation_changed = self.generation != Some(scene.generation);
        let mut active = generation_changed.then(|| HashSet::with_capacity(scene.batches.len()));
        let mut has_geometry = false;

        for batch in scene.batches.iter() {
            if !valid_batch(
                batch.vertices.len(),
                batch.indices.as_ref(),
                batch.instances.len(),
            ) {
                continue;
            }
            let required = (batch.instances.len() * size_of::<InstanceData>()) as u64;
            let source = ArcPointer::from_vertices(&batch.vertices);
            let stale = self.geometry.get(&batch.key).is_some_and(|upload| {
                upload.vertex_count != batch.vertices.len()
                    || upload.index_count != batch.indices.len() as u32
                    || upload.source != source
            });
            if stale {
                self.geometry.remove(&batch.key);
            }
            if !self.geometry.contains_key(&batch.key) {
                self.geometry
                    .insert(batch.key, upload_geometry(device, batch, required, source));
            }
            let Some(upload) = self.geometry.get_mut(&batch.key) else {
                continue;
            };
            if upload.instance_capacity < required {
                upload.instances = create_instance_buffer(device, required);
                upload.instance_capacity = required;
            }
            if upload.generation != scene.generation {
                let instances = batch
                    .instances
                    .iter()
                    .map(instance_data)
                    .collect::<Vec<_>>();

                queue.write_buffer(&upload.instances, 0, bytemuck::cast_slice(&instances));
                upload.instance_count = instances.len() as u32;
                upload.generation = scene.generation;
            }
            has_geometry = upload.instance_count > 0;
            if let Some(active) = active.as_mut() {
                active.insert(batch.key);
            }
        }
        if let Some(active) = active {
            self.geometry.retain(|key, _| active.contains(key));
            self.generation = Some(scene.generation);
        }
        has_geometry
    }

    fn prepare_depth(&mut self, device: &wgpu::Device, scene: &WorldScene) {
        if std::sync::Arc::ptr_eq(&self.depth_source, &scene.depth_meshes) {
            return;
        }
        let mut current = scene
            .depth_meshes
            .iter()
            .filter(|mesh| valid_depth(mesh))
            .collect::<Vec<_>>();
        current.sort_unstable_by_key(|mesh| depth_signature(mesh));
        let signatures = current
            .iter()
            .map(|mesh| depth_signature(mesh))
            .collect::<Vec<_>>();
        if signatures != self.depth_signatures {
            self.depth_uploads = upload_depth_batches(device, &current);
            self.depth_signatures = signatures;
        }
        // retaining the immutable snapshot also prevents pointer reuse.
        self.depth_source = std::sync::Arc::clone(&scene.depth_meshes);
    }

    fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_texture = create_depth_texture(device, width, height);
        self.depth_view = self
            .depth_texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.depth_width = width;
        self.depth_height = height;
    }
}
