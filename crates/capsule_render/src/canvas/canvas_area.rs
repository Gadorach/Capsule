use glam::Vec2;

/// The part of the screen a picture covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasArea {
    /// The whole screen, whatever its shape.
    Everything,
    /// A part in the middle of the screen, whatever its shape.
    Centred {
        /// Width and height, 1 being those of the screen.
        size: Vec2,
    },
    /// A rectangle, in the units of the canvas.
    Rectangle {
        /// Upper left corner.
        corner: Vec2,
        /// Width and height.
        size: Vec2,
    },
}
