use serde::{Deserialize, Serialize};

/// Where an effect is on the side of the stage its unit is the nearest to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideSpot {
    /// In front of the unit, at this distance from the side.
    Before(f32),
    /// At this place from the middle of the stage, the X axis going along the side and the Z axis to the inside.
    From([f32; 3]),
}
