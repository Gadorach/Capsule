use serde::{Deserialize, Serialize};

/// Where a surface takes its base colour or its alpha from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourSource {
    /// From the material.
    #[default]
    Material,
    /// From the vertices.
    Vertex,
    /// From both, multiplied together, except the colours of a surface without light, which are added.
    Both,
}

const VERTEX: u32 = 2;
const BOTH: u32 = 3;

impl From<u32> for ColourSource {
    fn from(source: u32) -> Self {
        match source {
            VERTEX => Self::Vertex,
            BOTH => Self::Both,
            _ => Self::Material,
        }
    }
}
