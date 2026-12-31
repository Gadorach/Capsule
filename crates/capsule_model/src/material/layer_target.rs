use serde::{Deserialize, Serialize};

/// The part of the surface a texture layer changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerTarget {
    /// The base colour, before lighting.
    #[default]
    Diffuse,
    /// The highlight colour, before lighting.
    Specular,
    /// The final colour, after lighting.
    Final,
}
