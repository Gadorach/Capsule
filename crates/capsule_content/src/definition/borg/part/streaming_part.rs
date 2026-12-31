use serde::{Deserialize, Serialize};

/// How a part streams behind the body, as a scarf does.
///
/// A wind moves its end at each tick, and changes with the way the unit moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamingPart {
    /// Distance from its place to its end, whatever the size of the unit. Its third axis points away from its end.
    pub length: f32,
    /// Where its end is at first, along the axes of the joint.
    pub first_end: [f32; 3],
    /// Place its end stays behind, along the axes of the root joint.
    pub limit: [f32; 3],
    /// The usual wind, along the axes of the root joint.
    pub wind: [f32; 3],
    /// The wind while the unit rises.
    pub rising_wind: [f32; 3],
    /// The wind while the unit backs away, whether it rises or not.
    pub backing_wind: [f32; 3],
    /// Largest change of the wind in a tick along each axis.
    pub wind_step: f32,
}
