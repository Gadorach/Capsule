use serde::{Deserialize, Serialize};

use super::audio::SoundName;
use super::common::DefinitionId;

/// How a player calls another borg of its squad while the one that fights is still well.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeDefinition {
    /// Addition without which no player can do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addition: Option<DefinitionId>,
    /// How the borg that fights goes away.
    pub departure: DepartureDefinition,
    /// Ticks between its end and the next borg.
    pub return_ticks: u32,
    /// What is heard when the player chooses the borg that comes next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_sound: Option<SoundName>,
}

/// How a unit leaves the battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepartureDefinition {
    /// Ticks it takes to become as thin as possible.
    pub ticks: u32,
    /// Colour added to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<DefinitionId>,
}
