use glam::Vec2;

/// Where the mouse can take something on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SightArea {
    /// Where the mouse is, in points.
    pub centre: Vec2,
    /// How far from it something can be, in points.
    pub reach: f32,
}
