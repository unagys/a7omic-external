#![allow(non_upper_case_globals)]

use std::mem::size_of;

use crate::shared::frame::MeshVertex;

use super::depth_format;

const shader_source: &str = include_str!("shader.wgsl");

pub(super) struct PipelineState {
    pub(super) depth_layout: wgpu::BindGroupLayout,
    pub(super) target_layout: wgpu::BindGroupLayout,
    pub(super) empty_bind_group: wgpu::BindGroup,
    pub(super) depth: wgpu::RenderPipeline,
    pub(super) target_occluded: wgpu::RenderPipeline,
}

pub(super) fn create(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> PipelineState {

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fatomic exact avatar shader"),
        source: wgpu::ShaderSource::Wgsl(shader_source.into()),
    });
    let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fatomic exact depth layout"),
        entries: &[
            uniform_entry(0, wgpu::ShaderStages::VERTEX),
            uniform_entry(1, wgpu::ShaderStages::VERTEX),
        ],
    });
    let target_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fatomic exact target layout"),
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
        label: Some("fatomic exact empty layout"),
        entries: &[],
    });
    let empty_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fatomic exact empty bind group"),
        layout: &empty_layout,
        entries: &[],
    });
    let depth_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fatomic exact depth pipeline layout"),
        bind_group_layouts: &[&depth_layout],
        push_constant_ranges: &[],
    });
    let target_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fatomic exact target pipeline layout"),
        bind_group_layouts: &[&empty_layout, &target_layout],
        push_constant_ranges: &[],
    });
    let depth = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fatomic exact depth pipeline"),
        layout: Some(&depth_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_depth"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: size_of::<crate::shared::math::Vec3>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
            }],
        },
        fragment: None,
        primitive: primitive_state(),
        depth_stencil: Some(depth_state(wgpu::CompareFunction::LessEqual, true)),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let target_occluded = target_pipeline(
        device,
        color_format,
        &shader,
        &target_pipeline_layout,
        wgpu::CompareFunction::Greater,
        "fatomic exact occluded target pipeline",
    );

    PipelineState {
        depth_layout,
        target_layout,
        empty_bind_group,
        depth,
        target_occluded,
    }

}

fn target_pipeline(
    device: &wgpu::Device,
    color_format: wgpu::TextureFormat,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    compare: wgpu::CompareFunction,
    label: &str,
) -> wgpu::RenderPipeline {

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
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_skin"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: primitive_state(),
        depth_stencil: Some(depth_state(compare, false)),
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

fn primitive_state() -> wgpu::PrimitiveState {

    wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        strip_index_format: None,
        front_face: wgpu::FrontFace::Ccw,
        cull_mode: Some(wgpu::Face::Back),
        unclipped_depth: false,
        polygon_mode: wgpu::PolygonMode::Fill,
        conservative: false,
    }

}

fn depth_state(compare: wgpu::CompareFunction, write: bool) -> wgpu::DepthStencilState {

    wgpu::DepthStencilState {
        format: depth_format,
        depth_write_enabled: write,
        depth_compare: compare,
        stencil: Default::default(),
        bias: Default::default(),
    }

}
