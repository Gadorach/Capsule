use glam::Vec4;
use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, BufferAddress, ColorTargetState, ColorWrites,
    CompareFunction, DepthBiasState, DepthStencilState, Device, FragmentState, MultisampleState,
    PipelineCompilationOptions, PipelineLayoutDescriptor, PrimitiveState, RenderPipeline,
    RenderPipelineDescriptor, StencilState, VertexAttribute, VertexBufferLayout, VertexState, VertexStepMode,
    include_wgsl, vertex_attr_array,
};

use super::{DEPTH_FORMAT, PixelFormat};

/// Corners of the triangle that covers a picture.
pub(crate) const SHADE_CORNERS: u32 = 3;

const ATTRIBUTES: [VertexAttribute; 1] = vertex_attr_array![0 => Float32x4];
/// How the colour is stored.
const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: size_of::<Vec4>() as BufferAddress,
    step_mode: VertexStepMode::Instance,
    attributes: &ATTRIBUTES,
};

/// What a colour that covers a picture makes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cover {
    /// Its opacity mixes it with the picture.
    Mixed,
    /// White turns each colour of the picture into its opposite.
    Negative,
}

impl Cover {
    const fn blend(self) -> BlendState {
        match self {
            Self::Mixed => BlendState::ALPHA_BLENDING,
            Self::Negative => BlendState {
                color: BlendComponent {
                    src_factor: BlendFactor::OneMinusDst,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                },
                alpha: BlendComponent::REPLACE,
            },
        }
    }
}

/// Prepares the way to cover a picture with a colour, whatever its depths are.
pub(crate) fn shade_pipeline(device: &Device, format: PixelFormat, cover: Cover) -> RenderPipeline {
    let shader = device.create_shader_module(include_wgsl!("shade.wgsl"));
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("shade"),
        ..PipelineLayoutDescriptor::default()
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("shade"),
        layout: Some(&layout),
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[Some(LAYOUT)],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::Always),
            stencil: StencilState::default(),
            bias: DepthBiasState::default(),
        }),
        multisample: MultisampleState {
            count: format.samples,
            ..MultisampleState::default()
        },
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: format.colour,
                blend: Some(cover.blend()),
                write_mask: ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
