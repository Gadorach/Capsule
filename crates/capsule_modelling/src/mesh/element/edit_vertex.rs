use glam::Vec3;

use super::VertexWeights;

/// A place that the faces around it share.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EditVertex {
    /// Its position as the model is at rest.
    pub position: Vec3,
    /// The joints that carry it.
    pub weights: VertexWeights,
}
