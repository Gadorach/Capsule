use glam::Vec2;

use super::{CanvasArea, CanvasPicture};

/// Flat pictures, drawn in this order.
///
/// The canvas is as large as the screen allows without changing its shape, in the middle of it.
#[derive(Debug, Clone)]
pub struct Canvas<'a> {
    /// Width and height, in the units of its pictures.
    pub size: Vec2,
    /// The pictures.
    pub pictures: Vec<CanvasPicture<'a>>,
}

impl Canvas<'_> {
    /// Upper left and lower right corners of an area, from -1 to 1 and upwards as the graphics card counts them.
    pub(super) fn corners(&self, area: CanvasArea, screen: Vec2) -> [Vec2; 2] {
        let upwards = Vec2::new(1.0, -1.0);
        match area {
            CanvasArea::Everything => [-upwards, upwards],
            CanvasArea::Centred { size } => [-upwards * size, upwards * size],
            CanvasArea::Rectangle { corner, size } => {
                let zoom = (screen / self.size).min_element();
                let middle = self.size / 2.0;
                [corner, corner + size].map(|place| (place - middle) * zoom / (screen / 2.0) * upwards)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_canvas_stays_in_the_middle_of_a_wide_screen() {
        let canvas = Canvas {
            size: Vec2::new(640.0, 480.0),
            pictures: Vec::new(),
        };
        let whole = CanvasArea::Rectangle {
            corner: Vec2::ZERO,
            size: canvas.size,
        };
        let screen = Vec2::new(1920.0, 1080.0);
        assert_eq!(
            canvas.corners(whole, screen),
            [Vec2::new(-0.75, 1.0), Vec2::new(0.75, -1.0)]
        );
        assert_eq!(
            canvas.corners(CanvasArea::Everything, screen),
            [Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0)]
        );
        let half = CanvasArea::Centred {
            size: Vec2::new(0.5, 0.25),
        };
        assert_eq!(
            canvas.corners(half, screen),
            [Vec2::new(-0.5, 0.25), Vec2::new(0.5, -0.25)]
        );
    }
}
