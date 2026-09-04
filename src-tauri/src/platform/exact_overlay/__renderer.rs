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
            pass.set_pipeline(&self.pipeline.silhouette_depth);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in &self.target_uploads {
                pass.set_bind_group(1, &mesh.occluded.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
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
            pass.set_pipeline(&self.pipeline.silhouette_fill);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            pass.set_bind_group(2, &self.world_depth_bind_group, &[]);
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style == ExactMeshStyle::Silhouette)
            {
                pass.set_bind_group(1, &mesh.occluded.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }
    }

    pub(super) fn prepare_depth(&mut self, device: &wgpu::Device, scene: &ExactScene) {
        if Arc::ptr_eq(&self.depth_source, &scene.depth_meshes) {
            return;
        }
        self.depth_uploads = scene
            .depth_meshes
            .iter()
            .filter_map(|mesh| self.upload_depth(device, mesh))
            .collect();
        self.depth_source = Arc::clone(&scene.depth_meshes);
    }

    fn upload_depth(&self, device: &wgpu::Device, mesh: &DepthMesh) -> Option<DepthUpload> {
        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        let object = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth object"),
            contents: bytemuck::bytes_of(&ObjectUniform {
                model: gpu_matrix(mesh.model),
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth vertices"),
            contents: bytemuck::cast_slice(mesh.vertices.as_ref()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth indices"),
            contents: bytemuck::cast_slice(mesh.indices.as_ref()),
            usage: wgpu::BufferUsages::INDEX,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a7omic exact depth bind group"),
            layout: &self.pipeline.depth_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.camera.as_entire_binding(),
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
            _object: object,
            bind_group,
            index_count: mesh.indices.len() as u32,
        })
    }

    pub(super) fn prepare_targets(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &ExactScene,
    ) {
        let mut slot = 0;
        for mesh in scene.avatars.iter().filter(|mesh| valid_target(mesh)) {
            if self
                .target_uploads
                .get(slot)
                .is_none_or(|upload| !upload.matches(mesh))
            {
                if let Some(found) = self
                    .target_uploads
                    .iter()
                    .enumerate()
                    .skip(slot + 1)
                    .find_map(|(index, upload)| upload.matches(mesh).then_some(index))
                {
                    self.target_uploads.swap(slot, found);
                }
            }
            if self
                .target_uploads
                .get(slot)
                .is_none_or(|upload| !upload.matches(mesh))
            {
                let upload = self.upload_target(device, mesh);
                if slot < self.target_uploads.len() {
                    self.target_uploads[slot] = upload;
                } else {
                    self.target_uploads.push(upload);
                }
            }
            self.target_uploads[slot].update(queue, mesh);
            slot += 1;
        }
        self.target_uploads.truncate(slot);
    }

    fn upload_target(&self, device: &wgpu::Device, mesh: &SkinnedMesh) -> TargetUpload {
        let bone_data = mesh
            .bones
            .iter()
            .copied()
            .map(gpu_matrix)
            .collect::<Vec<_>>();
        let bones = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact target bones"),
            contents: bytemuck::cast_slice(&bone_data),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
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
        let occluded = self.target_bind_group(
            device,
            "a7omic exact occluded target",
            &bones,
            mesh,
            if mesh.style == ExactMeshStyle::Silhouette {
                layer_color(mesh.occluded_color, 0.08)
            } else {
                mesh.occluded_color
            },
            0.0,
        );
        let glow_outer = self.target_bind_group(
            device,
            "a7omic exact silhouette outer glow",
            &bones,
            mesh,
            if mesh.style == ExactMeshStyle::Silhouette {
                [5, 11, 14, mesh.occluded_color[3]]
            } else {
                layer_color(mesh.occluded_color, 0.18)
            },
            if mesh.style == ExactMeshStyle::Silhouette {
                2.6
            } else {
                7.0
            },
        );
        let glow_inner = self.target_bind_group(
            device,
            "a7omic exact silhouette inner glow",
            &bones,
            mesh,
            layer_color(mesh.occluded_color, 0.34),
            4.0,
        );
        let outline = self.target_bind_group(
            device,
            "a7omic exact silhouette outline",
            &bones,
            mesh,
            mesh.occluded_color,
            1.65,
        );
        let cutout = self.target_bind_group(
            device,
            "a7omic exact silhouette cutout",
            &bones,
            mesh,
            [0; 4],
            0.0,
        );
        TargetUpload {
            vertices,
            indices,
            bones,
            bone_data,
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
        label: &str,
        bones: &wgpu::Buffer,
        mesh: &SkinnedMesh,
        color: [u8; 4],
        outline_width: f32,
    ) -> TargetBinding {
        let uniform = target_uniform(mesh, color, outline_width);
        let target = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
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
                    resource: target.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: bones.as_entire_binding(),
                },
            ],
        });
        TargetBinding {
            uniform: target,
            bind_group,
        }
    }

    pub(super) fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.depth_width == width && self.depth_height == height {
            return;
        }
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
        self.depth_width = width;
        self.depth_height = height;
    }
}
