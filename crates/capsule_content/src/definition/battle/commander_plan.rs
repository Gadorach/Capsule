use serde::{Deserialize, Serialize};

use super::{SquadMember, StartPlan};
use crate::definition::common::DefinitionId;

/// Someone who leads borgs into battle, one after the other.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CommanderPlan {
    /// Who it is, or nothing for the player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commander: Option<DefinitionId>,
    /// Whether the player leads these borgs.
    pub is_player: bool,
    /// Position of the controller of that player, or nothing when any of them will do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<usize>,
    /// Whether the machine plays for that player as long as their controller is not there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_stand_in: bool,
    /// Position of the view that shows these borgs when several share the screen, or nothing for one of those left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<usize>,
    /// The borgs, in the order they fight.
    pub squad: Vec<SquadMember>,
    /// Whether the first borg comes back after the last one.
    pub repeats: bool,
    /// Where the first one starts.
    pub start: StartPlan,
    /// Level of the borgs that have none.
    pub level: i32,
    /// How well the machine plays, from 0 to 15.
    pub skill: u32,
    /// Manner of speaking.
    pub manner: u32,
}
