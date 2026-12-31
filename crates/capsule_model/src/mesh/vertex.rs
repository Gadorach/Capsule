use glam::{Vec2, Vec3, Vec4};

/// Most joints that can move one vertex.
pub const JOINTS_PER_VERTEX: usize = 4;

/// A corner of a surface, placed as the model is at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Position.
    pub position: Vec3,
    /// Direction the surface faces.
    pub normal: Vec3,
    /// Position on the texture.
    pub coordinates: Vec2,
    /// Colour and opacity.
    pub colour: Vec4,
    /// Joints that move the vertex.
    pub joints: [u16; JOINTS_PER_VERTEX],
    /// Share of each joint, adding up to 1.
    pub weights: [f32; JOINTS_PER_VERTEX],
}
