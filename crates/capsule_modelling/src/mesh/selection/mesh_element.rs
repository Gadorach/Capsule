use super::SelectionMode;
use crate::mesh::element::{EdgeKey, FaceKey, VertexKey};

/// Something the player can select.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeshElement {
    /// A vertex.
    Vertex(VertexKey),
    /// An edge.
    Edge(EdgeKey),
    /// A face.
    Face(FaceKey),
}

impl MeshElement {
    /// The mode that selects it.
    #[must_use]
    pub const fn mode(self) -> SelectionMode {
        match self {
            Self::Vertex(_) => SelectionMode::Vertices,
            Self::Edge(_) => SelectionMode::Edges,
            Self::Face(_) => SelectionMode::Faces,
        }
    }
}
