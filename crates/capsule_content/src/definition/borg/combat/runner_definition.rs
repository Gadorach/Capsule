use serde::{Deserialize, Serialize};

use super::ProjectilePiece;
use crate::definition::audio::SoundName;

/// Pieces that run one after the other along the line a projectile draws, and strike nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerDefinition {
    /// The piece each of them is, which points along its way.
    pub piece: ProjectilePiece,
    /// Ticks between two of them.
    pub period: u32,
    /// Distances chance chooses among in each tick for each of them, for a unit of the usual size.
    pub steps: Vec<f32>,
    /// What their size and those distances are multiplied by.
    #[serde(default = "usual_size")]
    pub size: f32,
    /// Most that chance adds to the size of each of them along its axes.
    #[serde(default)]
    pub swelling: f32,
    /// Whether they go from the projectile to where its line begins, rather than the other way.
    #[serde(default)]
    pub goes_back: bool,
    /// Whether they wait until the projectile strikes all along its line.
    #[serde(default)]
    pub waits: bool,
    /// What the first of them is heard doing when it leaves, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<SoundName>,
    /// How many of them leave from one that is heard to the next one.
    #[serde(default = "all_heard")]
    pub heard_period: u32,
}

const fn usual_size() -> f32 {
    1.0
}

const fn all_heard() -> u32 {
    1
}
