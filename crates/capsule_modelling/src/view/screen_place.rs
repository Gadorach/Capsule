use glam::Vec2;

/// Where a place is on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenPlace {
    /// Its position, in points.
    pub position: Vec2,
    /// Its depth, from 1 near the camera to 0 far away.
    pub depth: f32,
}
