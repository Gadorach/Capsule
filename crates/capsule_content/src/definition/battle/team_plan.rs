use serde::{Deserialize, Serialize};

use super::{CommanderPlan, WaveStep};

/// A side of a battle.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TeamPlan {
    /// Those who lead the borgs of the team.
    pub commanders: Vec<CommanderPlan>,
    /// What comes during the battle, each list going on by itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waves: Vec<Vec<WaveStep>>,
    /// Whether the team loses once it has no energy left.
    pub has_energy: bool,
    /// Energy the team starts with, or nothing to count its borgs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy: Option<f32>,
    /// Whether only the borgs of the players cost energy.
    pub only_players_cost: bool,
    /// Whether everyone of the team who has no borg left goes on with the last resort of the rules.
    pub outlives_squads: bool,
    /// Number of marked units whose loss makes the team lose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marked_to_lose: Option<u32>,
    /// Whether the units the machine plays sometimes choose a player instead of the nearest enemy.
    pub seeks_players: bool,
    /// Whether the units the machine plays go for what an enemy hides behind, when its borg says how.
    pub besieges: bool,
    /// Row of the tables of damage multipliers, the first one being the best for the team, or nothing for the
    /// usual one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handicap: Option<usize>,
    /// Whether the units the machine plays in the team give and take half of the damage.
    pub halves_machine: bool,
    /// Whether those who lead its borgs change what its hits gather for the burst.
    pub gathers_by_commander: bool,
}
