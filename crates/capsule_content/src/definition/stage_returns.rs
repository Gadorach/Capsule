use serde::{Deserialize, Serialize};

/// Where the units that come back in a stage can stand.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StageReturns {
    /// Places of the borgs that only come back at given places: those of each team.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Vec<[f32; 3]>>,
    /// Room in the middle of the stage nobody comes back in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearing: Option<ReturnClearing>,
    /// Part of the stage everyone comes back in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<ReturnArea>,
}

/// Room in the middle of a stage nobody comes back in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnClearing {
    /// Distance from the centre a unit is sent back to.
    pub radius: f32,
    /// Half of the side of the square around the centre that has no way out.
    pub middle: f32,
    /// Lowest X and Z of a unit that would come in this square.
    pub refuge: f32,
    /// How many units of distance further it can be.
    pub refuge_spread: u32,
}

/// Part of a stage units come back in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnArea {
    /// Lowest X and Z.
    pub minimum: [f32; 2],
    /// Highest X and Z.
    pub maximum: [f32; 2],
}
