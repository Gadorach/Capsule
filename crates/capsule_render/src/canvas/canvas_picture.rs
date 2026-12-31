use glam::{Vec2, Vec4};

use super::{CanvasArea, ImageResource};

/// A flat picture, or a flat colour.
#[derive(Debug, Clone, Copy)]
pub struct CanvasPicture<'a> {
    /// The image, or nothing for a flat colour.
    pub image: Option<&'a ImageResource>,
    /// Where the picture is on the screen.
    pub area: CanvasArea,
    /// Upper left and lower right corners of the part of the image to show, from 0 to 1.
    pub part: [Vec2; 2],
    /// Colour and opacity the image is multiplied by.
    pub colour: Vec4,
}

impl<'a> CanvasPicture<'a> {
    /// The corners of a whole image.
    pub const WHOLE: [Vec2; 2] = [Vec2::ZERO, Vec2::ONE];

    /// A flat colour over the whole screen.
    #[must_use]
    pub const fn shade(colour: Vec4) -> Self {
        Self {
            image: None,
            area: CanvasArea::Everything,
            part: Self::WHOLE,
            colour,
        }
    }
}
