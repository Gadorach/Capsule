use capsule_render::canvas::{Canvas, CanvasArea, CanvasPicture, DrawnImage};
use capsule_render::renderer::DrawTarget;
use capsule_screen::board::PictureEcho;
use glam::{Vec2, Vec4};
use wgpu::CommandEncoder;

use super::PicturePainter;

/// The last pictures of a screen that shows the previous one over each of them.
#[derive(Debug, Default)]
pub struct EchoImages {
    /// The last picture that has been drawn.
    drawn: Option<DrawnImage>,
    /// The last one of the tick before.
    kept: Option<DrawnImage>,
    /// The tick of the last picture.
    tick: u64,
}

impl EchoImages {
    /// Draws a picture of a tick with `draw`, and the last one of the tick before over it.
    pub fn draw(
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        (tick, echo): (u64, PictureEcho),
        draw: impl FnOnce(&mut PicturePainter, &mut CommandEncoder, DrawTarget),
    ) {
        let mut images = std::mem::take(&mut painter.echoes);
        if images.tick != tick {
            std::mem::swap(&mut images.drawn, &mut images.kept);
            images.tick = tick;
        }
        let has_size = |image: &DrawnImage| image.size() == target.size;
        images.kept = images.kept.filter(has_size);
        let drawn = images.drawn.take().filter(has_size).unwrap_or_else(|| {
            let format = painter.scenes.format().colour;
            DrawnImage::new(&painter.graphics, &painter.canvas, format, target.size)
        });
        draw(painter, encoder, drawn.target());
        if let Some(kept) = &images.kept {
            show(painter, encoder, drawn.target(), kept, echo);
        }
        let whole = PictureEcho {
            opacity: 1.0,
            size: Vec2::ONE,
        };
        show(painter, encoder, target, &drawn, whole);
        images.drawn = Some(drawn);
        painter.echoes = images;
    }
}

/// Shows an image in the middle of a picture.
fn show(
    painter: &mut PicturePainter,
    encoder: &mut CommandEncoder,
    target: DrawTarget,
    image: &DrawnImage,
    echo: PictureEcho,
) {
    let canvas = Canvas {
        size: Vec2::ONE,
        pictures: vec![CanvasPicture {
            image: Some(image.image()),
            area: CanvasArea::Centred { size: echo.size },
            part: CanvasPicture::WHOLE,
            colour: Vec4::ONE.with_w(echo.opacity),
        }],
    };
    painter.canvas.draw(&painter.graphics, encoder, target, &canvas);
}
