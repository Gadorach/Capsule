use std::sync::Arc;

use capsule_film::picture::FilmPicture;
use capsule_model::scene::Framing;
use capsule_render::canvas::{Canvas, CanvasArea, CanvasPicture, CanvasRenderer, MovingImage};
use capsule_render::device::GraphicsDevice;
use capsule_render::renderer::DrawTarget;
use glam::{Vec2, Vec4};
use wgpu::CommandEncoder;

/// The pictures of a film in the graphics card.
#[derive(Debug, Default)]
pub struct FilmImage {
    image: Option<MovingImage>,
    /// The picture it shows.
    shown: Option<Arc<FilmPicture>>,
}

impl FilmImage {
    /// Draws a picture over the whole target, cut on two sides when the shapes are different.
    pub fn draw(
        &mut self,
        graphics: &GraphicsDevice,
        canvas: &mut CanvasRenderer,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        picture: &Arc<FilmPicture>,
    ) {
        let usable = self.image.take().filter(|image| image.size() == picture.size);
        let is_known = usable.is_some();
        let image = usable.unwrap_or_else(|| MovingImage::new(graphics, canvas, picture.size));
        let is_shown = |shown: &Arc<FilmPicture>| Arc::ptr_eq(shown, picture);
        if !is_known || !self.shown.as_ref().is_some_and(is_shown) {
            image.show(graphics, &picture.pixels);
            self.shown = Some(Arc::clone(picture));
        }
        let [width, height] = target.size.map(|length| length as f32);
        let framing = Framing::new(target.part, width / height);
        let whole = Canvas {
            size: Vec2::ONE,
            pictures: vec![CanvasPicture {
                image: Some(image.image()),
                area: CanvasArea::Everything,
                part: framing.seen_of_cover(),
                colour: Vec4::ONE,
            }],
        };
        canvas.draw(graphics, encoder, target, &whole);
        self.image = Some(image);
    }
}
