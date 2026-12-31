use serde::{Deserialize, Serialize};

use crate::asset::PictureReference;

/// How a projectile that stretches from the place it leaves is shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamDefinition {
    /// Piece that shows it, along its Z axis.
    pub picture: PictureReference,
    /// Length of that piece.
    pub piece_length: f32,
    /// Greatest length of the beam.
    pub length: f32,
}
