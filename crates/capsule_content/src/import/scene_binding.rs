use serde::Deserialize;

use crate::asset::AssetReference;

/// What a borg only plays in a scene, with clips of their own.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneBinding {
    /// Group of its scripts.
    pub group: usize,
    /// File of their clips.
    pub animations: AssetReference,
}
