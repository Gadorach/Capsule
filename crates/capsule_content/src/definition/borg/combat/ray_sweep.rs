use serde::{Deserialize, Serialize};

/// How a ray goes over its target, from the ground up.
///
/// The end of the ray goes around the place above or under its joint that is as high as its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaySweep {
    /// Angle under the horizon it starts at, in degrees.
    pub angle: f32,
    /// What each tick takes from this angle once the ray no longer follows its target, in degrees.
    pub step: f32,
}
