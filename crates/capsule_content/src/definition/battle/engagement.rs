use serde::{Deserialize, Serialize};

/// What a unit the machine plays tries to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engagement {
    /// Goes around the nearest enemy.
    #[default]
    Fight,
    /// Stays where it came, and only shoots.
    Hold,
    /// Does nothing where it came, until it is hit or an enemy comes near.
    Wait,
    /// Stays between the place where it came and its target.
    Guard,
    /// Goes around the marked enemies.
    HuntMarked,
    /// Stays around the marked unit of its team.
    Escort,
    /// Goes around the enemies the players lead.
    HuntPlayers,
    /// Goes around the enemies the machine plays.
    HuntMachines,
    /// Stays where it came and only shoots, until it falls from there or is thrown down.
    HoldHigh,
    /// Never moves and only shoots, until it is thrown down.
    HoldStill,
    /// Fights a giant.
    FightGiant,
}
