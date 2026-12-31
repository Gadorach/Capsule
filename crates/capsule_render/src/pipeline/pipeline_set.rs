use std::collections::HashMap;

use capsule_model::material::{BlendMode, DepthTest};
use capsule_model::mesh::FaceCulling;
use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Face, FragmentState, FrontFace, MultisampleState,
    PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, PrimitiveState, RenderPipeline,
    RenderPipelineDescriptor, ShaderModule, StencilState, TextureFormat, VertexState, include_wgsl,
};

use super::{BindingLayouts, PipelineKey, PixelFormat};
use crate::model::GpuVertex;

/// Format of the depths.
pub(crate) const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Every way to draw a surface.
#[derive(Debug)]
pub(crate) struct PipelineSet {
    pipelines: HashMap<PipelineKey, RenderPipeline>,
}

impl PipelineSet {
    /// Prepares every way, for pixels of a format.
    pub(crate) fn new(device: &Device, layouts: &BindingLayouts, format: PixelFormat) -> Self {
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&layouts.frame), Some(&layouts.material)],
            immediate_size: 0,
        });
        let builder = PipelineBuilder {
            device,
            shader: &shader,
            layout: &layout,
            format,
        };
        Self {
            pipelines: PipelineKey::all().map(|key| (key, builder.build(key))).collect(),
        }
    }

    /// The way to draw a surface.
    pub(crate) fn get(&self, key: PipelineKey) -> Option<&RenderPipeline> {
        self.pipelines.get(&key)
    }
}

/// What every pipeline shares.
struct PipelineBuilder<'a> {
    device: &'a Device,
    shader: &'a ShaderModule,
    layout: &'a PipelineLayout,
    format: PixelFormat,
}

impl PipelineBuilder<'_> {
    fn build(&self, key: PipelineKey) -> RenderPipeline {
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("scene"),
            layout: Some(self.layout),
            vertex: VertexState {
                module: self.shader,
                entry_point: Some("vertex"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[Some(GpuVertex::LAYOUT)],
            },
            primitive: PrimitiveState {
                front_face: FrontFace::Cw,
                cull_mode: match key.culling {
                    FaceCulling::None => None,
                    FaceCulling::Front => Some(Face::Front),
                    FaceCulling::Back => Some(Face::Back),
                },
                ..PrimitiveState::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(key.writes_depth),
                // The nearest depth is the greatest one.
                depth_compare: Some(match key.depth_test {
                    DepthTest::InFront => CompareFunction::GreaterEqual,
                    DepthTest::Behind => CompareFunction::LessEqual,
                    DepthTest::Anywhere => CompareFunction::Always,
                }),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: self.format.samples,
                ..MultisampleState::default()
            },
            fragment: Some(FragmentState {
                module: self.shader,
                entry_point: Some("fragment"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(ColorTargetState {
                    format: self.format.colour,
                    blend: blend_state(key.blend),
                    write_mask: ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn blend_state(mode: BlendMode) -> Option<BlendState> {
    let (source, destination) = match mode {
        BlendMode::Opaque => return None,
        BlendMode::Alpha => (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
        BlendMode::Additive => (BlendFactor::SrcAlpha, BlendFactor::One),
        BlendMode::Sum | BlendMode::Subtract => (BlendFactor::One, BlendFactor::One),
        BlendMode::Multiply => (BlendFactor::Dst, BlendFactor::Zero),
        BlendMode::MultiplyAlpha => (BlendFactor::Dst, BlendFactor::OneMinusSrcAlpha),
        BlendMode::Shade => (BlendFactor::Zero, BlendFactor::OneMinusSrcAlpha),
        BlendMode::Darken => (BlendFactor::Zero, BlendFactor::OneMinusSrc),
        BlendMode::Exclusion => (BlendFactor::OneMinusDst, BlendFactor::OneMinusSrc),
        BlendMode::Unseen => (BlendFactor::Zero, BlendFactor::One),
    };
    let component = BlendComponent {
        src_factor: source,
        dst_factor: destination,
        operation: if mode == BlendMode::Subtract {
            BlendOperation::ReverseSubtract
        } else {
            BlendOperation::Add
        },
    };
    Some(BlendState {
        color: component,
        alpha: component,
    })
}
