use serde::{Deserialize, Serialize};

use super::borg::combat::Volume;

/// Something of a stage that the cameras see through when it hides their unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDecor {
    /// Piece of the model of the stage that shows it.
    pub piece: usize,
    /// What it fills, from the first joint of the piece.
    pub volumes: Vec<Volume>,
    /// The parts of it that the strikes which reach the decor hit, from the same joint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strikable: Vec<Volume>,
}
