use serde::{Deserialize, Serialize};

/// How a camera sees through what is between it and the unit it follows.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VeilDefinition {
    /// Opacity of another unit.
    pub units: f32,
    /// Ticks a unit that cannot be hit is seen as if it were between them, one time out of two.
    pub blink_ticks: usize,
    /// Opacity of the shape of something of the stage.
    pub decor: f32,
    /// Opacity of the shape of an obstacle as soon as it is between them.
    pub obstacles: f32,
    /// Lowest opacity of the shape of an obstacle.
    pub least_obstacles: f32,
    /// What the opacity of the shape of an obstacle loses or gains in a tick.
    pub step: f32,
}
