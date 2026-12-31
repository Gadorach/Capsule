use serde::{Deserialize, Serialize};

/// How the size, the place and the opacity of a piece change, again and again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PiecePulse {
    /// Ticks after which the same changes start again.
    pub period: u32,
    /// Ticks before the first change, the piece being hidden until then.
    #[serde(default)]
    pub delay: u32,
    /// Ticks after which one more of the same piece starts to change, instead of the same one after its period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<u32>,
    /// Step of the angle that chance turns it by around its Z axis each time these changes start, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_step: Option<f32>,
    /// Moments of its size: a tick, then what its size is multiplied by along its axes.
    pub sizes: Vec<[f32; 4]>,
    /// Ticks after which the changes of its size start again before the period is over, if they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes_period: Option<u32>,
    /// Moments of its place: a tick, then what is added to its place along the axes of the projectile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<[f32; 4]>,
    /// Whether these places are as far from the projectile whatever its size.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_places: bool,
    /// Moments of its opacity: a tick, then the opacity from 0 to 1.
    /// The piece is wholly seen when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opacities: Vec<[f32; 2]>,
}
