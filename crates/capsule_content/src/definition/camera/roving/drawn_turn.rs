use serde::{Deserialize, Serialize};

/// An angle that luck draws among some that are as far from each other.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnTurn {
    /// The first one, in degrees.
    pub first: f32,
    /// Degrees from one to the next.
    pub step: f32,
    /// How many there are.
    pub count: u32,
}
