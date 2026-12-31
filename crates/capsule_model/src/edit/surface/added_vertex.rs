use serde::{Deserialize, Serialize};

use super::{SourceVertex, VertexShift};

/// A vertex that the surface does not have in its file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AddedVertex {
    /// The vertices of the file it is between, with shares that add up to 1, or nothing when it comes from none.
    pub sources: Vec<(SourceVertex, f32)>,
    /// What is added to them, or the vertex itself when it comes from none.
    pub shift: VertexShift,
}
