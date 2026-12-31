use capsule_model::scene::{Framing, ScreenPart};
use glam::Vec4;
use wgpu::{
    Color, CommandEncoder, IndexFormat, LoadOp, Operations, RenderPass, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline, StoreOp, TextureView,
};

use super::changed_vertices::ChangedVertices;
use super::frame_attachments::FrameAttachments;
use super::frame_bindings::{FrameParts, SceneView};
use super::instance_draw::{ChangedMaterial, InstanceDraw, instance_draws, sort_draws};
use crate::device::GraphicsDevice;
use crate::memory::{DataPart, DrawingData, DrawingMemory, SentData};
use crate::model::{MaterialUniform, ModelStore};
use crate::overlay::{OverlayDraws, OverlayLayer, OverlayPipelines};
use crate::pipeline::{BindingLayouts, Cover, PipelineSet, PixelFormat, SHADE_CORNERS, shade_pipeline};
use crate::scene::Scene;

const FRAME_GROUP: u32 = 0;
const MATERIAL_GROUP: u32 = 1;
/// Depths of a picture, from the first one the graphics card knows to the last one.
const DEPTH_RANGE: [f32; 2] = [0.0, 1.0];
/// Depth of the farthest places.
const FARTHEST_DEPTH: f32 = 0.0;

/// A picture to draw a scene on.
#[derive(Debug, Clone, Copy)]
pub struct DrawTarget<'a> {
    /// The pixels.
    pub view: &'a TextureView,
    /// Width and height, in pixels.
    pub size: [u32; 2],
    /// Part of the picture that is drawn on.
    pub part: ScreenPart,
    /// Whether what is drawn there is made for a picture of its own, instead of for a part of one.
    pub is_alone: bool,
}

impl<'a> DrawTarget<'a> {
    /// A whole picture.
    #[must_use]
    pub const fn new(view: &'a TextureView, size: [u32; 2]) -> Self {
        Self {
            view,
            size,
            part: ScreenPart::WHOLE,
            is_alone: false,
        }
    }

    /// The same picture, only drawn on a part of it.
    #[must_use]
    pub const fn within(self, part: ScreenPart) -> Self {
        Self { part, ..self }
    }

    /// The same part, which may show something made for a picture of its own.
    #[must_use]
    pub const fn alone(self, is_alone: bool) -> Self {
        Self { is_alone, ..self }
    }

    /// Keeps a pass on the part that is drawn on, or tells that nothing of it is on the picture.
    pub(crate) fn confine(&self, pass: &mut RenderPass) -> bool {
        let [left, top, width, height] = self.part.pixels(self.size);
        if width == 0 || height == 0 {
            return false;
        }
        let [x, y, w, h] = [left, top, width, height].map(|length| length as f32);
        pass.set_viewport(x, y, w, h, DEPTH_RANGE[0], DEPTH_RANGE[1]);
        pass.set_scissor_rect(left, top, width, height);
        true
    }

    /// Width and height of the part that is drawn on, in pixels.
    pub(crate) fn part_size(&self) -> [f32; 2] {
        let [_, _, width, height] = self.part.pixels(self.size);
        [width, height].map(|length| length.max(1) as f32)
    }

    /// How the part that is drawn on shows what is made for a picture of the original shape.
    fn framing(&self) -> Framing {
        let [width, height] = self.part_size();
        let [picture_width, picture_height] = self.size.map(|length| length.max(1) as f32);
        Framing {
            aspect_ratio: width / height,
            ..Framing::of(self.part, self.is_alone, picture_width / picture_height)
        }
    }
}

/// Draws scenes.
#[derive(Debug)]
pub struct SceneRenderer {
    layouts: BindingLayouts,
    pipelines: PipelineSet,
    shade: RenderPipeline,
    negative: RenderPipeline,
    /// What draws the overlays, once there has been one.
    overlays: Option<OverlayPipelines>,
    models: ModelStore,
    format: PixelFormat,
    attachments: Option<FrameAttachments>,
    memory: DrawingMemory,
    /// Whether the edges of the textures that have holes are drawn again, finer than their pixels.
    pub redraws_edges: bool,
}

impl SceneRenderer {
    /// Prepares the graphics card to draw on pixels of a format, with as many samples as it can up to those of the
    /// format.
    #[must_use]
    pub fn new(graphics: &GraphicsDevice, format: PixelFormat) -> Self {
        let format = graphics.supported(format);
        let layouts = BindingLayouts::new(&graphics.device);
        Self {
            pipelines: PipelineSet::new(&graphics.device, &layouts, format),
            shade: shade_pipeline(&graphics.device, format, Cover::Mixed),
            negative: shade_pipeline(&graphics.device, format, Cover::Negative),
            overlays: None,
            models: ModelStore::new(graphics, &layouts),
            layouts,
            format,
            attachments: None,
            memory: DrawingMemory::new(graphics),
            redraws_edges: false,
        }
    }

    /// Changes the number of samples per pixel, the models staying as they are.
    pub fn set_samples(&mut self, graphics: &GraphicsDevice, samples: u32) {
        let format = graphics.supported(PixelFormat {
            samples,
            ..self.format
        });
        if format != self.format {
            self.pipelines = PipelineSet::new(&graphics.device, &self.layouts, format);
            self.shade = shade_pipeline(&graphics.device, format, Cover::Mixed);
            self.negative = shade_pipeline(&graphics.device, format, Cover::Negative);
            self.format = format;
        }
    }

    /// The pixels it draws on.
    #[must_use]
    pub const fn format(&self) -> PixelFormat {
        self.format
    }

    /// What stores the models this renderer draws.
    #[must_use]
    pub const fn models(&self) -> &ModelStore {
        &self.models
    }

    /// Draws a scene, over the previous one when it has no background.
    ///
    /// A background covers the whole picture, not only the part that is drawn on.
    pub fn draw(
        &mut self,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        scene: &Scene,
    ) {
        self.draw_with(graphics, encoder, target, scene, &[]);
    }

    /// Draws a scene, then the layers that are over it, one after the other.
    pub fn draw_with(
        &mut self,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        scene: &Scene,
        layers: &[OverlayLayer],
    ) {
        let attachments = match self.attachments.take() {
            Some(attachments)
                if attachments.size == target.size && attachments.samples == self.format.samples =>
            {
                attachments
            }
            _ => FrameAttachments::new(&graphics.device, target.size, self.format),
        };
        let mut data = DrawingData::default();
        let view = SceneView {
            framing: target.framing(),
            redraws_edges: self.redraws_edges,
        };
        let frame = FrameParts::gather(&mut data, scene, &view);
        let uniforms = changed_uniforms(&mut data, scene);
        let changed_vertices = ChangedVertices::gather(&mut data, scene);
        let shade = scene.shade.map(|colour| data.add(&[colour]));
        let negative = scene.is_negative.then(|| data.add(&[Vec4::ONE]));
        let overlay = (!layers.is_empty()).then(|| {
            OverlayDraws::gather(&mut data, layers, &scene.camera, view.framing, target.part_size())
        });
        if overlay.is_some() && self.overlays.as_ref().map(OverlayPipelines::format) != Some(self.format) {
            self.overlays = Some(OverlayPipelines::new(&graphics.device, self.format));
        }
        let sent = self.memory.send(graphics, encoder, &data);
        let frame = frame.bind(graphics, &self.layouts, &sent);
        let changed_materials = self.bind_changed_materials(scene, &uniforms, &sent);
        let mut draws = instance_draws(scene, &changed_materials);
        sort_draws(&mut draws, scene);
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: attachments.colour.as_ref().unwrap_or(target.view),
                    depth_slice: None,
                    resolve_target: attachments.colour.as_ref().map(|_| target.view),
                    ops: Operations {
                        load: scene.background.map_or(LoadOp::Load, |background| {
                            let [r, g, b] = background.to_array().map(f64::from);
                            LoadOp::Clear(Color { r, g, b, a: 1.0 })
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &attachments.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(FARTHEST_DEPTH),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..RenderPassDescriptor::default()
            });
            if target.confine(&mut pass) {
                if let Some(shade) = shade {
                    // Covers what is already drawn with a colour.
                    pass.set_pipeline(&self.shade);
                    pass.set_vertex_buffer(0, sent.slice(shade));
                    pass.draw(0..SHADE_CORNERS, 0..1);
                }
                pass.set_bind_group(FRAME_GROUP, &frame, &[]);
                let changed = changed_vertices.as_ref().map(|changed| (changed, &sent));
                self.draw_instances(&mut pass, scene, &draws, changed);
                if let Some(negative) = negative {
                    pass.set_pipeline(&self.negative);
                    pass.set_vertex_buffer(0, sent.slice(negative));
                    pass.draw(0..SHADE_CORNERS, 0..1);
                }
                if let Some((overlay, pipelines)) = overlay.as_ref().zip(self.overlays.as_ref()) {
                    overlay.draw(&graphics.device, &mut pass, pipelines, &sent);
                }
            }
        }
        self.attachments = Some(attachments);
    }

    /// Binds the materials that replace those of the models, instance by instance, `uniforms` telling where the
    /// numbers of each one are.
    fn bind_changed_materials<'a>(
        &self,
        scene: &'a Scene,
        uniforms: &[DataPart],
        sent: &SentData,
    ) -> Vec<Vec<ChangedMaterial<'a>>> {
        let mut uniforms = uniforms.iter();
        let changed = scene.instances.iter().map(|instance| {
            let materials = instance.materials.iter().zip(&mut uniforms);
            materials
                .map(|((position, material), uniform)| ChangedMaterial {
                    position: *position,
                    material,
                    stored: self
                        .models
                        .bind(material, sent.binding(*uniform), &instance.model.pictures),
                })
                .collect()
        });
        changed.collect()
    }

    fn draw_instances(
        &self,
        pass: &mut RenderPass,
        scene: &Scene,
        draws: &[InstanceDraw],
        changed: Option<(&ChangedVertices, &SentData)>,
    ) {
        let mut bound = None;
        for draw in draws {
            let Some(pipeline) = self.pipelines.get(draw.pipeline) else {
                continue;
            };
            let changed = changed.and_then(|(changed, sent)| {
                let first_vertex = changed.first_vertex(draw.instance, draw.call.mesh)?;
                Some((sent.slice(changed.part), first_vertex))
            });
            if bound != Some((draw.instance, changed.is_some())) {
                let model = scene.instances[draw.instance].model;
                let vertices = changed.map_or(model.vertices.slice(..), |(vertices, _)| vertices);
                pass.set_vertex_buffer(0, vertices);
                pass.set_index_buffer(model.indices.slice(..), IndexFormat::Uint32);
                bound = Some((draw.instance, changed.is_some()));
            }
            let first_vertex = changed.map_or(draw.call.first_vertex, |(_, first_vertex)| first_vertex);
            let instance = draw.instance as u32;
            pass.set_pipeline(pipeline);
            pass.set_bind_group(MATERIAL_GROUP, draw.material, &[]);
            pass.draw_indexed(
                draw.call.indices.clone(),
                first_vertex as i32,
                instance..instance + 1,
            );
        }
    }
}

/// Adds the numbers of the materials that replace those of the models to the data of the drawing, one after the other.
fn changed_uniforms(data: &mut DrawingData, scene: &Scene) -> Vec<DataPart> {
    let materials = scene.instances.iter().flat_map(|instance| &instance.materials);
    materials
        .map(|(_, material)| data.add(&[MaterialUniform::from(material)]))
        .collect()
}
