use serde::{Deserialize, Serialize};

use super::{DebrisPiece, ObstacleReturn};
use crate::asset::AssetReference;
use crate::definition::borg::combat::Volume;

/// Something that stands on a stage and can be broken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstacleDefinition {
    /// The scene its pieces are in.
    pub scene: AssetReference,
    /// Piece that shows it.
    pub piece: usize,
    /// Piece that lies on the floor under it as long as it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<usize>,
    /// Whether both sides of its surfaces are drawn once only its shape is seen.
    #[serde(default)]
    pub shows_both_sides: bool,
    /// Hit points.
    pub health: f32,
    /// What is hit, and what keeps the units out.
    pub volumes: Vec<Volume>,
    /// What the units stand on, where it is flat and faces up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<Volume>,
    /// What it breaks into.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub debris: Vec<DebrisPiece>,
    /// How it comes back, or nothing when it never does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns: Option<ObstacleReturn>,
}
