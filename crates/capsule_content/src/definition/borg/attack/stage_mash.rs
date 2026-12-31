use serde::{Deserialize, Serialize};

use super::{PlanNumber, StageButton};

/// How pressing buttons makes a stage longer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageMash {
    /// What each press adds, the last value being used for all the next ones.
    ///
    /// A single value counts all the buttons pressed in a tick, else they count once.
    pub gains: Vec<f32>,
    /// The only button that counts, or nothing when the stick and the jump button count too.
    #[serde(default)]
    pub button: Option<StageButton>,
    /// The most that all the presses add.
    pub most: PlanNumber,
    /// Parts of a loop of the clip that the gains count, or nothing when they are ticks.
    #[serde(default)]
    pub loop_parts: Option<f32>,
    /// Share of its gravity the unit keeps once the presses have added all they can.
    #[serde(default)]
    pub gravity_share: Option<f32>,
    /// Whether what the stage before has gained counts too.
    #[serde(default)]
    pub goes_on: bool,
}
