use capsule_render::canvas::CanvasRenderer;
use capsule_render::device::GraphicsDevice;
use capsule_render::renderer::{PixelFormat, SceneRenderer};

use super::EchoImages;
use crate::film::FilmImage;

/// The graphics card, and what draws with it.
#[derive(Debug)]
pub struct PicturePainter {
    /// The graphics card.
    pub graphics: GraphicsDevice,
    /// What draws the models.
    pub scenes: SceneRenderer,
    /// What draws the flat pictures.
    pub canvas: CanvasRenderer,
    /// What draws the films.
    pub films: FilmImage,
    /// The last pictures of the screen that shows them again.
    pub echoes: EchoImages,
}

impl PicturePainter {
    /// Prepares the graphics card to draw on pixels of a format.
    pub fn new(graphics: GraphicsDevice, format: PixelFormat) -> Self {
        Self {
            scenes: SceneRenderer::new(&graphics, format),
            canvas: CanvasRenderer::new(&graphics, format.colour),
            films: FilmImage::default(),
            echoes: EchoImages::default(),
            graphics,
        }
    }
}
