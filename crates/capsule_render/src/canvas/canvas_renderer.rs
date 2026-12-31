use bytemuck::{Pod, Zeroable};
use capsule_model::texture::TextureImage;
use glam::Vec2;
use wgpu::{
    BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, BlendState, BufferAddress,
    ColorTargetState, ColorWrites, CommandEncoder, Device, FilterMode, FragmentState, LoadOp,
    MultisampleState, Operations, PipelineCompilationOptions, PipelineLayoutDescriptor, PrimitiveState,
    PrimitiveTopology, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, StoreOp,
    TextureFormat, TextureSampleType, TextureViewDimension, VertexAttribute, VertexBufferLayout, VertexState,
    VertexStepMode, include_wgsl, vertex_attr_array,
};

use super::{Canvas, ImageResource};
use crate::device::GraphicsDevice;
use crate::memory::{DrawingData, DrawingMemory};
use crate::renderer::DrawTarget;

pub(super) const TEXTURE_BINDING: u32 = 0;
pub(super) const SAMPLER_BINDING: u32 = 1;
const IMAGE_GROUP: u32 = 0;
const PICTURE_CORNERS: u32 = 4;
const WHITE_PIXEL: [u8; 4] = [255; 4];

/// A flat picture as the graphics card reads it.
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct GpuPicture {
    corners: [f32; 4],
    part: [f32; 4],
    colour: [f32; 4],
}

impl GpuPicture {
    const ATTRIBUTES: [VertexAttribute; 3] =
        vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

    const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
        array_stride: size_of::<Self>() as BufferAddress,
        step_mode: VertexStepMode::Instance,
        attributes: &Self::ATTRIBUTES,
    };
}

/// Draws flat pictures.
#[derive(Debug)]
pub struct CanvasRenderer {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
    /// Image of the flat colours, missing only while the renderer is being made.
    white: Option<ImageResource>,
    memory: DrawingMemory,
}

impl CanvasRenderer {
    /// Prepares the graphics card to draw on pixels of a format.
    #[must_use]
    pub fn new(graphics: &GraphicsDevice, format: TextureFormat) -> Self {
        let device = &graphics.device;
        let layout = image_layout(device);
        let mut renderer = Self {
            pipeline: pipeline(device, &layout, format),
            layout,
            sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("canvas image"),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..SamplerDescriptor::default()
            }),
            white: None,
            memory: DrawingMemory::new(graphics),
        };
        let white = TextureImage::new(1, 1, WHITE_PIXEL.to_vec());
        renderer.white = Some(ImageResource::new(graphics, &renderer, &white));
        renderer
    }

    pub(super) const fn image_layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    pub(super) const fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// Draws pictures over what is already on the target.
    pub fn draw(
        &mut self,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        canvas: &Canvas,
    ) {
        if canvas.pictures.is_empty() {
            return;
        }
        let screen = Vec2::from(target.part_size());
        let pictures: Vec<GpuPicture> = canvas
            .pictures
            .iter()
            .map(|picture| GpuPicture {
                corners: bytemuck::cast(canvas.corners(picture.area, screen)),
                part: bytemuck::cast(picture.part),
                colour: picture.colour.into(),
            })
            .collect();
        let mut data = DrawingData::default();
        let pictures = data.add(&pictures);
        let sent = self.memory.send(graphics, encoder, &data);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("canvas"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target.view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..RenderPassDescriptor::default()
        });
        if !target.confine(&mut pass) {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, sent.slice(pictures));
        for (index, picture) in (0..).zip(&canvas.pictures) {
            if let Some(image) = picture.image.or(self.white.as_ref()) {
                pass.set_bind_group(IMAGE_GROUP, &image.binding, &[]);
                pass.draw(0..PICTURE_CORNERS, index..index + 1);
            }
        }
    }
}

fn image_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("canvas image"),
        entries: &[
            BindGroupLayoutEntry {
                binding: TEXTURE_BINDING,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: true },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: SAMPLER_BINDING,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn pipeline(device: &Device, layout: &BindGroupLayout, format: TextureFormat) -> RenderPipeline {
    let shader = device.create_shader_module(include_wgsl!("canvas.wgsl"));
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("canvas"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("canvas"),
        layout: Some(&layout),
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[Some(GpuPicture::LAYOUT)],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
