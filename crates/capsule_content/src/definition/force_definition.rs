use serde::{Deserialize, Serialize};

use super::ArrivalDefinition;
use super::common::DefinitionId;

/// What a team can lose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForceDefinition {
    /// Energy of a team that has no squad to count; each borg it loses takes its cost.
    pub energy: f32,
    /// The energy counted from the squads is a multiple of this.
    pub energy_step: f32,
    /// Share of the cost of a borg its team loses when the machine plays it.
    pub machine_cost: f32,
    /// Ticks between the end of a borg and the next one.
    pub return_ticks: u32,
    /// Number of directions around an ally a borg can come back from.
    pub return_directions: u32,
    /// Distance from the middle of the stage a borg without ally comes back at.
    pub lone_return_distance: f32,
    /// Distance from a side of the stage of a borg that would come back beyond it.
    pub return_margin: f32,
    /// How much higher than the floor a borg comes near an ally when the floor is above the height of its plan.
    pub raised_height: f32,
    /// Most units in a battle at the same time.
    pub most_units: usize,
    /// How well the machine plays the units of a battle outside of the campaign, from 0 to 15.
    pub machine_skill: u32,
    /// Ways a unit appears, by number.
    pub arrivals: Vec<ArrivalDefinition>,
    /// Way a unit that is already there appears again once a strike has made it another borg.
    pub change: ArrivalDefinition,
    /// Row of the tables of damage multipliers of a team whose plan has none.
    pub handicap: usize,
    /// Borg that takes the place of a squad without any borg left, in the teams that outlive their squads.
    /// Its team loses nothing with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_resort: Option<DefinitionId>,
    /// Ticks nothing can hit a unit of a player once it has appeared.
    pub safe_ticks: u32,
}

impl ForceDefinition {
    /// Every way a unit appears.
    pub fn all_arrivals(&self) -> impl Iterator<Item = &ArrivalDefinition> {
        self.arrivals.iter().chain([&self.change])
    }
}
