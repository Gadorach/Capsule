use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::SurfaceEdit;

/// What has been changed in the triangles of a model.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelGeometry {
    /// The changes of the surfaces that the model has, by their positions.
    pub surfaces: BTreeMap<usize, SurfaceEdit>,
    /// The surfaces that are added, in their order.
    pub added: Vec<SurfaceEdit>,
}

impl ModelGeometry {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.surfaces.is_empty() && self.added.is_empty()
    }
}
