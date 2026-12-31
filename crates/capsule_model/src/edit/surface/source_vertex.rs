use serde::{Deserialize, Serialize};

/// A vertex of the model that is being edited, as its file has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SourceVertex {
    /// The surface it belongs to.
    pub surface: u32,
    /// Its position among the vertices of the surface.
    pub vertex: u32,
}
