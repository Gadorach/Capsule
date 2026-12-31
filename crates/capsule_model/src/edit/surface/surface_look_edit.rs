use serde::{Deserialize, Serialize};

use crate::edit::fields::is_false;
use crate::mesh::FaceCulling;

/// What has been changed in how a surface is held and seen, only what is not the same having a value.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SurfaceLookEdit {
    /// The name the player has given it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The joint that carries it, by its position in the part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<usize>,
    /// Its material.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<usize>,
    /// Which side of its triangles is not drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub culling: Option<FaceCulling>,
    /// Whether it has been taken away.
    #[serde(skip_serializing_if = "is_false")]
    pub is_removed: bool,
}

impl SurfaceLookEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}
