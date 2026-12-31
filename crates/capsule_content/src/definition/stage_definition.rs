use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, LocalisedText};
use super::obstacle::{ObstacleTurns, PlacedObstacle};
use super::{StageDecor, StageReturns};
use crate::asset::AssetReference;

/// A place to fight in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDefinition {
    /// Displayed name.
    #[serde(default)]
    pub name: LocalisedText,
    /// Its number on the disc, the same at every time of the day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// What is drawn.
    pub model: AssetReference,
    /// Pieces of the model that are shown, or nothing when they all are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<usize>,
    /// Piece of the model that goes with the cameras and that the fog does not reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<usize>,
    /// Piece of the model that is only a dark sheet to a camera under the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<usize>,
    /// Pieces of the model that the cameras see through when they hide their unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor: Vec<StageDecor>,
    /// What units stand on.
    pub floor: AssetReference,
    /// What bodies cannot go through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<AssetReference>,
    /// What limits how high units go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<AssetReference>,
    /// Space units stay in.
    pub bounds: StageBounds,
    /// Where units come back.
    #[serde(default)]
    pub returns: StageReturns,
    /// What stands on it and can be broken: the lists a battle chooses from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub obstacles: Vec<Vec<PlacedObstacle>>,
    /// How their groups take turns, or nothing when they are all there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obstacle_turns: Option<ObstacleTurns>,
    /// The stage to use at each time of the day, or nothing when it never changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_time: Vec<DefinitionId>,
    /// Free values the scripts of mods can read.
    #[serde(default)]
    pub extra: toml::Table,
}

/// The space units stay in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageBounds {
    /// Lowest X, Y and Z.
    pub minimum: [f32; 3],
    /// Highest X, Y and Z.
    pub maximum: [f32; 3],
}
