use capsule_network::service::ContestRules;
use serde::{Deserialize, Serialize};

/// How the ranking is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RankingSettings {
    /// Points of a player before the first battle.
    pub first: i32,
    /// Most points that a battle gives.
    pub step: i32,
    /// Most players that the ranking shows.
    pub shown: usize,
    /// What the ranked battles are played with.
    pub rules: ContestRules,
}
