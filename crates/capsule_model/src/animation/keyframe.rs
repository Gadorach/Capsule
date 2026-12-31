use serde::{Deserialize, Serialize};

/// How a value travels from one key to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interpolation {
    /// The value stays until the next key.
    Hold,
    /// The value changes at a constant rate.
    Linear,
    /// The value follows a curve set by the tangents.
    Curve,
}

/// A value at one moment of a track.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    /// Moment of the key, in frames.
    pub frame: f32,
    /// Value at that moment.
    pub value: f32,
    /// Slope of the curve arriving at the key.
    pub arriving: f32,
    /// Slope of the curve leaving the key.
    pub leaving: f32,
    /// How the value travels to the next key.
    pub interpolation: Interpolation,
}
