use std::mem::size_of;

use crate::shared::frame::MeshVertex;

use super::__DEPTH_FORMAT;

const __SHADER: &str = include_str!("exact_overlay.wgsl");

pub(super) struct PipelineState {
    pub(super) depth_layout: wgpu::BindGroupLayout,
    pub(super) target_layout: wgpu::BindGroupLayout,
    pub(super) empty_bind_group: wgpu::BindGroup,
    pub(super) depth: wgpu::RenderPipeline,
    pub(super) target_occluded: wgpu::RenderPipeline,
    pub(super) target_outline: wgpu::RenderPipeline,
    pub(super) target_cutout: wgpu::RenderPipeline,
    pub(super) silhouette_depth: wgpu::RenderPipeline,
    pub(super) silhouette_fill: wgpu::RenderPipeline,
    pub(super) world_depth_layout: wgpu::BindGroupLayout,
}

pub(super) fn create(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> PipelineState {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("a7omic exact avatar shader"),
        source: wgpu::ShaderSource::Wgsl(__SHADER.into()),
    });
    let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("a7omic exact depth layout"),
        entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
    });
    let target_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("a7omic exact target layout"),
        entries: &[
            uniform_entry(0, wgpu::ShaderStages::VERTEX),
            uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("a7omic exact empty layout"),
        entries: &[],
    });
    let empty_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("a7omic exact empty bind group"),
        layout: &empty_layout,
        entries: &[],
    });
    let depth_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("a7omic exact depth pipeline layout"),
        bind_group_layouts: &[&depth_layout],
        push_constant_ranges: &[],
    });
    let target_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("a7omic exact target pipeline layout"),
        bind_group_layouts: &[&empty_layout, &target_layout],
        push_constant_ranges: &[],
    });
    let depth = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("a7omic exact depth pipeline"),
        layout: Some(&depth_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_depth"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: size_of::<crate::shared::shared_math::Vec3>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
            }],
        },
        fragment: None,
        primitive: primitive_state(None),
        depth_stencil: Some(depth_state(wgpu::CompareFunction::GreaterEqual, true)),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let target_occluded = target_pipeline(
        device,
        color_format,
        &shader,
        &target_pipeline_layout,
        wgpu::CompareFunction::Less,
        wgpu::Face::Back,
        wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        false,
        Some("fs_skin"),
        "a7omic exact occluded target pipeline",
    );
    let target_outline = target_pipeline(
        device,
        color_format,
        &shader,
        &target_pipeline_layout,
        wgpu::CompareFunction::Always,
        wgpu::Face::Back,
        wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        false,
        Some("fs_skin"),
        "a7omic exact silhouette outline pipeline",
    );
    let target_cutout = target_pipeline(
        device,
        color_format,
        &shader,
        &target_pipeline_layout,
        wgpu::CompareFunction::Always,
        wgpu::Face::Back,
        wgpu::BlendState::REPLACE,
        false,
        Some("fs_skin"),
        "a7omic exact silhouette cutout pipeline",
    );
    let world_depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("a7omic silhouette world depth layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let silhouette_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("a7omic silhouette fill layout"),
        bind_group_layouts: &[&empty_layout, &target_layout, &world_depth_layout],
        push_constant_ranges: &[],
    });
    let silhouette_depth = target_pipeline(
        device,
        color_format,
        &shader,
        &target_pipeline_layout,
        wgpu::CompareFunction::GreaterEqual,
        wgpu::Face::Back,
        wgpu::BlendState::REPLACE,
        true,
        None,
        "a7omic silhouette front depth",
    );
    let silhouette_fill = target_pipeline(
        device,
        color_format,
        &shader,
        &silhouette_layout,
        wgpu::CompareFunction::GreaterEqual,
        wgpu::Face::Back,
        wgpu::BlendState::REPLACE,
        false,
        Some("fs_silhouette"),
        "a7omic silhouette occluded fill",
    );

    PipelineState {
        depth_layout,
        target_layout,
        empty_bind_group,
        depth,
        target_occluded,
        target_outline,
        target_cutout,
        silhouette_depth,
        silhouette_fill,
        world_depth_layout,
    }
}

#[allow(clippy::too_many_arguments)]
fn target_pipeline(
    device: &wgpu::Device,
    color_format: wgpu::TextureFormat,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    compare: wgpu::CompareFunction,
    cull_mode: wgpu::Face,
    blend: wgpu::BlendState,
    write_depth: bool,
    fragment: Option<&str>,
    label: &str,
) -> wgpu::RenderPipeline {
    let color_targets = [Some(wgpu::ColorTargetState {
        format: color_format,
        blend: Some(blend),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_skin"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: size_of::<MeshVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 12,
                        shader_location: 1,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32x4,
                        offset: 24,
                        shader_location: 2,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 40,
                        shader_location: 3,
                    },
                ],
            }],
        },
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &color_targets,
        }),
        primitive: primitive_state(Some(cull_mode)),
        depth_stencil: Some(depth_state(compare, write_depth)),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn primitive_state(cull_mode: Option<wgpu::Face>) -> wgpu::PrimitiveState {
    wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        strip_index_format: None,
        front_face: wgpu::FrontFace::Ccw,
        cull_mode,
        unclipped_depth: false,
        polygon_mode: wgpu::PolygonMode::Fill,
        conservative: false,
    }
}

fn depth_state(compare: wgpu::CompareFunction, write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: __DEPTH_FORMAT,
        depth_write_enabled: write,
        depth_compare: compare,
        stencil: Default::default(),
        bias: Default::default(),
    }
}
