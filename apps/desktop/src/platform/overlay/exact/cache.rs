use super::*;
use std::collections::{HashMap, VecDeque};

impl ExactRenderer {
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &ExactScene) -> bool {

        if scene.avatars.is_empty() {

            self.deactivate();
            return false;

        }
        if self.view_projection != Some(scene.view_projection.data) {

            queue.write_buffer(
                &self.camera,
                0,
                bytemuck::bytes_of(&CameraUniform { view_projection: gpu_matrix(scene.view_projection) }),
            );
            self.view_projection = Some(scene.view_projection.data);

        }
        if !self.target_source.as_ref().is_some_and(|source| Arc::ptr_eq(source, &scene.avatars)) {

            self.prepare_targets(device, queue, &scene.avatars);
            self.target_source = Some(scene.avatars.clone());

        }
        if self.targets.iter().all(Option::is_none) {

            self.deactivate();
            return false;

        }

        if !self.depth_source.as_ref().is_some_and(|source| Arc::ptr_eq(source, &scene.depth_meshes)) {

            self.depth.resize_with(scene.depth_meshes.len(), || None);
            for (index, mesh) in scene.depth_meshes.iter().enumerate() {

                let reusable = self.depth[index].as_ref().is_some_and(|upload| {
                    Arc::ptr_eq(&upload.source.vertices, &mesh.vertices)
                        && Arc::ptr_eq(&upload.source.indices, &mesh.indices)
                });
                if reusable {

                    let upload = self.depth[index].as_mut().unwrap();
                    if upload.source.model.data != mesh.model.data {
                        queue.write_buffer(
                            &upload.object,
                            0,
                            bytemuck::bytes_of(&ObjectUniform { model: gpu_matrix(mesh.model) }),
                        );
                    }
                    upload.source = mesh.clone();

                } else {
                    self.depth[index] = self.upload_depth(device, mesh);
                }

            }
            self.depth_source = Some(scene.depth_meshes.clone());

        }
        true

    }

    fn prepare_targets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, meshes: &[SkinnedMesh]) {

        let mut prefix = 0;
        for (target, mesh) in self.targets.iter_mut().zip(meshes) {

            let reusable = target.as_ref().is_some_and(|upload| {
                Arc::ptr_eq(&upload.source.vertices, &mesh.vertices)
                    && Arc::ptr_eq(&upload.source.indices, &mesh.indices)
                    && upload.source.bones.len() == mesh.bones.len()
            });
            if !reusable {
                break;
            }
            if !update_target(target.as_mut().unwrap(), queue, mesh) {
                *target = None;
            }
            prefix += 1;

        }
        if prefix == meshes.len() {

            self.targets.truncate(prefix);
            return;

        }

        let mut available = HashMap::new();
        for upload in self.targets.drain(prefix..).flatten() {
            available.entry(mesh_key(&upload.source)).or_insert_with(VecDeque::new).push_back(upload);
        }
        for mesh in &meshes[prefix..] {

            let target = match available.get_mut(&mesh_key(mesh)).and_then(VecDeque::pop_front) {

                Some(mut upload) => update_target(&mut upload, queue, mesh).then_some(upload),
                None => self.upload_target(device, mesh),

            };
            self.targets.push(target);

        }

    }

    pub(in crate::platform) fn deactivate(&mut self) {

        self.depth = Vec::new();
        self.targets = Vec::new();
        self.depth_source = None;
        self.target_source = None;
        self.view_projection = None;

    }
}

fn mesh_key(mesh: &SkinnedMesh) -> (usize, usize, usize, usize, usize) {

    (
        Arc::as_ptr(&mesh.vertices) as *const () as usize,
        mesh.vertices.len(),
        Arc::as_ptr(&mesh.indices) as *const () as usize,
        mesh.indices.len(),
        mesh.bones.len(),
    )

}

fn update_target(upload: &mut TargetUpload, queue: &wgpu::Queue, mesh: &SkinnedMesh) -> bool {

    if !Arc::ptr_eq(&upload.source.bones, &mesh.bones) {

        if mesh.bones.iter().any(|bone| bone.data.iter().any(|value| !value.is_finite())) {
            return false;
        }
        let changed =
            upload.source.bones.iter().zip(mesh.bones.iter()).any(|(previous, next)| previous.data != next.data);
        if changed {

            for (data, bone) in upload.bone_data.iter_mut().zip(mesh.bones.iter()) {
                *data = gpu_matrix(*bone);
            }
            queue.write_buffer(&upload.bones, 0, bytemuck::cast_slice(&upload.bone_data));

        }

    }
    if upload.source.model.data != mesh.model.data || upload.source.occluded_color != mesh.occluded_color {

        let color = mesh.occluded_color;
        let alpha = color[3] as f32 / 255.0;
        queue.write_buffer(
            &upload.target,
            0,
            bytemuck::bytes_of(&TargetUniform {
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
        );

    }
    upload.source = mesh.clone();
    true

}
