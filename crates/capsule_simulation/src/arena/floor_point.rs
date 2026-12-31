use glam::Vec3;

/// A point of the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorPoint {
    /// Height.
    pub height: f32,
    /// Direction the floor faces.
    pub normal: Vec3,
}
