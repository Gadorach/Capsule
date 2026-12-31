use serde::{Deserialize, Serialize};

/// The feet that meet the ground during a clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantedFeet {
    /// How high over the place of the unit a foot is at most to be one of them.
    pub reach: f32,
    /// Positions of the feet that are left where the clip puts them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free: Vec<usize>,
    /// Positions of the feet that do not turn with the ground.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stiff: Vec<usize>,
}
