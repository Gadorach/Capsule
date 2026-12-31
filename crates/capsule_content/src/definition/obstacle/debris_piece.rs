use serde::{Deserialize, Serialize};

/// Something an obstacle breaks into.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebrisPiece {
    /// Piece of the scene of the obstacle that shows it.
    pub piece: usize,
    /// Where it leaves from, relative to the obstacle.
    pub offset: [f32; 3],
}
