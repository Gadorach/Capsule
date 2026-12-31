use serde::{Deserialize, Serialize};

use super::AssetReference;

/// A picture: one piece of a scene.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureReference {
    /// File of the scene.
    pub scene: AssetReference,
    /// Position of the piece in the scene.
    pub piece: usize,
}
