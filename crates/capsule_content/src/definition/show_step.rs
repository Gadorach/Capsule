use serde::{Deserialize, Serialize};

use super::audio::SoundName;
use super::common::DefinitionId;

/// A moment of what a team shows of its burst, while nothing else moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowStep {
    /// Ticks it lasts.
    pub ticks: u32,
    /// Whether only the team of a player shows it.
    #[serde(default)]
    pub needs_player: bool,
    /// How the cameras of the players of the team show their units.
    #[serde(default)]
    pub camera: Option<DefinitionId>,
    /// What is heard when it starts.
    #[serde(default)]
    pub sound: Option<SoundName>,
    /// What appears on each unit that bursts when it starts.
    /// What lasts is seen until the units move again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<DefinitionId>,
}
