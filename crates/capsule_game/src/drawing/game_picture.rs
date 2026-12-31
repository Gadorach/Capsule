use capsule_render::canvas::{Canvas, CanvasArea, CanvasPicture, DrawnImage};
use capsule_render::renderer::DrawTarget;
use glam::{Vec2, Vec4};
use wgpu::CommandEncoder;

use super::{PictureLayout, PicturePainter};

/// What is around the picture of the game.
const SURROUNDINGS: Vec4 = Vec4::W;

/// The picture of the game before it is put in the window.
#[derive(Debug, Default)]
pub struct GamePicture {
    /// What the game is drawn on, or nothing while it is drawn on the window itself.
    image: Option<DrawnImage>,
}

impl GamePicture {
    /// Draws the game with `draw`, where the layout tells.
    pub fn draw(
        &mut self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        window: DrawTarget,
        layout: &PictureLayout,
        draw: impl FnOnce(&mut PicturePainter, &mut CommandEncoder, DrawTarget),
    ) {
        if layout.covers(window.size) {
            self.image = None;
            draw(painter, encoder, window);
            return;
        }
        let limit = painter.graphics.device.limits().max_texture_dimension_2d;
        let size = layout.drawn.map(|length| length.min(limit));
        let image = self.image.take().filter(|image| image.size() == size);
        let image = image.unwrap_or_else(|| {
            DrawnImage::new(
                &painter.graphics,
                &painter.canvas,
                painter.scenes.format().colour,
                size,
            )
        });
        draw(painter, encoder, image.target());
        let pixels = |lengths: [u32; 2]| Vec2::from(lengths.map(|length| length as f32));
        let canvas = Canvas {
            size: pixels(window.size),
            pictures: vec![
                CanvasPicture::shade(SURROUNDINGS),
                CanvasPicture {
                    image: Some(image.image()),
                    area: CanvasArea::Rectangle {
                        corner: pixels(layout.corner),
                        size: pixels(layout.size),
                    },
                    part: CanvasPicture::WHOLE,
                    colour: Vec4::ONE,
                },
            ],
        };
        painter.canvas.draw(&painter.graphics, encoder, window, &canvas);
        self.image = Some(image);
    }
}
