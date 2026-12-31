use serde::{Deserialize, Serialize};

use crate::mesh::FaceCulling;

/// A surface that the file does not have, which comes after its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedSurface {
    /// Its name, if it has any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The part it belongs to.
    pub part: usize,
    /// The joint that carries it, by its position in the part.
    pub joint: usize,
    /// Its material.
    pub material: usize,
    /// Which side of its triangles is not drawn.
    pub culling: FaceCulling,
}
