use super::*;

impl WorldRenderer {
    pub(super) fn prepare_bundles(&mut self, device: &wgpu::Device) {

        let formats = [Some(self.color_format)];
        let descriptor = wgpu::RenderBundleEncoderDescriptor {
            label: Some("a7omic world commands"),
            color_formats: &formats,
            depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                format: __depth_format,
                depth_read_only: false,
                stencil_read_only: false,
            }),
            sample_count: 1,
            multiview: None,
        };
        if self.depth_bundle.is_none() {
            let mut pass = device.create_render_bundle_encoder(&descriptor);
            pass.set_pipeline(&self.depth_pipeline);
            pass.set_bind_group(0, &self.depth_bind_group, &[]);
            for (index, upload) in self.depth_uploads.iter().enumerate() {
                if !self.depth_visibility.visible(index) {
                    continue;
                }
                pass.set_vertex_buffer(0, upload.vertices.slice(..));
                pass.set_index_buffer(upload.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..upload.index_count, 0, 0..1);
            }
            self.depth_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic world depth commands"),
            }));
        }
        if self.object_bundle.is_none() {
            let mut pass = device.create_render_bundle_encoder(&descriptor);
            // visible fronts must mask hidden backs before any fill is blended.
            for (pipeline, bind) in [
                (&self.visible_pipeline, &self.fill_bind_group),
                (&self.fill_pipeline, &self.fill_bind_group),
                (&self.outline_pipeline, &self.outline_bind_group),
            ] {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind, &[]);
                for (key, count) in &self.draws {
                    let Some(upload) = self.geometry.get(key) else {
                        continue;
                    };
                    pass.set_vertex_buffer(0, upload.vertices.slice(..));
                    pass.set_vertex_buffer(1, upload.instances.slice(..));
                    pass.set_index_buffer(upload.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..upload.index_count, 0, 0..*count);
                }
            }
            self.object_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic world object commands"),
            }));
        }

    }
}
