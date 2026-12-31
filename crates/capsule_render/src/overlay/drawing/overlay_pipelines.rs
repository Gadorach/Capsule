use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BlendState, BufferAddress, BufferBindingType,
    ColorTargetState, ColorWrites, CompareFunction, DepthBiasState, DepthStencilState, Device, FragmentState,
    MultisampleState, PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, PrimitiveState,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, ShaderStages, StencilState, VertexAttribute,
    VertexBufferLayout, VertexState, VertexStepMode, include_wgsl, vertex_attr_array,
};

use crate::overlay::{OverlayCorner, OverlayDepth, OverlayLine, OverlayPoint};
use crate::pipeline::{DEPTH_FORMAT, PixelFormat};

const UNIFORM_BINDING: u32 = 0;

const SHEET_ATTRIBUTES: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
const LINE_ATTRIBUTES: [VertexAttribute; 5] =
    vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Float32];
const POINT_ATTRIBUTES: [VertexAttribute; 3] =
    vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Unorm8x4];

/// A shape an overlay can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShapeKind {
    /// Triangles.
    Sheet,
    /// Lines.
    Line,
    /// Points.
    Point,
}

impl ShapeKind {
    const fn entry_point(self) -> &'static str {
        match self {
            Self::Sheet => "sheet",
            Self::Line => "line",
            Self::Point => "point",
        }
    }

    /// How the shape is stored.
    const fn layout(self) -> VertexBufferLayout<'static> {
        let (size, step_mode, attributes): (_, _, &[VertexAttribute]) = match self {
            Self::Sheet => (
                size_of::<OverlayCorner>(),
                VertexStepMode::Vertex,
                &SHEET_ATTRIBUTES,
            ),
            Self::Line => (
                size_of::<OverlayLine>(),
                VertexStepMode::Instance,
                &LINE_ATTRIBUTES,
            ),
            Self::Point => (
                size_of::<OverlayPoint>(),
                VertexStepMode::Instance,
                &POINT_ATTRIBUTES,
            ),
        };
        VertexBufferLayout {
            array_stride: size as BufferAddress,
            step_mode,
            attributes,
        }
    }
}

/// Ways to draw each shape behind the surfaces, or through them.
#[derive(Debug)]
struct ShapePipelines {
    hidden: RenderPipeline,
    seen: RenderPipeline,
}

/// Every way to draw an overlay on pixels of a format.
#[derive(Debug)]
pub(crate) struct OverlayPipelines {
    format: PixelFormat,
    bindings: BindGroupLayout,
    sheets: ShapePipelines,
    lines: ShapePipelines,
    points: ShapePipelines,
}

impl OverlayPipelines {
    /// Prepares every way.
    pub(crate) fn new(device: &Device, format: PixelFormat) -> Self {
        let shader = device.create_shader_module(include_wgsl!("overlay.wgsl"));
        let bindings = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[BindGroupLayoutEntry {
                binding: UNIFORM_BINDING,
                visibility: ShaderStages::VERTEX,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let builder = OverlayBuilder {
            device,
            shader: &shader,
            layout: &layout,
            format,
        };
        Self {
            sheets: builder.both(ShapeKind::Sheet),
            lines: builder.both(ShapeKind::Line),
            points: builder.both(ShapeKind::Point),
            bindings,
            format,
        }
    }

    /// The pixels it draws on.
    pub(crate) const fn format(&self) -> PixelFormat {
        self.format
    }

    /// Binds what every shape reads.
    pub(super) fn bind(&self, device: &Device, uniform: BindingResource<'_>) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("overlay"),
            layout: &self.bindings,
            entries: &[BindGroupEntry {
                binding: UNIFORM_BINDING,
                resource: uniform,
            }],
        })
    }

    /// The way to draw a shape.
    pub(super) const fn get(&self, kind: ShapeKind, depth: OverlayDepth) -> &RenderPipeline {
        let pipelines = match kind {
            ShapeKind::Sheet => &self.sheets,
            ShapeKind::Line => &self.lines,
            ShapeKind::Point => &self.points,
        };
        match depth {
            OverlayDepth::Hidden => &pipelines.hidden,
            OverlayDepth::Seen => &pipelines.seen,
        }
    }
}

/// What every pipeline shares.
struct OverlayBuilder<'a> {
    device: &'a Device,
    shader: &'a ShaderModule,
    layout: &'a PipelineLayout,
    format: PixelFormat,
}

impl OverlayBuilder<'_> {
    fn both(&self, kind: ShapeKind) -> ShapePipelines {
        ShapePipelines {
            hidden: self.build(kind, CompareFunction::GreaterEqual),
            seen: self.build(kind, CompareFunction::Always),
        }
    }

    fn build(&self, kind: ShapeKind, compare: CompareFunction) -> RenderPipeline {
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(self.layout),
            vertex: VertexState {
                module: self.shader,
                entry_point: Some(kind.entry_point()),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[Some(kind.layout())],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(compare),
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
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
