use serde::{Deserialize, Serialize};

/// A piece an effect throws from a place of its own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrownPiece {
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Where it is when it leaves, from the centre of the effect and along its axes.
    pub place: [f32; 3],
}
