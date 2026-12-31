use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{BracketMatch, ContestRules, TournamentName, TournamentStep};
use crate::account::PlayerName;

/// A tournament, as a player sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentState {
    /// What tells it from the others.
    pub name: TournamentName,
    /// What the players read, by language.
    pub titles: BTreeMap<String, String>,
    /// What its battles are played with.
    pub rules: ContestRules,
    /// Where it is.
    pub step: TournamentStep,
    /// Most players.
    pub size: u32,
    /// Those who have entered.
    pub players: Vec<PlayerName>,
    /// Whether the player is one of them.
    pub is_in: bool,
    /// The matches of each round, once it plays.
    pub rounds: Vec<Vec<BracketMatch>>,
    /// The name of what the winner gets, by language, if there is anything.
    pub prize: Option<BTreeMap<String, String>>,
    /// Whoever has won it.
    pub champion: Option<PlayerName>,
}
