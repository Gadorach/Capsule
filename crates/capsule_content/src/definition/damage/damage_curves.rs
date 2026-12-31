use serde::{Deserialize, Serialize};

/// Damage multipliers of the units a kind of player leads.
///
/// The steps of a curve go from everything left to nothing left.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DamageCurves {
    /// What they give, by row of the handicap of their team.
    pub attack_handicap: Vec<f32>,
    /// What they give, by curve of the strike, then by share of their hit points they have lost.
    pub attack_health: Vec<Vec<f32>>,
    /// What they give, by curve of the strike, then by share of its energy their team has lost.
    pub attack_energy: Vec<Vec<f32>>,
    /// What they take, by curve of the borg, then by row of the handicap of their team.
    pub defence_handicap: Vec<Vec<f32>>,
    /// What they take, by curve of the borg, then by share of their hit points they have lost.
    pub defence_health: Vec<Vec<f32>>,
    /// What they take, by curve of the borg, then by share of its energy their team has lost.
    pub defence_energy: Vec<Vec<f32>>,
}
