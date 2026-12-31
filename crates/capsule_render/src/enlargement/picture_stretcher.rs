use wgpu::{
    BindGroupDescriptor, BindGroupEntry, BindingResource, Color, CommandEncoderDescriptor, FilterMode,
    FragmentState, LoadOp, MultisampleState, Operations, PipelineCompilationOptions, PrimitiveState,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler,
    SamplerDescriptor, StoreOp, Texture, TextureFormat, TextureView, TextureViewDescriptor, VertexState,
    include_wgsl,
};

use crate::device::GraphicsDevice;

/// Corners of the triangle that covers a picture.
const CORNERS: u32 = 3;

/// Shows the pictures on their larger versions until those are made.
#[derive(Debug)]
pub(super) struct PictureStretcher {
    graphics: GraphicsDevice,
    pipeline: RenderPipeline,
    sampler: Sampler,
}

impl PictureStretcher {
    /// Prepares the graphics card.
    pub(super) fn new(graphics: &GraphicsDevice) -> Self {
        let device = &graphics.device;
        let module = device.create_shader_module(include_wgsl!("stretch.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("stretched picture"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("cover"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("stretch"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("stretched picture"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..SamplerDescriptor::default()
        });
        Self {
            graphics: graphics.clone(),
            pipeline,
            sampler,
        }
    }

    /// Makes the first version of a picture show the same thing as the next one.
    pub(super) fn stretch(&self, picture: &Texture) {
        let device = &self.graphics.device;
        let [larger, seen] = [0, 1].map(|level| version(picture, level));
        let bindings = device.create_bind_group(&BindGroupDescriptor {
            label: Some("stretched picture"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&seen),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("stretched picture"),
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("stretched picture"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &larger,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            ..RenderPassDescriptor::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..CORNERS, 0..1);
        drop(pass);
        self.graphics.queue.submit([encoder.finish()]);
    }
}

/// One of the versions of a picture, the largest one being the first.
fn version(picture: &Texture, level: u32) -> TextureView {
    picture.create_view(&TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..TextureViewDescriptor::default()
    })
}
