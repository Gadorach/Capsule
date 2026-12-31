use serde::{Deserialize, Serialize};

/// How a unit that turns on itself slows down until it stops, looking where it goes.
///
/// Stages that follow one another with such a turn share the same one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSettling {
    /// Turn in a tick when it starts, in degrees.
    pub spin: f32,
    /// Whole turns before the one that brings the unit where it goes.
    pub turns: f32,
    /// Ticks before it stops.
    pub ticks: f32,
}
