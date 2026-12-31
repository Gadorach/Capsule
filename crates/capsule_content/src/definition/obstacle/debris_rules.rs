use serde::{Deserialize, Serialize};

/// How what the obstacles break into flies away.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebrisRules {
    /// Speeds one of which is drawn for each piece.
    pub speeds: Vec<f32>,
    /// Ticks after which a piece that rises starts to fall.
    pub rise_ticks: f32,
    /// Share of its speed a piece keeps when it meets the stage.
    pub bounce: f32,
    /// Angle a piece turns by around the vertical in a tick, in degrees.
    pub turn: f32,
    /// Angle a piece turns by around the two other axes in a tick, in degrees.
    pub tilt: f32,
    /// Times a piece meets the floor before it stops.
    pub landings: u32,
    /// Ticks a piece lies still before it disappears.
    pub rest_ticks: u32,
    /// Most ticks a piece lasts.
    pub ticks: u32,
    /// Share of a piece that lies still that is seen, one tick out of two.
    pub blinking_opacity: f32,
}
