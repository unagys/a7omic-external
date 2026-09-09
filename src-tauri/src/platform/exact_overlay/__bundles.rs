use super::*;

impl ExactRenderer {
    pub(super) fn prepare_bundles(&mut self, device: &wgpu::Device) {
        // draw lists persist while pose and camera buffers receive current data.
        if self.depth_bundle.is_none() {
            let mut pass =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("a7omic exact depth commands"),
                    color_formats: &[],
                    depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                        format: __depth_format,
                        depth_read_only: false,
                        stencil_read_only: true,
                    }),
                    sample_count: 1,
                    multiview: None,
                });
            pass.set_pipeline(&self.pipeline.depth);
            pass.set_bind_group(0, &self.depth_bind_group, &[]);
            for (index, mesh) in self.depth_uploads.iter().enumerate() {
                if !self.depth_visibility.visible(index) {
                    continue;
                }
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            self.depth_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic exact depth commands"),
            }));
        }
        if self.avatar_bundle.is_none() {
            let mut pass =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("a7omic exact avatar commands"),
                    color_formats: &[Some(self.color_format)],
                    depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                        format: __depth_format,
                        depth_read_only: false,
                        stencil_read_only: true,
                    }),
                    sample_count: 1,
                    multiview: None,
                });
            pass.set_pipeline(&self.pipeline.target_occluded);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style == ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.occluded.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }

            pass.set_pipeline(&self.pipeline.target_outline);
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.glow_outer.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            pass.set_pipeline(&self.pipeline.target_outline);
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style == ExactMeshStyle::SilhouetteGlow)
            {
                pass.set_bind_group(1, &mesh.glow_inner.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.outline.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            pass.set_pipeline(&self.pipeline.target_cutout);
            for mesh in self
                .target_uploads
                .iter()
                .filter(|mesh| mesh.style != ExactMeshStyle::OccludedFill)
            {
                pass.set_bind_group(1, &mesh.cutout.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            self.avatar_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic exact avatar commands"),
            }));
        }
        if self.front_bundle.is_none() {
            let mut pass =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("a7omic exact front commands"),
                    color_formats: &[],
                    depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                        format: __depth_format,
                        depth_read_only: false,
                        stencil_read_only: true,
                    }),
                    sample_count: 1,
                    multiview: None,
                });
            pass.set_pipeline(&self.pipeline.silhouette_depth);
            pass.set_bind_group(0, &self.pipeline.empty_bind_group, &[]);
            for mesh in &self.target_uploads {
                pass.set_bind_group(1, &mesh.occluded.bind_group, &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
            self.front_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic exact front commands"),
            }));
        }
        if self.fill_bundle.is_none() {
            let mut pass =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("a7omic exact fill commands"),
                    color_formats: &[Some(self.color_format)],
                    depth_stencil: Some(wgpu::RenderBundleDepthStencil {
                        format: __depth_format,
                        depth_read_only: false,
                        stencil_read_only: true,
                    }),
                    sample_count: 1,
                    multiview: None,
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
            self.fill_bundle = Some(pass.finish(&wgpu::RenderBundleDescriptor {
                label: Some("a7omic exact fill commands"),
            }));
        }
    }
}
