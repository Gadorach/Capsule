use glam::Vec3;

use crate::mesh::element::EdgeKey;

/// An edge as it is placed in the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeSight {
    /// The edge.
    pub edge: EdgeKey,
    /// Where its ends are.
    pub ends: [Vec3; 2],
}
