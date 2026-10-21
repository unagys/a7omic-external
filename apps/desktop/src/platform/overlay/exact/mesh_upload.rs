use super::*;

impl ExactRenderer {
    pub(super) fn upload_depth(&self, device: &wgpu::Device, mesh: &DepthMesh) -> Option<DepthUpload> {

        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        let object = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact depth object"),
            contents: bytemuck::bytes_of(&ObjectUniform { model: gpu_matrix(mesh.model) }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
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
                wgpu::BindGroupEntry { binding: 0, resource: self.camera.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: object.as_entire_binding() },
            ],
        });
        Some(DepthUpload {
            source: mesh.clone(),
            vertices,
            indices,
            object,
            bind_group,
            index_count: mesh.indices.len() as u32,
        })

    }

    pub(super) fn upload_target(&self, device: &wgpu::Device, mesh: &SkinnedMesh) -> Option<TargetUpload> {

        valid_mesh(mesh.vertices.len(), mesh.indices.as_ref())?;
        if mesh.bones.is_empty()
            || mesh.bones.len() > max_bones
            || mesh.vertices.iter().any(|vertex| {
                vertex.position.iter().any(|value| !value.is_finite())
                    || vertex.normal.iter().any(|value| !value.is_finite())
                    || vertex.weights.iter().any(|value| !value.is_finite())
                    || vertex.joints.iter().any(|joint| *joint as usize >= mesh.bones.len())
            })
            || mesh.bones.iter().any(|bone| bone.data.iter().any(|value| !value.is_finite()))
        {
            return None;
        }
        let bone_data = mesh.bones.iter().copied().map(gpu_matrix).collect::<Vec<_>>();
        let bones = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fatomic exact target bones"),
            contents: bytemuck::cast_slice(&bone_data),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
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
        let (target, occluded_bind_group) = self.target_bind_group(
            device,
            "fatomic exact occluded target",
            &self.camera,
            &bones,
            mesh,
            mesh.occluded_color,
        );
        Some(TargetUpload {
            source: mesh.clone(),
            vertices,
            indices,
            bones,
            bone_data,
            target,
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
    ) -> (wgpu::Buffer, wgpu::BindGroup) {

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
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.pipeline.target_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: target.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: bones.as_entire_binding() },
            ],
        });
        (target, bind_group)

    }

    pub(super) fn resize_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {

        if self.depth_width == width && self.depth_height == height {
            return;
        }
        self.depth_texture = create_depth_texture(device, width, height);
        self.depth_width = width;
        self.depth_height = height;

    }
}

pub(super) fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {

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
        format: depth_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })

}
