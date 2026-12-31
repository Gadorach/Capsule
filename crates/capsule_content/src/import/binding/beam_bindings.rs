use serde::Deserialize;

use crate::asset::AssetReference;

/// What the disc keeps in no table about the beams.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamBindings {
    /// Scene with the pieces that show them.
    pub scene: AssetReference,
    /// Length of these pieces.
    pub piece_length: f32,
    /// Width of these pieces.
    pub piece_width: f32,
    /// Ticks before a beam fades.
    pub lifetime: u32,
}
