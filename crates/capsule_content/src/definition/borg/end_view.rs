use serde::{Deserialize, Serialize};

/// How a borg is shown once the battle is over.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndView {
    /// Height the places of the camera are measured with.
    pub height: f32,
    /// Distance the camera starts at.
    pub start_distance: f32,
    /// Distance the camera ends at.
    pub end_distance: f32,
    /// Angles from the front of the borg to the camera when the borg has won, in degrees, one of them being drawn.
    pub sides: [f32; 2],
}
