use std::fmt;
use std::sync::Arc;

use capsule_render::device::GraphicsDevice;
use capsule_render::renderer::DrawTarget;
use egui::{Context, PlatformOutput, Pos2, RawInput, Rect, TextureId, Ui, Vec2};
use egui_system_font_provider::SystemFontProvider;
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use wgpu::{
    CommandEncoder, LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor, StoreOp,
    TextureFormat,
};

/// Least size the menus are made for, in points: they are drawn smaller in a smaller window.
const LEAST_SIZE: [f32; 2] = [700.0, 480.0];

/// Draws menus.
pub struct InterfacePainter {
    context: Context,
    renderer: Renderer,
    /// Pictures that the last menus were the last ones to use.
    unused: Vec<TextureId>,
}

impl InterfacePainter {
    /// Prepares the graphics card to draw menus on pixels of a format.
    pub fn new(graphics: &GraphicsDevice, format: TextureFormat) -> Self {
        let context = Context::default();
        // The fonts of the interface library lack Japanese characters, among others.
        context.add_font_provider(Arc::new(SystemFontProvider::new()));
        Self {
            context,
            renderer: Renderer::new(&graphics.device, format, RendererOptions::default()),
            unused: Vec::new(),
        }
    }

    /// State of the menus.
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// Draws menus over a picture, `content` adding what they contain.
    pub fn draw(
        &mut self,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        mut input: RawInput,
        content: impl FnMut(&mut Ui),
    ) -> PlatformOutput {
        let scale = input.viewport().native_pixels_per_point.unwrap_or(1.0);
        let size = target.size.map(|side| side as f32 / scale);
        let zoom = zoom(size);
        self.context.set_zoom_factor(zoom);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(size) / zoom));
        let mut output = self.context.run_ui(input, content);
        let (device, queue) = (&graphics.device, &graphics.queue);
        // A picture that goes away is destroyed at once, which only the menus that are already on the graphics card allow.
        for id in self.unused.drain(..) {
            self.renderer.free_texture(&id);
        }
        for (id, changes) in output.textures_delta.set.drain() {
            for change in changes {
                self.renderer.update_texture(device, queue, id, &change);
            }
        }
        let screen = ScreenDescriptor {
            size_in_pixels: target.size,
            pixels_per_point: output.pixels_per_point,
        };
        let shapes = self.context.tessellate(output.shapes, output.pixels_per_point);
        let prepared = self
            .renderer
            .update_buffers(device, queue, encoder, &shapes, &screen);
        queue.submit(prepared);
        {
            let pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("interface"),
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
            self.renderer
                .render(&mut pass.forget_lifetime(), &shapes, &screen);
        }
        self.unused.extend(output.textures_delta.free.drain());
        output.platform_output
    }
}

impl fmt::Debug for InterfacePainter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("InterfacePainter").finish_non_exhaustive()
    }
}

/// How large the menus are drawn in a window whose size is given in points, 1 being their usual size.
fn zoom(size: [f32; 2]) -> f32 {
    let [across, down] = [0, 1].map(|axis| size[axis] / LEAST_SIZE[axis]);
    across.min(down).min(1.0)
}

#[cfg(test)]
mod tests {
    use capsule_render::device::PictureTarget;
    use egui::{ColorImage, TextureOptions};
    use wgpu::ErrorFilter;

    use super::*;
    use crate::tested_graphics::graphics;

    #[test]
    fn a_picture_can_go_away_with_the_menus_that_show_it() {
        /// Width and height of the menus.
        const SIZE: [u32; 2] = [64, 64];
        let graphics = graphics().expect("a graphics card");
        let mut painter = InterfacePainter::new(&graphics, PictureTarget::FORMAT);
        let picture = PictureTarget::new(&graphics, SIZE);
        let pixels = picture.view();
        let scope = graphics.device.push_error_scope(ErrorFilter::Validation);
        for _ in 0..3 {
            let mut encoder = graphics.device.create_command_encoder(&Default::default());
            let target = DrawTarget::new(&pixels, SIZE);
            painter.draw(&graphics, &mut encoder, target, RawInput::default(), |ui| {
                let image = ColorImage::filled([4, 4], egui::Color32::WHITE);
                let shown = ui.ctx().load_texture("shown once", image, TextureOptions::LINEAR);
                ui.image(&shown);
            });
            graphics.queue.submit([encoder.finish()]);
        }
        let error = pollster::block_on(scope.pop());
        assert!(error.is_none(), "{error:?}");
        assert!(!painter.unused.is_empty());
    }

    #[test]
    fn menus_are_smaller_in_a_small_window_only() {
        assert_eq!(zoom([1920.0, 1080.0]), 1.0);
        assert_eq!(zoom([350.0, 960.0]), 0.5);
        assert_eq!(zoom([1400.0, 120.0]), 0.25);
    }
}
