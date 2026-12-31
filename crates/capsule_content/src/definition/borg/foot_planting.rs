use serde::{Deserialize, Serialize};

use super::PlantedFeet;

/// How the legs of a unit meet the ground while a clip plays.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FootPlanting {
    /// The clip alone moves the feet, and the hips come back to where it puts them.
    #[default]
    Release,
    /// The clip alone moves the feet, and the hips are at once where it puts them.
    Drop,
    /// The feet stay on the ground: the hips go as low as the lowest one wants, and the legs bend.
    Follow(PlantedFeet),
    /// The ground only raises the feet that would be under it.
    Lift(PlantedFeet),
}

impl FootPlanting {
    /// Whether the clip alone moves the feet.
    pub(super) const fn is_release(&self) -> bool {
        matches!(self, Self::Release)
    }
}
