use wgpu::util::DeviceExt;

use super::*;

impl ExactRenderer {
    pub(super) fn render_silhouette_fill(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        world_view: &wgpu::TextureView,
        targets: &[TargetUpload],
    ) {

        let width = self.depth_width;
        let height = self.depth_height;
        let texture = self.silhouette_depth.get_or_insert_with(|| create_depth_texture(device, width, height));
        let front_view = texture.create_view(&Default::default());
        let world = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a7omic silhouette world depth"),
            layout: &self.pipeline.world_depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(world_view),
            }],
        });
        {
            // only the nearest character surface may receive occluded fill.
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic silhouette front surface"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &front_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline.silhouette_depth);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in targets {
                pass.set_bind_group(1, &mesh.occluded_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a7omic silhouette wall-clipped fill"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &front_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline.silhouette_fill);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            pass.set_bind_group(2, &world, &[]);
            for mesh in targets.iter().filter(|mesh| mesh.style == ExactMeshStyle::Silhouette) {
                pass.set_bind_group(1, &mesh.occluded_bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

    }

    pub(super) fn upload_depth(
        &self,
        device: &wgpu::Device,
        scene: &ExactScene,
        mesh: &DepthMesh,
    ) -> Option<DepthUpload> {
        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        let camera = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("a7omic exact depth camera"),
            contents: bytemuck::bytes_of(&CameraUniform {
                view_projection: gpu_matrix(scene.view_projection),
                viewport_scale: [0.0; 2],
                padding: [0.0; 2],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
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

    pub(super) fn upload_target(
        &self,
        device: &wgpu::Device,
        scene: &ExactScene,
        mesh: &SkinnedMesh,
        width: u32,
        height: u32,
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
            label: Some("a7omic exact target camera"),
            contents: bytemuck::bytes_of(&CameraUniform {
                view_projection: gpu_matrix(scene.view_projection),
                viewport_scale: [2.0 / width.max(1) as f32, 2.0 / height.max(1) as f32],
                padding: [0.0; 2],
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
            label: Some("a7omic exact target bones"),
            contents: bytemuck::cast_slice(&bone_data),
            usage: wgpu::BufferUsages::STORAGE,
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
        let occluded_bind_group = self.target_bind_group(
            device,
            "a7omic exact occluded target",
            &camera,
            &bones,
            mesh,
            if mesh.style == ExactMeshStyle::Silhouette {
                layer_color(mesh.occluded_color, 0.08)
            } else { mesh.occluded_color },
            0.0,
        );
        let glow_outer_bind_group = self.target_bind_group(
            device,
            "a7omic exact silhouette outer glow",
            &camera,
            &bones,
            mesh,
            if mesh.style == ExactMeshStyle::Silhouette {
                [5, 11, 14, mesh.occluded_color[3]]
            } else { layer_color(mesh.occluded_color, 0.18) },
            if mesh.style == ExactMeshStyle::Silhouette { 2.6 } else { 7.0 },
        );
        let glow_inner_bind_group = self.target_bind_group(
            device,
            "a7omic exact silhouette inner glow",
            &camera,
            &bones,
            mesh,
            layer_color(mesh.occluded_color, 0.34),
            4.0,
        );
        let outline_bind_group = self.target_bind_group(
            device,
            "a7omic exact silhouette outline",
            &camera,
            &bones,
            mesh,
            mesh.occluded_color,
            1.65,
        );
        let cutout_bind_group = self.target_bind_group(
            device,
            "a7omic exact silhouette cutout",
            &camera,
            &bones,
            mesh,
            [0; 4],
            0.0,
        );
        Some(TargetUpload {
            vertices,
            indices,
            occluded_bind_group,
            glow_outer_bind_group,
            glow_inner_bind_group,
            outline_bind_group,
            cutout_bind_group,
            index_count: mesh.indices.len() as u32,
            style: mesh.style,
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
        outline_width: f32,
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
                outline_width,
                padding: [u32::from(mesh.style == ExactMeshStyle::Silhouette), 0],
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

    pub(super) fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_texture = create_depth_texture(device, width, height);
        self.silhouette_depth = None;
        self.depth_width = width;
        self.depth_height = height;
    }
}
