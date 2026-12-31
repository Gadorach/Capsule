use serde::{Deserialize, Serialize};

/// What lights a borg that poses, seen from the camera: X to the right, Y up and Z backwards.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitLight {
    /// Colour that comes from everywhere.
    pub ambient: [f32; 3],
    /// Colour that comes from one side.
    pub colour: [f32; 3],
    /// Direction this side is in.
    pub towards: [f32; 3],
    /// Most light a surface can take: 1 leaves it at most as bright as its texture, as in the battles.
    #[serde(default = "whole")]
    pub brightest: f32,
    /// What multiplies the highlights that this side leaves on what shines, 1 leaving them as strong as its colour.
    #[serde(default = "whole")]
    pub shine: f32,
}

const fn whole() -> f32 {
    1.0
}
