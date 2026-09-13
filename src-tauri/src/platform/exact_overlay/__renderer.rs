use std::collections::{HashMap, VecDeque};

use wgpu::util::DeviceExt;

use super::*;

impl ExactRenderer {
    pub(super) fn render_silhouette_fill(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
    ) {
        let front_view = &self.silhouette_view;
        {
            // only the nearest character surface may receive occluded fill.
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic silhouette front surface"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &front_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.execute_bundles(self.front_bundle.iter());
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic silhouette wall-clipped fill"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &front_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.execute_bundles(self.fill_bundle.iter());
        }
    }

    pub(super) fn prepare_depth(&mut self, device: &wgpu::Device, scene: &ExactScene) {
        self.scene_active = true;
        if Arc::ptr_eq(&self.depth_source, &scene.depth_meshes) {
            return;
        }
        self.depth_bundle = None;
        self.depth_camera = None;
        self.depth_visibility.invalidate();
        let mut meshes = scene.depth_meshes.iter().collect::<Vec<_>>();
        meshes.sort_unstable_by_key(|mesh| depth_signature(mesh));
        let mut previous = std::mem::take(&mut self.depth_signatures)
            .into_iter()
            .zip(std::mem::take(&mut self.depth_uploads))
            .peekable();
        for mesh in meshes {
            let signature = depth_signature(mesh);
            while previous.peek().is_some_and(|(key, _)| *key < signature) {
                previous.next();
            }
            let upload = if previous.peek().is_some_and(|(key, _)| *key == signature) {
                previous.next().unwrap().1
            } else {
                if valid_mesh(mesh.vertices.len(), mesh.indices.as_ref()).is_none() {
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
        self.depth_source = Arc::clone(&scene.depth_meshes);
    }

    pub(super) fn prepare_targets(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        scene: &ExactScene,
    ) {
        self.scene_active = true;
        if Arc::ptr_eq(&self.target_source, &scene.avatars) {
            return;
        }
        #[cfg(test)]
        {
            self.target_preparations += 1;
        }
        let bones = scene
            .avatars
            .iter()
            .filter(|mesh| valid_pose(mesh))
            .map(|mesh| mesh.bones.len())
            .max()
            .unwrap_or(0);
        self.uploads.prepare(device, scene.avatars.len(), bones);
        let Some(buffer) = self.uploads.buffer.clone() else {
            self.target_source = Arc::clone(&scene.avatars);
            return;
        };
        let mut slot = 0;
        let mut changed = false;
        let key = |vertices: &Arc<[MeshVertex]>, indices: &Arc<[u32]>, bones: usize| {
            (
                Arc::as_ptr(vertices) as *const () as usize,
                Arc::as_ptr(indices) as *const () as usize,
                indices.len(),
                bones,
            )
        };
        let mut previous = None::<HashMap<_, VecDeque<TargetUpload>>>;
        for mesh in scene.avatars.iter().filter(|mesh| valid_pose(mesh)) {
            let bone_offset = slot * self.uploads.stride;
            let uniform_offset = bone_offset + self.uploads.bone_bytes;
            let mut force = false;
            if previous.is_none()
                && self
                    .target_uploads
                    .get(slot)
                    .is_some_and(|upload| !upload.matches(mesh))
            {
                // keep unmatched uploads until later meshes can claim them.
                let mut remaining = HashMap::<_, VecDeque<_>>::new();
                for upload in self.target_uploads.drain(slot..) {
                    remaining
                        .entry(key(
                            &upload.source_vertices,
                            &upload.source_indices,
                            upload.bone_count,
                        ))
                        .or_default()
                        .push_back(upload);
                }
                previous = Some(remaining);
                changed = true;
            }
            if let Some(upload) = previous.as_mut().and_then(|remaining| {
                remaining
                    .get_mut(&key(&mesh.vertices, &mesh.indices, mesh.bones.len()))
                    .and_then(VecDeque::pop_front)
            }) {
                self.target_uploads.push(upload);
            }
            if self.target_uploads.get(slot).is_none() {
                // immutable geometry was already validated when its upload was created.
                if !valid_target(mesh) {
                    continue;
                }
                changed = true;
                let upload = self.upload_target(device, mesh, &buffer, bone_offset, uniform_offset);
                force = true;
                self.target_uploads.push(upload);
            }
            let upload = &self.target_uploads[slot];
            if upload.bones != buffer
                || upload.bone_offset != bone_offset
                || upload.uniform_offset != uniform_offset
            {
                let layers = [
                    &upload.occluded,
                    &upload.glow_outer,
                    &upload.glow_inner,
                    &upload.outline,
                    &upload.cutout,
                ]
                .map(|binding| binding.value);
                let [occluded, glow_outer, glow_inner, outline, cutout] =
                    std::array::from_fn(|layer| {
                        self.target_bind_group(
                            device,
                            &buffer,
                            bone_offset,
                            mesh.bones.len(),
                            uniform_offset + layer * self.uploads.uniform_stride,
                            layers[layer],
                        )
                    });
                let upload = &mut self.target_uploads[slot];
                upload.bones = buffer.clone();
                upload.bone_offset = bone_offset;
                upload.uniform_offset = uniform_offset;
                upload.occluded = occluded;
                upload.glow_outer = glow_outer;
                upload.glow_inner = glow_inner;
                upload.outline = outline;
                upload.cutout = cutout;
                force = true;
            }
            changed |= force;
            changed |= self.target_uploads[slot].style != mesh.style;
            self.target_uploads[slot].update(&mut self.uploads, mesh, force);
            slot += 1;
        }
        self.target_source = Arc::clone(&scene.avatars);
        changed |= self.target_uploads.len() != slot;
        self.target_uploads.truncate(slot);
        if changed {
            self.avatar_bundle = None;
            self.front_bundle = None;
            self.fill_bundle = None;
        }
    }

    fn upload_target(
        &self,
        device: &wgpu::Device,
        mesh: &SkinnedMesh,
        buffer: &wgpu::Buffer,
        bone_offset: usize,
        uniform_offset: usize,
    ) -> TargetUpload {
        let bone_data = mesh
            .bones
            .iter()
            .copied()
            .map(gpu_matrix)
            .collect::<Vec<_>>();
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact target vertices"),
            contents: bytemuck::cast_slice(mesh.vertices.as_ref()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact target indices"),
            contents: bytemuck::cast_slice(mesh.indices.as_ref()),
            usage: wgpu::BufferUsages::INDEX,
        });
        let silhouette = matches!(
            mesh.style,
            ExactMeshStyle::Silhouette | ExactMeshStyle::Outline
        );
        let layers = [
            target_uniform(
                mesh,
                if silhouette {
                    layer_color(mesh.occluded_color, 0.08)
                } else {
                    mesh.occluded_color
                },
                0.0,
            ),
            target_uniform(
                mesh,
                if silhouette {
                    [5, 11, 14, mesh.occluded_color[3]]
                } else {
                    layer_color(mesh.occluded_color, 0.18)
                },
                if silhouette { 2.6 } else { 7.0 },
            ),
            target_uniform(mesh, layer_color(mesh.occluded_color, 0.34), 4.0),
            target_uniform(mesh, mesh.occluded_color, 1.65),
            target_uniform(mesh, [0; 4], 0.0),
        ];
        let uniform_stride = self.uploads.uniform_stride;
        let mut uniform_data = vec![0; uniform_stride * layers.len()];
        for (slot, value) in layers.iter().enumerate() {
            let offset = slot * uniform_stride;
            uniform_data[offset..offset + size_of::<TargetUniform>()]
                .copy_from_slice(bytemuck::bytes_of(value));
        }
        let [occluded, glow_outer, glow_inner, outline, cutout] = std::array::from_fn(|slot| {
            self.target_bind_group(
                device,
                buffer,
                bone_offset,
                mesh.bones.len(),
                uniform_offset + slot * uniform_stride,
                layers[slot],
            )
        });
        TargetUpload {
            vertices,
            indices,
            bones: buffer.clone(),
            bone_offset,
            bone_data,
            uniform_offset,
            uniform_stride,
            uniform_data,
            occluded,
            glow_outer,
            glow_inner,
            outline,
            cutout,
            index_count: mesh.indices.len() as u32,
            source_vertices: Arc::clone(&mesh.vertices),
            source_indices: Arc::clone(&mesh.indices),
            bone_count: mesh.bones.len(),
            style: mesh.style,
        }
    }

    fn target_bind_group(
        &self,
        device: &wgpu::Device,
        buffer: &wgpu::Buffer,
        bone_offset: usize,
        bone_count: usize,
        offset: usize,
        uniform: TargetUniform,
    ) -> TargetBinding {
        let label = "a7omic exact target layer";
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.pipeline.target_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: offset as u64,
                        size: std::num::NonZeroU64::new(size_of::<TargetUniform>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: bone_offset as u64,
                        size: std::num::NonZeroU64::new((bone_count * size_of::<Mat4>()) as u64),
                    }),
                },
            ],
        });
        TargetBinding {
            bind_group,
            value: uniform,
        }
    }

    pub(super) fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_camera = None;
        self.depth_texture = create_depth_texture(device, width, height);
        self.depth_view = self.depth_texture.create_view(&Default::default());
        self.silhouette_depth = create_depth_texture(device, width, height);
        self.silhouette_view = self.silhouette_depth.create_view(&Default::default());
        self.world_depth_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a7omic silhouette world depth"),
            layout: &self.pipeline.world_depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&self.depth_view),
            }],
        });
        self.fill_bundle = None;
        self.depth_width = width;
        self.depth_height = height;
    }
}

fn depth_signature(mesh: &DepthMesh) -> DepthSignature {
    DepthSignature {
        vertices: Arc::as_ptr(&mesh.vertices) as *const () as usize,
        indices: Arc::as_ptr(&mesh.indices) as *const () as usize,
        vertex_count: mesh.vertices.len(),
        index_count: mesh.indices.len(),
        model: gpu_matrix(mesh.model).map(f32::to_bits),
    }
}

fn upload_depth_batches(device: &wgpu::Device, meshes: &[&DepthMesh]) -> Vec<DepthUpload> {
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

fn upload_depth_batch(
    device: &wgpu::Device,
    vertices: &[crate::shared::shared_math::Vec3],
    indices: &[u32],
) -> DepthUpload {
    DepthUpload {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        }),
        index_count: indices.len() as u32,
        bounds: crate::shared::__view::vertex_bounds(vertices),
    }
}

fn transform_point(
    matrix: Mat4,
    point: crate::shared::shared_math::Vec3,
) -> crate::shared::shared_math::Vec3 {
    crate::shared::shared_math::Vec3 {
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
