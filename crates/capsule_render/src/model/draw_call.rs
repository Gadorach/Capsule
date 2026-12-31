use std::ops::Range;

use capsule_model::material::DrawTurn;

use crate::pipeline::PipelineKey;

/// Triangles drawn at once.
#[derive(Debug, Clone)]
pub(crate) struct DrawCall {
    /// Position in the model of the mesh the triangles come from.
    pub(crate) mesh: usize,
    pub(crate) indices: Range<u32>,
    /// Position in the model of the first vertex of the mesh.
    pub(crate) first_vertex: u32,
    pub(crate) material: usize,
    /// Joint that shows the triangles or hides them.
    pub(crate) carrier: usize,
    pub(crate) pipeline: PipelineKey,
    pub(crate) turn: DrawTurn,
}
