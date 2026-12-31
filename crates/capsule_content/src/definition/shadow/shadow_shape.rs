use serde::{Deserialize, Serialize};

use crate::definition::effect::PicturePart;

/// What a shadow looks like.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowShape {
    /// Part of the picture that shows it.
    pub part: PicturePart,
    /// Its end behind and its left side, from the point under its joint, for a unit of the usual size.
    pub low: [f32; 2],
    /// Its end ahead and its right side, from the same point.
    pub high: [f32; 2],
    /// Whether it stretches along the light instead of pointing where its unit does.
    #[serde(default)]
    pub follows_light: bool,
}
