use std::collections::BTreeMap;

use capsule_disc::executable::Address;
use serde::Deserialize;

use crate::import::NameSource;

/// Where a version of the game keeps its campaign.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignTables {
    /// Missions, the first one being unused.
    pub missions: Address,
    /// Scenes that need no battle, the first one being unused.
    pub events: Address,
    /// What is said before the battles, the first dialogue being unused.
    pub dialogues: Address,
    /// Battle of each mission.
    pub battles: Address,
    /// What comes during the battle of each mission.
    pub waves: Address,
    /// Opponents of the battles.
    pub opponents: Address,
    /// Borgs of the opponents.
    pub opponent_squads: Address,
    /// Borgs of each commander.
    pub squads: Address,
    /// Groups of borgs one of which is drawn.
    pub groups: Address,
    /// What each borg the player gathers is made from.
    pub recipes: Address,
    /// Position of each borg in the list of the player, by family.
    pub borg_places: Address,
    /// Colours of the letters.
    pub letter_colours: Address,
    /// Names of the commanders, by language.
    pub commander_names: BTreeMap<String, NameSource>,
    /// Tables only the scripts understand, by name.
    #[serde(default)]
    pub others: BTreeMap<String, Address>,
}
