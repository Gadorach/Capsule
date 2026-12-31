use serde::{Deserialize, Serialize};

/// How the camera shows for a moment what a unit does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotRules {
    /// Height of the point it looks at, in shares of the height of the unit.
    pub focus_height: f32,
    /// What the size of a unit is multiplied by to leave room around it.
    pub margin: f32,
    /// Size of what it sees at a distance of 1.
    pub view_size: f32,
    /// Width of what it sees, compared with its height, out of which what it shows ends it.
    pub aspect: f32,
    /// Smallest distance, in shares of the one that shows the whole height of the unit.
    pub nearest: f32,
    /// Farthest target it shows with the unit, in widths of the unit.
    pub reach: f32,
    /// Share of the way to its place it covers each tick.
    pub follow: f32,
    /// How much nearer it comes to a giant than its size asks for, 0 being not at all.
    pub giant_nearness: f32,
    /// Stances of the actions it follows: it ends when the unit leaves the group its stance was in.
    #[serde(default)]
    pub stances: Vec<Vec<String>>,
}
